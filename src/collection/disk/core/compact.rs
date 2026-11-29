//! 使われていないページを詰め、生きているページを木の行きがけ順に並べ直す。

use super::{FlexTreeCore, MetaPage, node::Node, node_page::NodePage};
use crate::collection::disk::{DiskValue, page::Page, page::PageId};
use crate::{Error, StorageError};
use alloc::vec::Vec;
use std::collections::{HashMap, HashSet};

impl<V: DiskValue> FlexTreeCore<V> {
    pub async fn compact(&mut self) -> Result<(), Error> {
        // 詰め直すとページ番号が別の中身を指すようになるので、途中で失敗しても残らないよう先に捨てる
        self.cache.clear();
        let roots = self.roots;
        let pages = self.live_pages_in_preorder().await?;
        self.roots = self.relocate(roots, &pages, self.file.len()).await?;
        self.persist_both_meta_pages().await?;
        let meta_page_count = MetaPage::PAGE_IDS.len() as u64;
        self.roots = self.relocate(roots, &pages, meta_page_count).await?;
        self.persist_both_meta_pages().await?;
        self.file
            .truncate(meta_page_count + pages.len() as u64)
            .await?;
        Ok(())
    }

    async fn live_pages_in_preorder(&self) -> Result<Vec<(PageId, Node)>, StorageError> {
        let mut nodes = HashMap::new();
        let mut queued = HashSet::new();
        let mut frontier: Vec<PageId> = Vec::new();
        for page_id in self.roots.iter().flatten().copied() {
            if queued.insert(page_id) {
                frontier.push(page_id);
            }
        }
        while !frontier.is_empty() {
            let mut next = Vec::new();
            for (page_id, page) in frontier.iter().zip(self.file.read_many(&frontier).await?) {
                let mut node = NodePage::read(&page)?;
                node.for_each_ref_page(&mut |child| {
                    if queued.insert(*child) {
                        next.push(*child);
                    }
                });
                nodes.insert(*page_id, node);
            }
            frontier = next;
        }

        enum Visit {
            Active,
            Done,
        }
        enum Frame {
            Enter(PageId),
            Exit(PageId),
        }

        let mut pages = Vec::with_capacity(nodes.len());
        let mut state: HashMap<PageId, Visit> = HashMap::with_capacity(nodes.len());
        let mut stack: Vec<Frame> = self
            .roots
            .iter()
            .rev()
            .flatten()
            .copied()
            .map(Frame::Enter)
            .collect();
        while let Some(frame) = stack.pop() {
            match frame {
                Frame::Exit(page_id) => {
                    state.insert(page_id, Visit::Done);
                }
                Frame::Enter(page_id) => match state.get(&page_id) {
                    Some(Visit::Active) => return Err(StorageError::Corrupt),
                    Some(Visit::Done) => {}
                    None => {
                        state.insert(page_id, Visit::Active);
                        stack.push(Frame::Exit(page_id));
                        let mut node = nodes
                            .remove(&page_id)
                            .expect("ルートから辿れるページはすべて読んである");
                        let children_start = stack.len();
                        node.for_each_ref_page(&mut |child| stack.push(Frame::Enter(*child)));
                        stack[children_start..].reverse();
                        pages.push((page_id, node));
                    }
                },
            }
        }
        Ok(pages)
    }

    async fn relocate(
        &mut self,
        roots: [Option<PageId>; 2],
        pages: &[(PageId, Node)],
        base: u64,
    ) -> Result<[Option<PageId>; 2], StorageError> {
        let new_ids: HashMap<PageId, PageId> = pages
            .iter()
            .zip(base..)
            .map(|((old, _), new)| (*old, PageId(new)))
            .collect();
        let relocated = |page_id: PageId| new_ids[&page_id];
        self.file.reserve(base + pages.len() as u64);
        for ((_, node), new_id) in pages.iter().zip(base..) {
            let mut node = node.clone();
            node.for_each_ref_page(&mut |child| *child = relocated(*child));
            let node_page = NodePage::encode(&node);
            self.file
                .write(PageId(new_id), Page::of(&*node_page))
                .await?;
        }
        Ok(roots.map(|root| root.map(relocated)))
    }

    /// 書いたページを永続化し、今のルートを両方のメタページに書く。
    async fn persist_both_meta_pages(&mut self) -> Result<(), StorageError> {
        self.file.sync().await?;
        for _ in MetaPage::PAGE_IDS {
            self.write_meta(self.generation + 1).await?;
        }
        Ok(())
    }
}

impl Node {
    fn for_each_ref_page(&mut self, f: &mut impl FnMut(&mut PageId)) {
        match self {
            Node::RefPage { page_id, .. } => f(page_id),
            Node::Branch { lower, upper, .. } => {
                lower.for_each_ref_page(f);
                upper.for_each_ref_page(f);
            }
            Node::Skip { child, .. } => child.for_each_ref_page(f),
            Node::Value(_) => {}
        }
    }
}
