use super::{DiskValue, Page, PageId};
use super::{EncodedValue, Node, NodePage};
use crate::id::flex_id::ops::OverlapTargets;
use crate::{Error, FlexId, RangeId, StorageError};
use alloc::{boxed::Box, collections::BTreeMap, vec::Vec};
use futures_util::{Stream, stream};

/// 木の葉（値を持つ領域）を Z-order 昇順に辿る途中の状態。ページの読み方（同期・非同期）は呼び出し側が決める。
///
/// 葉を返す前に、辿る範囲の先のページを階層ごとにまとめて読んでおく。1ページずつ辿り着いてから読むと、
/// ページの深さではなくページの数だけ往復が続くため。
pub(crate) struct Leaves {
    /// pop で次に辿るものが出るよう積む。
    stack: Vec<Frame>,
    /// 先に読んだページの Node。スタックの [`Frame::Page`] が辿り着いたときに取り出す。
    ahead: BTreeMap<PageId, Node>,
    /// 次に読む、先のページと領域。
    lookahead: Vec<(PageId, FlexId)>,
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
    /// 先へ進むのに要るページと領域。読んだ Node を同じ順に [`Leaves::supply`] で渡す。
    Read(Vec<(PageId, FlexId)>),
    Done,
}

impl Leaves {
    /// 先に読んで手元に持っておくページの数の上限。広い範囲を辿るときに、辿り終えるまでの全ページを持たないようにする。
    const LOOKAHEAD_PAGES: usize = 1024;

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
        Leaves {
            stack,
            ahead: BTreeMap::new(),
            lookahead: Vec::new(),
        }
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
        if !self.lookahead.is_empty() {
            return Ok(Step::Read(core::mem::take(&mut self.lookahead)));
        }
        while let Some(frame) = self.stack.pop() {
            let (mut node, mut this) = match frame {
                Frame::Node(node, region) => (node, region),
                Frame::Page(page_id, region) => match self.ahead.remove(&page_id) {
                    Some(node) => (node, region),
                    None => {
                        self.stack.push(frame);
                        // 積んであるページをまとめて読ませ、読み込みを並行に進める。先に辿るものほど先読みを優先するため、pop の順に並べる
                        let pages = self
                            .stack
                            .iter()
                            .rev()
                            .filter_map(|frame| match frame {
                                Frame::Page(page_id, region)
                                    if !self.ahead.contains_key(page_id) =>
                                {
                                    Some((*page_id, *region))
                                }
                                _ => None,
                            })
                            .collect();
                        return Ok(Step::Read(pages));
                    }
                },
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

    /// [`Step::Read`] で求めた `pages` を読んだ結果 `read` を、求めた順に受け取る。
    /// 読んだページの先にある `allow` を満たすページを、次に読むよう控える。失敗したら、以降は何も返さない。
    fn supply(
        &mut self,
        pages: Vec<(PageId, FlexId)>,
        read: Result<Vec<Box<Page>>, StorageError>,
        allow: impl Fn(&FlexId) -> bool,
    ) -> Result<(), StorageError> {
        let nodes: Vec<Node> = read
            .and_then(|pages| pages.iter().map(|page| NodePage::read(page)).collect())
            .inspect_err(|_| self.stop())?;
        for ((page_id, region), node) in pages.into_iter().zip(nodes) {
            self.look_ahead(&node, region, &allow);
            self.ahead.insert(page_id, node);
        }
        Ok(())
    }

    /// 領域 `region` の `node` から `allow` を満たす領域だけを辿り、行き着いた [`Node::RefPage`] を次に読むよう控える。
    ///
    /// 壊れた Node は辿るのをやめるだけにする。辿り着いたときに [`walk`](Self::walk) が失敗を返すため。
    fn look_ahead(&mut self, node: &Node, region: FlexId, allow: &impl Fn(&FlexId) -> bool) {
        match node {
            Node::Value(_) => {}
            Node::RefPage { page_id, .. } => {
                if self.ahead.len() + self.lookahead.len() < Self::LOOKAHEAD_PAGES
                    && !self.ahead.contains_key(page_id)
                {
                    self.lookahead.push((*page_id, region));
                }
            }
            Node::Skip { path, child } => {
                if let Ok(this) = path.to_absolute(&region)
                    && allow(&this)
                {
                    self.look_ahead(child, this, allow);
                }
            }
            Node::Branch {
                dimension,
                lower,
                upper,
                ..
            } => {
                let Some(halves) = region.halves(*dimension) else {
                    return;
                };
                for (child, this) in [lower, upper].into_iter().zip(halves) {
                    if allow(&this) {
                        self.look_ahead(child, this, allow);
                    }
                }
            }
        }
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
                    let ids = pages.iter().map(|(page_id, _)| *page_id).collect();
                    if let Err(err) = self.supply(pages, read(ids).await, &allow) {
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
                    let ids: Vec<_> = pages.iter().map(|(page_id, _)| *page_id).collect();
                    if let Err(err) = self.supply(pages, read(&ids), &allow) {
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
        self.ahead.clear();
        self.lookahead.clear();
    }
}
