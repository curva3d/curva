//! Copies of objects: turned, mirrored, resized or moved copies, with the spaces among them.

use crate::{Document, Shape, id_set};
use curva_kernel::{Point, Similarity};

impl Document {
    /// Adds turned, mirrored or resized copies of objects and returns the new ids.
    pub fn copy_transformed(&mut self, ids: &[u64], change: &Similarity) -> Vec<u64> {
        let ids = id_set(ids);
        let copies: Vec<(u64, Shape, u64)> = self
            .state
            .objects
            .iter()
            .filter(|object| ids.contains(&object.id))
            .map(|object| (object.id, object.shape.mapped(change), object.layer))
            .collect();
        self.add_copies(copies, &|s| s.mapped(change), &|p| change.point(p))
    }

    /// Adds moved copies of objects and returns the new ids.
    pub fn copy(&mut self, ids: &[u64], by: Point) -> Vec<u64> {
        let ids = id_set(ids);
        let copies: Vec<(u64, Shape, u64)> = self
            .state
            .objects
            .iter()
            .filter(|object| ids.contains(&object.id))
            .map(|object| (object.id, object.shape.translated(by), object.layer))
            .collect();
        let move_point = |p: Point| [p[0] + by[0], p[1] + by[1], p[2] + by[2]];
        self.add_copies(copies, &|s| s.translated(by), &move_point)
    }

    /// Adds copies, each of an object's id, shape and layer; a copied column keeps its link to a
    /// slab that was copied with it, to the copy of the slab. A copied room space is made a space
    /// of its own, its point moved by the same change as its shape (`move_shape`, `move_point`).
    fn add_copies(
        &mut self,
        copies: Vec<(u64, Shape, u64)>,
        move_shape: &dyn Fn(&Shape) -> Shape,
        move_point: &dyn Fn(Point) -> Point,
    ) -> Vec<u64> {
        let old: Vec<u64> = copies.iter().map(|(id, _, _)| *id).collect();
        let new: Vec<u64> = copies
            .into_iter()
            .map(|(_, shape, layer)| self.add_shape_on(shape, Some(layer)))
            .collect();
        self.remap_covers(&old, &new);
        self.remap_spaces(&old, &new, move_shape, move_point);
        new
    }
}
