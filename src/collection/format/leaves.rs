use super::{DiskValue, Page, PageId};
use super::{EncodedValue, Node, NodePage};
use crate::id::flex_id::ops::OverlapTargets;
use crate::{Error, FlexId, RangeId, StorageError};
use alloc::{boxed::Box, vec::Vec};
use futures_util::{Stream, stream};

/// 木の葉（値を持つ領域）を Z-order 昇順に辿る途中の状態。ページの読み方（同期・非同期）は呼び出し側が決める。
pub(crate) struct Leaves {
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
enum Step {
    /// 値を持つ領域と、その値。
    Leaf(FlexId, EncodedValue),
    /// 先へ進むのに要るページ。読んだ Node を同じ順に [`Leaves::supply`] で渡す。
    Read(Vec<PageId>),
    Done,
}

impl Leaves {
    /// `targets` と重なる領域だけを辿るための判定。全体が対象なら [`None`] を返し、Node ごとの交差判定を省いて全件を辿らせる。
    pub(crate) fn overlap_targets(targets: &[RangeId]) -> Option<OverlapTargets> {
        (!targets.contains(&RangeId::WHOLE)).then(|| OverlapTargets::new(targets.iter().copied()))
    }

    /// ルート `roots` の木で `targets` と重なる葉の領域と値を、ページを `read` で読みながら Z-order 昇順に返す列。
    /// 失敗したら、以降は何も返さない。
    pub(crate) fn stream<'a, V: DiskValue, F>(
        roots: [Option<PageId>; 2],
        targets: &[RangeId],
        read: impl FnMut(Vec<PageId>) -> F + 'a,
    ) -> impl Stream<Item = Result<(FlexId, V), Error>> + 'a
    where
        F: Future<Output = Result<Vec<Box<Page>>, StorageError>> + 'a,
    {
        let targets = Self::overlap_targets(targets);
        let leaves = Leaves::new(roots, |region: &FlexId| {
            targets.as_ref().is_none_or(|t| t.matches(region))
        });
        stream::unfold(
            (leaves, targets, read),
            |(mut leaves, targets, mut read)| async move {
                let allow = |region: &FlexId| targets.as_ref().is_none_or(|t| t.matches(region));
                let entry = leaves
                    .next(allow, &mut read)
                    .await?
                    .and_then(|(id, value)| Ok((id, V::decode(value.as_bytes())?)))
                    .map_err(Error::from);
                if entry.is_err() {
                    leaves.stop();
                }
                Some((entry, (leaves, targets, read)))
            },
        )
    }

    /// ルート `roots` のうち `allow` を満たす領域から辿り始める。
    pub(crate) fn new(roots: [Option<PageId>; 2], allow: impl Fn(&FlexId) -> bool) -> Self {
        let stack = roots
            .into_iter()
            .zip(FlexId::ROOTS)
            .rev()
            .filter_map(|(root, region)| allow(&region).then_some(Frame::Page(root?, region)))
            .collect();
        Leaves { stack }
    }

    /// `allow` を満たす領域だけを辿り、次の葉か、読む必要のあるページまで進む。失敗したら、以降は何も返さない。
    fn step(&mut self, allow: impl Fn(&FlexId) -> bool) -> Result<Step, StorageError> {
        let step = self.walk(allow);
        if step.is_err() {
            self.stop();
        }
        step
    }

    fn walk(&mut self, allow: impl Fn(&FlexId) -> bool) -> Result<Step, StorageError> {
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
                        this = path.to_absolute(&this).map_err(|_| StorageError::Corrupt)?;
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
                            this.halves(dimension).ok_or(StorageError::Corrupt)?;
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

    /// [`Step::Read`] で求めたページを読んだ結果 `read` を、求めた順に受け取る。失敗したら、以降は何も返さない。
    fn supply(&mut self, read: Result<Vec<Box<Page>>, StorageError>) -> Result<(), StorageError> {
        let nodes = read
            .and_then(|pages| pages.iter().map(|page| NodePage::read(page)).collect())
            .inspect_err(|_| self.stop())?;
        let pages = self
            .stack
            .iter_mut()
            .filter(|frame| matches!(frame, Frame::Page(..)));
        for (frame, node) in pages.zip::<Vec<Node>>(nodes) {
            let Frame::Page(_, region) = *frame else {
                unreachable!()
            };
            *frame = Frame::Node(node, region);
        }
        Ok(())
    }

    /// `allow` を満たす領域だけを辿り、ページを `read` で読みながら次の葉まで進む。失敗したら、以降は何も返さない。
    pub(crate) async fn next<F>(
        &mut self,
        allow: impl Fn(&FlexId) -> bool,
        mut read: impl FnMut(Vec<PageId>) -> F,
    ) -> Option<Result<(FlexId, EncodedValue), StorageError>>
    where
        // AsyncFnMut で受け取ると、呼び出し側の Future が Send であることを rustc が証明できず、
        // Source::read_async で使えない。そのため Future を返す普通のクロージャを受け取る
        F: Future<Output = Result<Vec<Box<Page>>, StorageError>>,
    {
        loop {
            match self.step(&allow) {
                Ok(Step::Read(pages)) => {
                    if let Err(err) = self.supply(read(pages).await) {
                        return Some(Err(err));
                    }
                }
                Ok(Step::Leaf(id, value)) => return Some(Ok((id, value))),
                Ok(Step::Done) => return None,
                Err(err) => return Some(Err(err)),
            }
        }
    }

    /// [`next`](Self::next) と同じだが、ページを同期的に読む。
    #[cfg(feature = "disk")]
    pub(crate) fn next_sync(
        &mut self,
        allow: impl Fn(&FlexId) -> bool,
        mut read: impl FnMut(&[PageId]) -> Result<Vec<Box<Page>>, StorageError>,
    ) -> Option<Result<(FlexId, EncodedValue), StorageError>> {
        loop {
            match self.step(&allow) {
                Ok(Step::Read(pages)) => {
                    if let Err(err) = self.supply(read(&pages)) {
                        return Some(Err(err));
                    }
                }
                Ok(Step::Leaf(id, value)) => return Some(Ok((id, value))),
                Ok(Step::Done) => return None,
                Err(err) => return Some(Err(err)),
            }
        }
    }

    /// 積んだものを捨て、以降は何も返さないようにする。
    pub(crate) fn stop(&mut self) {
        self.stack.clear();
    }
}
