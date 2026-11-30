use crate::{FlexId, RangeId, SingleId};
use core::iter::FusedIterator;

/// [`SpatialIdIter`] が返す要素。木が保持する [`FlexId`] を含み、[`RangeId`] と [`SingleId`] の形に変えられる。
pub trait SpatialIdItem {
    /// [`FlexId`] を [`RangeId`] に変えた形。
    type Range;
    /// [`FlexId`] を [`SingleId`] に展開した形。
    type Single;

    fn into_range(self) -> Self::Range;

    fn into_singles(self) -> impl Iterator<Item = Self::Single>;
}

impl SpatialIdItem for FlexId {
    type Range = RangeId;
    type Single = SingleId;

    #[inline]
    fn into_range(self) -> RangeId {
        RangeId::from(self)
    }

    fn into_singles(self) -> impl Iterator<Item = SingleId> {
        self.single_ids()
    }
}

impl<V: Clone> SpatialIdItem for (FlexId, V) {
    type Range = (RangeId, V);
    type Single = (SingleId, V);

    #[inline]
    fn into_range(self) -> (RangeId, V) {
        (RangeId::from(self.0), self.1)
    }

    fn into_singles(self) -> impl Iterator<Item = (SingleId, V)> {
        let (id, value) = self;
        id.single_ids().map(move |single| (single, value.clone()))
    }
}

/// ページを読みながら返すディスク版の要素。失敗は展開せずにそのまま返す。
impl<T: SpatialIdItem, E> SpatialIdItem for Result<T, E> {
    type Range = Result<T::Range, E>;
    type Single = Result<T::Single, E>;

    #[inline]
    fn into_range(self) -> Self::Range {
        self.map(T::into_range)
    }

    fn into_singles(self) -> impl Iterator<Item = Self::Single> {
        let (singles, err) = match self {
            Ok(entry) => (Some(entry.into_singles().map(Ok)), None),
            Err(err) => (None, Some(Err(err))),
        };
        singles.into_iter().flatten().chain(err)
    }
}

/// コレクションの各メソッドが返すイテレーター。
///
/// 既定では [`FlexId`] を [`RangeId`] に変えて返す。
/// 木が保持する [`FlexId`] のまま受け取るには [`SpatialIdIter::flex_ids`]、
/// 各要素を [`SingleId`] へ展開するには [`SpatialIdIter::single_ids`] を使う。
#[derive(Clone, Debug)]
pub struct SpatialIdIter<I>(I);

impl<I> SpatialIdIter<I> {
    pub(crate) fn new(inner: I) -> Self {
        Self(inner)
    }

    /// 木が保持する [`FlexId`] をそのまま返すイテレーターへ切り替える。
    pub fn flex_ids(self) -> I {
        self.0
    }
}

impl<I> SpatialIdIter<I>
where
    I: Iterator<Item: SpatialIdItem>,
{
    /// 各要素を [`SingleId`] へ展開して返すイテレーターへ切り替える。
    pub fn single_ids(self) -> impl Iterator<Item = <I::Item as SpatialIdItem>::Single> {
        self.0.flat_map(SpatialIdItem::into_singles)
    }
}

impl<I> Iterator for SpatialIdIter<I>
where
    I: Iterator<Item: SpatialIdItem>,
{
    type Item = <I::Item as SpatialIdItem>::Range;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(SpatialIdItem::into_range)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }

    #[inline]
    fn count(self) -> usize {
        self.0.count()
    }

    #[inline]
    fn last(self) -> Option<Self::Item> {
        self.0.last().map(SpatialIdItem::into_range)
    }

    #[inline]
    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        self.0.nth(n).map(SpatialIdItem::into_range)
    }

    #[inline]
    fn fold<B, F>(self, init: B, mut f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.0.fold(init, |acc, entry| f(acc, entry.into_range()))
    }
}

impl<I> ExactSizeIterator for SpatialIdIter<I>
where
    I: ExactSizeIterator<Item: SpatialIdItem>,
{
    #[inline]
    fn len(&self) -> usize {
        self.0.len()
    }
}

impl<I> FusedIterator for SpatialIdIter<I> where I: FusedIterator<Item: SpatialIdItem> {}
