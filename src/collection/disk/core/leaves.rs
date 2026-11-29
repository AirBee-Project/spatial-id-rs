use super::{node::EncodedValue, node::Node, node_page::NodePage};
use crate::collection::disk::page::{Page, PageId};
use crate::{FlexId, StorageError};
use alloc::{boxed::Box, vec::Vec};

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
enum Step {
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
    pub(super) async fn next<F>(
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
    pub(super) fn next_sync(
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
    pub(super) fn stop(&mut self) {
        self.stack.clear();
    }
}
