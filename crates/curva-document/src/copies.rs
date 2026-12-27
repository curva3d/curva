//! Copies of objects: each copy takes what its original has, its memory, its details and, for a room
//! space, its own outline (#spaces).

use crate::{Document, Shape, id_set};
use curva_kernel::{Point, Similarity};

impl Document {
    /// Adds turned, mirrored or resized copies of objects and returns the new ids.
    pub fn copy_transformed(&mut self, ids: &[u64], change: &Similarity) -> Vec<u64> {
        self.copy_with(ids, |shape| shape.mapped(change), |p| change.point(p))
    }

    /// Adds moved copies of objects and returns the new ids.
    pub fn copy(&mut self, ids: &[u64], by: Point) -> Vec<u64> {
        self.copy_with(
            ids,
            |shape| shape.translated(by),
            |p| [p[0] + by[0], p[1] + by[1], p[2] + by[2]],
        )
    }

    /// Adds copies of objects, changed by `change` (and their points by `move_point`), and gives
    /// loft copies their memory (#loft memory) and a copied room space its own outline (#spaces).
    /// Returns the new ids.
    fn copy_with(
        &mut self,
        ids: &[u64],
        change: impl Fn(&Shape) -> Shape,
        move_point: impl Fn(Point) -> Point,
    ) -> Vec<u64> {
        let ids = id_set(ids);
        let copies: Vec<(u64, Shape, u64)> = self
            .state
            .objects
            .iter()
            .filter(|object| ids.contains(&object.id))
            .map(|object| (object.id, change(&object.shape), object.layer))
            .collect();
        let originals: Vec<u64> = copies.iter().map(|(id, ..)| *id).collect();
        let new: Vec<u64> = copies
            .into_iter()
            .map(|(_, shape, layer)| self.add_shape_on(shape, Some(layer)))
            .collect();
        self.copy_memory(&originals, &new, &change);
        self.copy_details(&originals, &new);
        self.remap_spaces(&originals, &new, &change, &move_point);
        new
    }
}
