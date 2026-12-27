//! The snap places in trees of boxes, one tree for each kind (#867). With a kind off, as Vertex is
//! at first, its places are never looked at: a big mesh has millions, thousands of them within
//! reach of the cursor.

use super::{Site, SnapKind};
use crate::index::BoxTree;
use curva_kernel::Point;

/// The places of one kind.
#[derive(Clone, Debug)]
struct KindTree {
    kind: SnapKind,
    /// One item per place, by its point.
    tree: BoxTree,
    /// Each item's number in `Outlines::sites`, in increasing order.
    numbers: Vec<u32>,
}

/// Every place, kind by kind.
#[derive(Clone, Debug, Default)]
pub(super) struct PlaceTrees(Vec<KindTree>);

/// The places of one kind, not yet in a tree: each with its number in `Outlines::sites`.
pub(super) type Places = (SnapKind, Vec<(u32, Point)>);

/// `sites` parted by kind, ready to be put in trees away from the frame.
pub(super) fn parted(sites: &[Site]) -> Vec<Places> {
    let mut kinds: Vec<Places> = Vec::new();
    for (number, site) in (0u32..).zip(sites) {
        let at = kinds.iter().position(|(kind, _)| *kind == site.kind);
        let at = at.unwrap_or_else(|| {
            kinds.push((site.kind, Vec::new()));
            kinds.len() - 1
        });
        kinds[at].1.push((number, site.point));
    }
    kinds
}

impl PlaceTrees {
    pub(super) fn new(kinds: Vec<Places>) -> Self {
        let tree = |(kind, places): Places| KindTree {
            kind,
            tree: BoxTree::new(places.iter().map(|(_, point)| (*point, *point)).collect()),
            numbers: places.into_iter().map(|(number, _)| number).collect(),
        };
        Self(kinds.into_iter().map(tree).collect())
    }

    /// The nearest place, of the kinds `wanted`, that `seen` takes: its number in
    /// `Outlines::sites` and its `distance`, at most `reach`. Between places equally near, an end
    /// comes before a middle, a middle before a centre, and any other kind after those; within a
    /// kind the first in the model wins. `bound` is as for [`BoxTree::nearest`].
    pub(super) fn nearest(
        &self,
        reach: f64,
        wanted: impl Fn(SnapKind) -> bool,
        bound: impl Fn((Point, Point)) -> f64,
        distance: impl Fn(usize) -> Option<f64>,
        seen: impl Fn(usize) -> bool,
    ) -> Option<(usize, f64)> {
        let rank = |kind: SnapKind| match kind {
            SnapKind::End => 0,
            SnapKind::Mid => 1,
            SnapKind::Center => 2,
            _ => 3,
        };
        let mut best: Option<(usize, f64)> = None;
        let mut best_rank = u8::MAX;
        for places in self.0.iter().filter(|places| wanted(places.kind)) {
            let number = |item: usize| places.numbers[item] as usize;
            // Nothing farther than the nearest of another kind can win.
            let within = best.map_or(reach, |(_, nearest)| nearest);
            let found = places
                .tree
                .nearest(
                    within,
                    &bound,
                    |item| distance(number(item)),
                    |item| seen(number(item)),
                )
                .map(|(item, distance)| (number(item), distance));
            let here = rank(places.kind);
            if let Some(found) = found
                && best.is_none_or(|best| {
                    found.1 < best.1
                        || (found.1 == best.1
                            && (here < best_rank || (here == best_rank && found.0 < best.0)))
                })
            {
                best = Some(found);
                best_rank = here;
            }
        }
        best
    }
}
