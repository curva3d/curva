//! A tree of boxes, so that finding the boxes near a box looks only where they can be. This is
//! how `MeshIntersect` (`mesh_intersect.rs`) finds the triangles of two meshes that may meet, on
//! meshes of any size, as `curva-kernel`'s tree of boxes does for rays.

use crate::Point;

/// The least and the most of each coordinate of something.
pub(crate) type Bounds = [Point; 2];

/// Boxes in a leaf at most.
const LEAF: usize = 4;

/// A box of the tree, round the boxes `order[start..end]`: a leaf, or the box round two halves.
struct Node {
    bounds: Bounds,
    start: usize,
    end: usize,
    halves: Option<[usize; 2]>,
}

/// Boxes, nested in halves.
pub(crate) struct BoxTree<'a> {
    boxes: &'a [Bounds],
    nodes: Vec<Node>,
    order: Vec<usize>,
}

impl<'a> BoxTree<'a> {
    /// The tree over these boxes, each known by its place in the list.
    pub(crate) fn new(boxes: &'a [Bounds]) -> Self {
        let mut tree = Self {
            boxes,
            nodes: Vec::new(),
            order: (0..boxes.len()).collect(),
        };
        if !boxes.is_empty() {
            tree.build(0, boxes.len());
        }
        tree
    }

    /// Makes the node round `order[start..end]`, and those below it; returns its place.
    fn build(&mut self, start: usize, end: usize) -> usize {
        let boxes = self.boxes;
        let bounds = around(self.order[start..end].iter().map(|&i| &boxes[i]));
        let at = self.nodes.len();
        self.nodes.push(Node {
            bounds,
            start,
            end,
            halves: None,
        });
        if end - start > LEAF {
            // Halves either side of the middle box, along the longest side.
            let [low, high] = bounds;
            let axis = (1..3).fold(0, |best, k| {
                if high[k] - low[k] > high[best] - low[best] {
                    k
                } else {
                    best
                }
            });
            let middle = |i: usize| boxes[i][0][axis] + boxes[i][1][axis];
            let half = start + (end - start) / 2;
            self.order[start..end]
                .select_nth_unstable_by(half - start, |&a, &b| middle(a).total_cmp(&middle(b)));
            let first = self.build(start, half);
            let second = self.build(half, end);
            self.nodes[at].halves = Some([first, second]);
        }
        at
    }

    /// The boxes that come within `tolerance` of `b`, by their places, in increasing order.
    pub(crate) fn near(&self, b: &Bounds, tolerance: f64) -> Vec<usize> {
        let mut found = Vec::new();
        let mut stack = Vec::new();
        if !self.nodes.is_empty() {
            stack.push(0);
        }
        while let Some(at) = stack.pop() {
            let node = &self.nodes[at];
            if !close(&node.bounds, b, tolerance) {
                continue;
            }
            match node.halves {
                Some(halves) => stack.extend(halves),
                None => found.extend(
                    self.order[node.start..node.end]
                        .iter()
                        .copied()
                        .filter(|&i| close(&self.boxes[i], b, tolerance)),
                ),
            }
        }
        found.sort_unstable();
        found
    }
}

/// Whether two boxes come within `tolerance` of each other.
fn close(a: &Bounds, b: &Bounds, tolerance: f64) -> bool {
    (0..3).all(|k| a[0][k] <= b[1][k] + tolerance && b[0][k] <= a[1][k] + tolerance)
}

/// The box round some boxes.
fn around<'b>(boxes: impl Iterator<Item = &'b Bounds>) -> Bounds {
    let start = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    boxes.fold(start, |[low, high], b| {
        [
            [0, 1, 2].map(|k| low[k].min(b[0][k])),
            [0, 1, 2].map(|k| high[k].max(b[1][k])),
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_the_boxes_a_search_of_every_box_finds() {
        // Boxes of many sizes, spread unevenly.
        let boxes: Vec<Bounds> = (0..200)
            .map(|i| {
                let t = f64::from(i);
                let low = [t * 0.37 % 7.0, t * 0.61 % 5.0, t * 0.29 % 1.0];
                let size = 0.1 + t * 0.13 % 2.0;
                [
                    low,
                    [low[0] + size, low[1] + size * 0.5, low[2] + size * 0.2],
                ]
            })
            .collect();
        let tree = BoxTree::new(&boxes);
        let mut most = 0;
        for probe in boxes.iter().step_by(7) {
            for tolerance in [0.0, 0.3] {
                let every: Vec<usize> = (0..boxes.len())
                    .filter(|&i| close(&boxes[i], probe, tolerance))
                    .collect();
                most = most.max(every.len());
                assert_eq!(tree.near(probe, tolerance), every);
            }
        }
        assert!(
            most > LEAF,
            "some box should come near more boxes than a leaf holds"
        );
        assert!(BoxTree::new(&[]).near(&boxes[0], 1.0).is_empty());
    }
}
