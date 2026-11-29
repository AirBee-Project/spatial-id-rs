use super::{FlexTreeCore, node::EncodedValue, node::Node, node_page::NodePage};
use crate::collection::disk::{DiskValue, io::PageId, io::PagedFile};
use crate::{DiskError, Error, FlexId};
use alloc::vec::Vec;
use core::{fmt, iter::FusedIterator, marker::PhantomData};

/// 木の葉（値を持つ領域）を Z-order 昇順に辿る途中の状態。ページの読み方（同期・非同期）は呼び出し側が決める。
pub(super) struct Leaves {
    /// pop で次に辿るものが出るよう積む。ページは辿り着くまで読まない。
    stack: Vec<Frame>,
}

enum Frame {
    Page(PageId, FlexId),
    Node(Node, FlexId),
}

impl Frame {
    /// 領域 `region` の `node`。RefPage なら、ほかのページとまとめて読めるよう行き先のページとして積む。
    fn of(node: Node, region: FlexId) -> Self {
        match node {
            Node::RefPage { page_id, .. } => Frame::Page(page_id, region),
            node => Frame::Node(node, region),
        }
    }
}

/// [`Leaves::step`] で進んだ結果。
pub(super) enum Step {
    /// 値を持つ領域と、その値。
    Leaf(FlexId, EncodedValue),
    /// 先へ進むのに要るページ。読んだ Node を同じ順に [`Leaves::supply`] で渡す。
    Read(Vec<PageId>),
    Done,
}

impl Leaves {
    /// ルート `roots` のうち `allow` を満たす領域から辿り始める。
    pub(super) fn new(roots: [Option<PageId>; 2], allow: impl Fn(&FlexId) -> bool) -> Self {
        let stack = roots
            .into_iter()
            .zip(FlexId::ROOTS)
            .rev()
            .filter_map(|(root, region)| allow(&region).then_some(Frame::Page(root?, region)))
            .collect();
        Leaves { stack }
    }

    /// `allow` を満たす領域だけを辿り、次の葉か、読む必要のあるページまで進む。
    pub(super) fn step(&mut self, allow: impl Fn(&FlexId) -> bool) -> Result<Step, DiskError> {
        while let Some(frame) = self.stack.pop() {
            let (mut node, mut this) = match frame {
                Frame::Node(node, region) => (node, region),
                Frame::Page(..) => {
                    self.stack.push(frame);
                    // 積んであるページをまとめて読ませ、読み込みを並行に進める
                    let pages = self
                        .stack
                        .iter()
                        .filter_map(|frame| match frame {
                            Frame::Page(page_id, _) => Some(*page_id),
                            Frame::Node(..) => None,
                        })
                        .collect();
                    return Ok(Step::Read(pages));
                }
            };
            loop {
                match node {
                    Node::Value(value) => return Ok(Step::Leaf(this, value)),
                    node @ Node::RefPage { .. } => {
                        self.stack.push(Frame::of(node, this));
                        break;
                    }
                    Node::Skip { path, child } => {
                        this = path.to_absolute(&this).map_err(|_| DiskError::Corrupt)?;
                        if !allow(&this) {
                            break;
                        }
                        node = *child;
                    }
                    Node::Branch {
                        dimension,
                        lower,
                        upper,
                        ..
                    } => {
                        let [lower_region, upper_region] =
                            this.halves(dimension).ok_or(DiskError::Corrupt)?;
                        if allow(&upper_region) {
                            self.stack.push(Frame::of(*upper, upper_region));
                        }
                        if !allow(&lower_region) {
                            break;
                        }
                        node = *lower;
                        this = lower_region;
                    }
                }
            }
        }
        Ok(Step::Done)
    }

    /// [`Step::Read`] で求めたページの Node を、求めた順に渡す。
    pub(super) fn supply(&mut self, nodes: Vec<Node>) {
        let pages = self
            .stack
            .iter_mut()
            .filter(|frame| matches!(frame, Frame::Page(..)));
        for (frame, node) in pages.zip(nodes) {
            let Frame::Page(_, region) = *frame else {
                unreachable!()
            };
            *frame = Frame::Node(node, region);
        }
    }

    /// すべての領域を辿り、同期的に次の葉まで進む。失敗したら、以降は何も返さない。
    pub(super) fn next_sync(
        &mut self,
        file: &PagedFile,
    ) -> Option<Result<(FlexId, EncodedValue), DiskError>> {
        let err = loop {
            match self.step(|_| true) {
                Ok(Step::Leaf(id, value)) => return Some(Ok((id, value))),
                Ok(Step::Done) => return None,
                Ok(Step::Read(pages)) => {
                    match file
                        .read_many_sync(&pages)
                        .and_then(|pages| pages.iter().map(|page| NodePage::read(page)).collect())
                    {
                        Ok(nodes) => self.supply(nodes),
                        Err(err) => break err,
                    }
                }
                Err(err) => break err,
            }
        };
        self.stack.clear();
        Some(Err(err))
    }
}

/// 値を持つ領域と値の組 `(FlexId, V)` を、ページ単位で同期的に読み出しながら返すイテレーター。
///
/// [`IdIter::flex_ids`](crate::collection::IdIter::flex_ids) で取り出せる。
pub struct Iter<'a, V> {
    file: &'a PagedFile,
    leaves: Leaves,
    value: PhantomData<fn() -> V>,
}

impl<'a, V> Iter<'a, V> {
    pub(super) fn new(tree: &'a FlexTreeCore<V>) -> Self {
        Iter {
            file: &tree.file,
            leaves: Leaves::new(tree.roots, |_| true),
            value: PhantomData,
        }
    }
}

impl<V: DiskValue> Iterator for Iter<'_, V> {
    type Item = Result<(FlexId, V), Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let entry = self
            .leaves
            .next_sync(self.file)?
            .and_then(|(id, value)| Ok((id, V::decode(value.as_bytes())?)))
            .map_err(Error::from);
        if entry.is_err() {
            self.leaves.stack.clear();
        }
        Some(entry)
    }
}

impl<V: DiskValue> FusedIterator for Iter<'_, V> {}

impl<V> fmt::Debug for Iter<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Iter").finish_non_exhaustive()
    }
}
