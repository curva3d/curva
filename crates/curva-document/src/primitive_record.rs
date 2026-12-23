//! Memory for primitives made from a frame and sizes, so a move, turn or uniform scale carries
//! the record along and a size can change afterwards. A non-uniform scale, a boolean or an edge
//! fillet ends it, as the shape is then no longer the primitive's.

use curva_kernel::{Body, Point, Similarity, cross, dot, sub};
use serde::{Deserialize, Serialize};

/// A box: the corner of its base, the unit directions of the base's two sides, and its sizes
/// along those sides and up (the cross product of the two).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoxFrame {
    /// The corner of the base.
    pub corner: Point,
    /// The unit direction of the base's first side.
    pub x: Point,
    /// The unit direction of the base's second side.
    pub y: Point,
    /// The sizes along x, y and up.
    pub size: Point,
}

fn add(a: Point, b: Point) -> Point {
    std::array::from_fn(|k| a[k] + b[k])
}

fn length(v: Point) -> f64 {
    dot(v, v).sqrt()
}

fn unit(v: Point) -> Point {
    let n = length(v);
    v.map(|c| c / n)
}

impl BoxFrame {
    /// A frame from its corner, the two side directions (made unit) and its sizes.
    #[must_use]
    pub fn new(corner: Point, x: Point, y: Point, size: Point) -> Self {
        Self {
            corner,
            x: unit(x),
            y: unit(y),
            size,
        }
    }

    /// The box this frame makes, if it is a real one.
    #[must_use]
    pub fn body(&self) -> Option<Body> {
        Body::cuboid_on(self.corner, self.x, self.y, self.size).ok()
    }

    /// The frame moved by `by`.
    #[must_use]
    pub fn translated(&self, by: Point) -> Self {
        Self {
            corner: add(self.corner, by),
            ..self.clone()
        }
    }

    /// The frame changed by a similarity (a move, a turn, a mirror or a uniform scale). `None`
    /// where the change scales the sides by different amounts.
    #[must_use]
    pub fn mapped(&self, change: &Similarity) -> Option<Self> {
        let corner = change.point(self.corner);
        let side = |v: Point| sub(change.point(add(self.corner, v)), corner);
        let a = side(self.x);
        let b = side(self.y);
        let up = side(unit(cross(self.x, self.y)));
        let (fx, fy, fz) = (length(a), length(b), length(up));
        let f = fx;
        let same = |p: f64| (p - f).abs() <= 1e-9 * f.max(1.0);
        if f <= 1e-12 || !same(fy) || !same(fz) {
            return None;
        }
        let size = self.size.map(|s| s * f);
        Some(Self::new(corner, a, b, size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> BoxFrame {
        BoxFrame::new([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [2.0, 3.0, 4.0])
    }

    #[test]
    fn a_move_moves_the_corner_and_keeps_the_sizes() {
        let moved = frame().translated([10.0, 0.0, 5.0]);
        assert_eq!(moved.corner, [10.0, 0.0, 5.0]);
        assert_eq!(moved.size, [2.0, 3.0, 4.0]);
    }

    #[test]
    fn a_turn_turns_the_sides_and_keeps_the_sizes() {
        let turn = Similarity::rotation([0.0; 3], [0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2);
        let turned = frame().mapped(&turn).expect("a turn is a similarity");
        assert!(
            (turned.x[1] - 1.0).abs() < 1e-9,
            "x now points along y: {:?}",
            turned.x
        );
        assert_eq!(turned.size, [2.0, 3.0, 4.0]);
    }

    #[test]
    fn a_uniform_scale_scales_the_sizes_and_a_mirror_keeps_them() {
        let twice = frame()
            .mapped(&Similarity::scaling([0.0; 3], 2.0))
            .expect("uniform");
        assert_eq!(twice.size, [4.0, 6.0, 8.0]);
        let mirrored = frame().mapped(&Similarity::mirror([0.0; 3], [1.0, 0.0, 0.0]));
        assert_eq!(
            mirrored.expect("a mirror is a similarity").size,
            [2.0, 3.0, 4.0]
        );
    }
}

#[cfg(test)]
mod document_tests {
    use super::*;
    use crate::{Document, Recipe, Shape};

    fn boxed(doc: &mut Document, frame: &BoxFrame) -> u64 {
        doc.set_recording_history(true);
        let body = frame.body().expect("a real box");
        let id = doc.add_shape(Shape::Body(body));
        doc.record_recipe(id, Recipe::primitive_box(frame));
        id
    }

    fn bounds_of(shape: &Shape) -> (Point, Point) {
        shape.bounds().expect("bounds")
    }

    #[test]
    fn a_move_keeps_the_record_and_it_remakes_the_moved_box() {
        let mut doc = Document::default();
        let id = boxed(
            &mut doc,
            &BoxFrame::new([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [2.0, 3.0, 4.0]),
        );
        doc.translate(&[id], [1000.0, 0.0, 0.0]);
        let recipe = doc
            .recipe_of(id)
            .expect("the box keeps its record after a move");
        let remade = recipe.remade_shape().expect("a box record makes its box");
        assert_eq!(bounds_of(&remade), bounds_of(&doc.state().objects[0].shape));
        assert_eq!(bounds_of(&remade).0[0], 1000.0);
    }

    #[test]
    fn a_turn_and_a_uniform_scale_keep_the_record() {
        let mut doc = Document::default();
        let id = boxed(
            &mut doc,
            &BoxFrame::new([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [2.0, 3.0, 4.0]),
        );
        doc.transform(&[id], &Similarity::rotation([0.0; 3], [0.0, 0.0, 1.0], 0.5));
        doc.transform(&[id], &Similarity::scaling([0.0; 3], 2.0));
        let recipe = doc
            .recipe_of(id)
            .expect("a turn and a uniform scale keep the record");
        let remade = recipe.remade_shape().expect("remade");
        assert_eq!(bounds_of(&remade), bounds_of(&doc.state().objects[0].shape));
    }

    #[test]
    fn a_fillet_or_other_replacement_ends_the_record() {
        let mut doc = Document::default();
        let id = boxed(
            &mut doc,
            &BoxFrame::new([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [2.0, 3.0, 4.0]),
        );
        doc.replace(
            id,
            curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap(),
        );
        assert!(doc.recipe_of(id).is_none());
    }
}
