//! Memory for primitives made from a frame and sizes, so a move, turn or uniform scale carries
//! the record along and a size can change afterwards. A non-uniform scale, a boolean or an edge
//! fillet ends it, as the shape is then no longer the primitive's.

use crate::Shape;
use crate::history::Recipe;
/// A box made from a frame and sizes (`primitive_record`); it has no inputs.
pub const BOX: &str = "box";
/// A sphere made from its centre and radius (`primitive_record`).
pub const SPHERE: &str = "sphere";
/// A cylinder made from its base circle and height (`primitive_record`).
pub const CYLINDER: &str = "cylinder";
/// A cone made from its base circle and apex (`primitive_record`).
pub const CONE: &str = "cone";
/// A torus made from its ring and tube radii (`primitive_record`).
pub const TORUS: &str = "torus";
/// A tube made from its two radii and height (`primitive_record`).
pub const TUBE: &str = "tube";

use curva_kernel::{Body, Curve, Point, Similarity, cross, dot, sub};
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

/// A sphere: its centre and radius.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SphereFrame {
    /// The centre.
    pub centre: Point,
    /// The radius.
    pub radius: f64,
}

/// A cylinder: the centre of its base circle, the unit directions of that circle's axes, the unit
/// direction the height goes, the radius, the height, and whether its ends are closed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CylinderFrame {
    /// The centre of the base circle where the height starts.
    pub start: Point,
    /// The unit direction of the circle's first axis.
    pub x: Point,
    /// The unit direction of the circle's second axis.
    pub y: Point,
    /// The unit direction the height goes.
    pub axis: Point,
    /// The radius.
    pub radius: f64,
    /// The height.
    pub length: f64,
    /// Whether the ends are closed (a solid).
    pub solid: bool,
}

/// A cone: its base circle's centre, the unit directions of its axes, the base radius, the apex
/// (any point, so an oblique cone keeps its apex), and whether the base is closed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConeFrame {
    /// The centre of the base circle.
    pub centre: Point,
    /// The unit direction of the base circle's first axis.
    pub x: Point,
    /// The unit direction of the base circle's second axis.
    pub y: Point,
    /// The base radius.
    pub radius: f64,
    /// The apex.
    pub apex: Point,
    /// Whether the base is closed (a solid).
    pub solid: bool,
}

/// A torus: its centre, the unit direction of its ring's first axis, the unit direction of its
/// axis (the ring's second axis), the ring's radius and the tube's radius.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TorusFrame {
    /// The centre.
    pub centre: Point,
    /// The unit direction from the centre to the ring's first point.
    pub x: Point,
    /// The unit direction of the torus's axis.
    pub axis: Point,
    /// The radius of the ring through the middle of the tube.
    pub ring: f64,
    /// The radius of the tube.
    pub tube: f64,
}

/// A tube: its outer and inner rings' centre, the unit directions of the rings' axes, the unit
/// direction the height goes, the two radii and the height.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TubeFrame {
    /// The centre of the rings where the height starts.
    pub start: Point,
    /// The unit direction of the rings' first axis.
    pub x: Point,
    /// The unit direction of the rings' second axis.
    pub y: Point,
    /// The unit direction the height goes.
    pub axis: Point,
    /// The outer radius.
    pub outer: f64,
    /// The inner radius.
    pub inner: f64,
    /// The height.
    pub length: f64,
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

/// The factor every one of `sides` is scaled by, if they are all scaled alike (a similarity that
/// is not a stretch); `None` otherwise.
fn uniform(sides: &[Point]) -> Option<f64> {
    let lengths: Vec<f64> = sides.iter().map(|v| length(*v)).collect();
    let f = *lengths.first()?;
    let alike = lengths.iter().all(|l| (l - f).abs() <= 1e-9 * f.max(1.0));
    (alike && f > 1e-12).then_some(f)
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
        let f = uniform(&[a, b, up])?;
        let size = self.size.map(|s| s * f);
        Some(Self::new(corner, a, b, size))
    }
}

impl SphereFrame {
    /// The sphere this frame makes, if it is a real one.
    #[must_use]
    pub fn body(&self) -> Option<Body> {
        Body::sphere(self.centre, self.radius).ok()
    }

    /// The frame moved by `by`.
    #[must_use]
    pub fn translated(&self, by: Point) -> Self {
        Self {
            centre: add(self.centre, by),
            radius: self.radius,
        }
    }

    /// The frame changed by a similarity; `None` for a stretch, which a sphere cannot keep.
    #[must_use]
    pub fn mapped(&self, change: &Similarity) -> Option<Self> {
        let centre = change.point(self.centre);
        let side = |v: Point| sub(change.point(add(self.centre, v)), centre);
        let f = uniform(&[
            side([1.0, 0.0, 0.0]),
            side([0.0, 1.0, 0.0]),
            side([0.0, 0.0, 1.0]),
        ])?;
        Some(Self {
            centre,
            radius: self.radius * f,
        })
    }
}

impl TubeFrame {
    /// A frame from the start, the directions (made unit), the two radii and the height.
    #[must_use]
    pub fn new(
        start: Point,
        x: Point,
        y: Point,
        axis: Point,
        outer: f64,
        inner: f64,
        length: f64,
    ) -> Self {
        Self {
            start,
            x: unit(x),
            y: unit(y),
            axis: unit(axis),
            outer,
            inner,
            length,
        }
    }

    /// The tube this frame makes, if it is a real one.
    #[must_use]
    pub fn body(&self) -> Option<Body> {
        let rings = [
            Curve::circle_on(self.start, self.outer, self.x, self.y).ok()?,
            Curve::circle_on(self.start, self.inner, self.x, self.y).ok()?,
        ];
        Body::extruded(&rings, self.axis, self.length, true).ok()
    }

    /// The frame moved by `by`.
    #[must_use]
    pub fn translated(&self, by: Point) -> Self {
        Self {
            start: add(self.start, by),
            ..self.clone()
        }
    }

    /// The frame changed by a similarity; `None` for a stretch.
    #[must_use]
    pub fn mapped(&self, change: &Similarity) -> Option<Self> {
        let start = change.point(self.start);
        let side = |v: Point| sub(change.point(add(self.start, v)), start);
        let (a, b, axis) = (side(self.x), side(self.y), side(self.axis));
        let f = uniform(&[a, b, axis])?;
        Some(Self::new(
            start,
            a,
            b,
            axis,
            self.outer * f,
            self.inner * f,
            self.length * f,
        ))
    }
}

impl TorusFrame {
    /// A frame from the centre, the directions (made unit) and the two radii.
    #[must_use]
    pub fn new(centre: Point, x: Point, axis: Point, ring: f64, tube: f64) -> Self {
        Self {
            centre,
            x: unit(x),
            axis: unit(axis),
            ring,
            tube,
        }
    }

    /// The torus this frame makes, if it is a real one.
    #[must_use]
    pub fn body(&self) -> Option<Body> {
        let at = add(self.centre, self.x.map(|c| c * self.ring));
        let ring = Curve::circle_on(at, self.tube, self.x, self.axis).ok()?;
        Body::revolved(&[ring], self.centre, self.axis, std::f64::consts::TAU, true).ok()
    }

    /// The frame moved by `by`.
    #[must_use]
    pub fn translated(&self, by: Point) -> Self {
        Self {
            centre: add(self.centre, by),
            ..self.clone()
        }
    }

    /// The frame changed by a similarity; `None` for a stretch.
    #[must_use]
    pub fn mapped(&self, change: &Similarity) -> Option<Self> {
        let centre = change.point(self.centre);
        let side = |v: Point| sub(change.point(add(self.centre, v)), centre);
        let (x, axis) = (side(self.x), side(self.axis));
        let across = side(unit(cross(self.x, self.axis)));
        let f = uniform(&[x, axis, across])?;
        Some(Self::new(centre, x, axis, self.ring * f, self.tube * f))
    }
}

impl ConeFrame {
    /// A frame from the base centre, its axes (made unit), radius, apex and whether it is solid.
    #[must_use]
    pub fn new(centre: Point, x: Point, y: Point, radius: f64, apex: Point, solid: bool) -> Self {
        Self {
            centre,
            x: unit(x),
            y: unit(y),
            radius,
            apex,
            solid,
        }
    }

    /// The cone this frame makes, if it is a real one.
    #[must_use]
    pub fn body(&self) -> Option<Body> {
        let circle = Curve::circle_on(self.centre, self.radius, self.x, self.y).ok()?;
        Body::extruded_to_point(&circle, self.apex, self.solid).ok()
    }

    /// The frame moved by `by`.
    #[must_use]
    pub fn translated(&self, by: Point) -> Self {
        Self {
            centre: add(self.centre, by),
            apex: add(self.apex, by),
            ..self.clone()
        }
    }

    /// The frame changed by a similarity; `None` for a stretch.
    #[must_use]
    pub fn mapped(&self, change: &Similarity) -> Option<Self> {
        let centre = change.point(self.centre);
        let side = |v: Point| sub(change.point(add(self.centre, v)), centre);
        let (a, b) = (side(self.x), side(self.y));
        let up = side(unit(cross(self.x, self.y)));
        let f = uniform(&[a, b, up])?;
        Some(Self::new(
            centre,
            a,
            b,
            self.radius * f,
            change.point(self.apex),
            self.solid,
        ))
    }
}

impl CylinderFrame {
    /// A frame from its start, the directions (made unit), radius, height and whether it is solid.
    #[must_use]
    pub fn new(
        start: Point,
        x: Point,
        y: Point,
        axis: Point,
        radius: f64,
        length: f64,
        solid: bool,
    ) -> Self {
        Self {
            start,
            x: unit(x),
            y: unit(y),
            axis: unit(axis),
            radius,
            length,
            solid,
        }
    }

    /// The cylinder this frame makes, if it is a real one.
    #[must_use]
    pub fn body(&self) -> Option<Body> {
        let circle = Curve::circle_on(self.start, self.radius, self.x, self.y).ok()?;
        Body::extruded(&[circle], self.axis, self.length, self.solid).ok()
    }

    /// The frame moved by `by`.
    #[must_use]
    pub fn translated(&self, by: Point) -> Self {
        Self {
            start: add(self.start, by),
            ..self.clone()
        }
    }

    /// The frame changed by a similarity; `None` for a stretch.
    #[must_use]
    pub fn mapped(&self, change: &Similarity) -> Option<Self> {
        let start = change.point(self.start);
        let side = |v: Point| sub(change.point(add(self.start, v)), start);
        let (a, b, axis) = (side(self.x), side(self.y), side(self.axis));
        let f = uniform(&[a, b, axis])?;
        Some(Self::new(
            start,
            a,
            b,
            axis,
            self.radius * f,
            self.length * f,
            self.solid,
        ))
    }
}

impl Recipe {
    /// Whether `maker` is one of the primitives, whose records carry their frame.
    pub(crate) fn is_primitive(maker: &str) -> bool {
        matches!(maker, BOX | SPHERE | CYLINDER | CONE | TORUS | TUBE)
    }

    /// The sizes this record keeps, one per row in Properties, as (label key, value). Values are in
    /// the document's unit. Empty for records that are not primitives with sizes.
    #[must_use]
    pub fn sizes(&self) -> Vec<(&'static str, f64)> {
        match self.maker() {
            BOX => self
                .options_as::<BoxFrame>()
                .map(|f| {
                    vec![
                        ("ui.properties.size.width", f.size[0]),
                        ("ui.properties.size.depth", f.size[1]),
                        ("ui.properties.size.height", f.size[2]),
                    ]
                })
                .unwrap_or_default(),
            SPHERE => self
                .options_as::<SphereFrame>()
                .map(|f| vec![("ui.properties.size.radius", f.radius)])
                .unwrap_or_default(),
            CYLINDER => self
                .options_as::<CylinderFrame>()
                .map(|f| {
                    vec![
                        ("ui.properties.size.radius", f.radius),
                        ("ui.properties.size.height", f.length),
                    ]
                })
                .unwrap_or_default(),
            CONE => self
                .options_as::<ConeFrame>()
                .map(|f| {
                    vec![
                        ("ui.properties.size.radius", f.radius),
                        ("ui.properties.size.height", length(sub(f.apex, f.centre))),
                    ]
                })
                .unwrap_or_default(),
            TORUS => self
                .options_as::<TorusFrame>()
                .map(|f| {
                    vec![
                        ("ui.properties.size.ring", f.ring),
                        ("ui.properties.size.tube", f.tube),
                    ]
                })
                .unwrap_or_default(),
            TUBE => self
                .options_as::<TubeFrame>()
                .map(|f| {
                    vec![
                        ("ui.properties.size.outer", f.outer),
                        ("ui.properties.size.inner", f.inner),
                        ("ui.properties.size.height", f.length),
                    ]
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The record with its size at `row` set to `value`, or `None` when the value is refused:
    /// zero or less, or no such size.
    #[must_use]
    pub fn with_size(&self, row: usize, value: f64) -> Option<Self> {
        if !value.is_finite() || value <= 1e-9 {
            return None;
        }
        match self.maker() {
            BOX => {
                let mut frame: BoxFrame = self.options_as()?;
                *frame.size.get_mut(row)? = value;
                Some(Self::primitive_box(&frame))
            }
            SPHERE if row == 0 => {
                let mut frame: SphereFrame = self.options_as()?;
                frame.radius = value;
                Some(Self::primitive_sphere(&frame))
            }
            CYLINDER => {
                let mut frame: CylinderFrame = self.options_as()?;
                match row {
                    0 => frame.radius = value,
                    1 => frame.length = value,
                    _ => return None,
                }
                Some(Self::primitive_cylinder(&frame))
            }
            CONE => {
                let mut frame: ConeFrame = self.options_as()?;
                match row {
                    0 => frame.radius = value,
                    // The height is measured along the apex's own direction from the centre.
                    1 => {
                        let direction = sub(frame.apex, frame.centre);
                        if length(direction) <= 1e-12 {
                            return None;
                        }
                        frame.apex = add(frame.centre, unit(direction).map(|c| c * value));
                    }
                    _ => return None,
                }
                Some(Self::primitive_cone(&frame))
            }
            TORUS => {
                let mut frame: TorusFrame = self.options_as()?;
                match row {
                    0 if value > frame.tube => frame.ring = value,
                    1 if value < frame.ring => frame.tube = value,
                    _ => return None,
                }
                Some(Self::primitive_torus(&frame))
            }
            TUBE => {
                let mut frame: TubeFrame = self.options_as()?;
                match row {
                    0 if value > frame.inner => frame.outer = value,
                    1 if value < frame.outer => frame.inner = value,
                    2 => frame.length = value,
                    _ => return None,
                }
                Some(Self::primitive_tube(&frame))
            }
            _ => None,
        }
    }

    /// Whether this record is one of the primitives, whose frame it keeps.
    #[must_use]
    pub fn is_primitive_record(&self) -> bool {
        Self::is_primitive(self.maker())
    }

    /// The record of a box made from `frame`.
    #[must_use]
    pub fn primitive_box(frame: &crate::BoxFrame) -> Self {
        Self::new(BOX, frame, Vec::new())
    }

    /// The record of a sphere made from `frame`.
    #[must_use]
    pub fn primitive_sphere(frame: &crate::SphereFrame) -> Self {
        Self::new(SPHERE, frame, Vec::new())
    }

    /// The record of a tube made from `frame`.
    #[must_use]
    pub fn primitive_tube(frame: &crate::TubeFrame) -> Self {
        Self::new(TUBE, frame, Vec::new())
    }

    /// The record of a torus made from `frame`.
    #[must_use]
    pub fn primitive_torus(frame: &crate::TorusFrame) -> Self {
        Self::new(TORUS, frame, Vec::new())
    }

    /// The record of a cone made from `frame`.
    #[must_use]
    pub fn primitive_cone(frame: &crate::ConeFrame) -> Self {
        Self::new(CONE, frame, Vec::new())
    }

    /// The record of a cylinder made from `frame`.
    #[must_use]
    pub fn primitive_cylinder(frame: &crate::CylinderFrame) -> Self {
        Self::new(CYLINDER, frame, Vec::new())
    }

    /// The shape a primitive record makes now (`None` for other records).
    #[must_use]
    pub fn remade_shape(&self) -> Option<Shape> {
        if Self::is_primitive(self.maker()) {
            self.make(&[])
        } else {
            None
        }
    }

    /// The shape a primitive record makes from its frame.
    pub(crate) fn make_primitive(&self) -> Option<Shape> {
        match self.maker() {
            BOX => self.options_as::<crate::BoxFrame>()?.body(),
            SPHERE => self.options_as::<crate::SphereFrame>()?.body(),
            CYLINDER => self.options_as::<crate::CylinderFrame>()?.body(),
            CONE => self.options_as::<crate::ConeFrame>()?.body(),
            TORUS => self.options_as::<crate::TorusFrame>()?.body(),
            TUBE => self.options_as::<crate::TubeFrame>()?.body(),
            _ => None,
        }
        .map(Shape::Body)
    }

    /// The record after a move: a primitive keeps it; other records end (`None`).
    pub fn translated(&self, by: Point) -> Option<Self> {
        let maker = self.maker();
        let moved = match maker {
            BOX => Self::new(
                maker,
                &self.options_as::<crate::BoxFrame>()?.translated(by),
                Vec::new(),
            ),
            SPHERE => Self::new(
                maker,
                &self.options_as::<crate::SphereFrame>()?.translated(by),
                Vec::new(),
            ),
            CYLINDER => Self::new(
                maker,
                &self.options_as::<crate::CylinderFrame>()?.translated(by),
                Vec::new(),
            ),
            CONE => Self::new(
                maker,
                &self.options_as::<crate::ConeFrame>()?.translated(by),
                Vec::new(),
            ),
            TORUS => Self::new(
                maker,
                &self.options_as::<crate::TorusFrame>()?.translated(by),
                Vec::new(),
            ),
            TUBE => Self::new(
                maker,
                &self.options_as::<crate::TubeFrame>()?.translated(by),
                Vec::new(),
            ),
            _ => return None,
        };
        Some(moved)
    }

    /// The record after a similarity: a primitive keeps it unless the change stretches it.
    pub fn mapped(&self, change: &Similarity) -> Option<Self> {
        let maker = self.maker();
        let changed = match maker {
            BOX => Self::new(
                maker,
                &self.options_as::<crate::BoxFrame>()?.mapped(change)?,
                Vec::new(),
            ),
            SPHERE => Self::new(
                maker,
                &self.options_as::<crate::SphereFrame>()?.mapped(change)?,
                Vec::new(),
            ),
            CYLINDER => Self::new(
                maker,
                &self.options_as::<crate::CylinderFrame>()?.mapped(change)?,
                Vec::new(),
            ),
            CONE => Self::new(
                maker,
                &self.options_as::<crate::ConeFrame>()?.mapped(change)?,
                Vec::new(),
            ),
            TORUS => Self::new(
                maker,
                &self.options_as::<crate::TorusFrame>()?.mapped(change)?,
                Vec::new(),
            ),
            TUBE => Self::new(
                maker,
                &self.options_as::<crate::TubeFrame>()?.mapped(change)?,
                Vec::new(),
            ),
            _ => return None,
        };
        Some(changed)
    }
}

impl crate::Document {
    /// Gives a primitive a new record and makes its shape again from it, as a change of its sizes
    /// in Properties does. Only an object that already remembers a primitive changes; the caller
    /// records the change as one undo step. Returns whether it changed.
    pub fn set_primitive_record(&mut self, id: u64, recipe: Recipe) -> bool {
        let remembers = self.state.object(id).is_some_and(|o| o.recipe.is_some());
        if !remembers || !recipe.is_primitive_record() {
            return false;
        }
        let Some(shape) = recipe.remade_shape() else {
            return false;
        };
        self.replace_shape(id, shape);
        self.record_recipe(id, recipe);
        true
    }

    /// The sizes the primitive `id` remembers, as Properties shows them (`None` without a record).
    #[must_use]
    pub fn primitive_sizes(&self, id: u64) -> Option<Vec<(&'static str, f64)>> {
        self.recipe_of(id)
            .filter(Recipe::is_primitive_record)
            .map(|r| r.sizes())
    }

    /// Sets size `row` of each primitive in `ids` to `value`, as one undo step. Nothing changes
    /// when the value is refused (zero, or no such size for one of them): the returned key says
    /// why, for the message to show.
    pub fn set_primitive_size(
        &mut self,
        ids: &[u64],
        row: usize,
        value: f64,
    ) -> Result<(), &'static str> {
        let mut changes = Vec::new();
        for &id in ids {
            let Some(recipe) = self.recipe_of(id).filter(Recipe::is_primitive_record) else {
                continue;
            };
            let changed = recipe.with_size(row, value).ok_or("error.size_refused")?;
            changes.push((id, changed));
        }
        if changes.is_empty() {
            return Ok(());
        }
        let before = self.state().clone();
        for (id, recipe) in changes {
            self.set_primitive_record(id, recipe);
        }
        self.record_change(before);
        Ok(())
    }

    /// Gives each copy of a primitive the record its original has, changed the way the copy is.
    pub(crate) fn copy_primitive_records(
        &mut self,
        originals: &[u64],
        copies: &[u64],
        record: &impl Fn(&Recipe) -> Option<Recipe>,
    ) {
        for (&original, &copy) in originals.iter().zip(copies) {
            let kept = self
                .state
                .object(original)
                .and_then(|o| o.recipe.as_ref())
                .and_then(record);
            if let Some(kept) = kept {
                self.record_recipe(copy, kept);
            }
        }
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

    #[test]
    fn a_cone_keeps_its_apex_through_a_move_and_scales_with_the_model() {
        let cone = ConeFrame::new(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            2.0,
            [0.0, 0.0, 6.0],
            true,
        );
        assert_eq!(cone.translated([1.0, 0.0, 0.0]).apex, [1.0, 0.0, 6.0]);
        let twice = cone
            .mapped(&Similarity::scaling([0.0; 3], 2.0))
            .expect("uniform");
        assert_eq!((twice.radius, twice.apex), (4.0, [0.0, 0.0, 12.0]));
        assert!(cone.body().is_some());
    }

    #[test]
    fn a_torus_keeps_its_rings_through_a_move_and_scales() {
        let torus = TorusFrame::new([0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 10.0, 2.0);
        assert_eq!(torus.translated([5.0, 0.0, 0.0]).centre, [5.0, 0.0, 0.0]);
        let twice = torus
            .mapped(&Similarity::scaling([0.0; 3], 2.0))
            .expect("uniform");
        assert_eq!((twice.ring, twice.tube), (20.0, 4.0));
        assert!(torus.body().is_some());
    }

    #[test]
    fn a_tube_keeps_both_radii_and_scales_them_together() {
        let tube = TubeFrame::new(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            5.0,
            3.0,
            10.0,
        );
        let twice = tube
            .mapped(&Similarity::scaling([0.0; 3], 2.0))
            .expect("uniform");
        assert_eq!((twice.outer, twice.inner, twice.length), (10.0, 6.0, 20.0));
        assert!(tube.body().is_some());
    }

    #[test]
    fn a_sphere_scales_its_radius_and_a_cylinder_its_radius_and_height() {
        let sphere = SphereFrame {
            centre: [1.0, 0.0, 0.0],
            radius: 2.0,
        };
        let twice = sphere
            .mapped(&Similarity::scaling([0.0; 3], 2.0))
            .expect("uniform");
        assert_eq!((twice.centre, twice.radius), ([2.0, 0.0, 0.0], 4.0));
        let cylinder = CylinderFrame::new(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            1.0,
            5.0,
            true,
        );
        let scaled = cylinder
            .mapped(&Similarity::scaling([0.0; 3], 3.0))
            .expect("uniform");
        assert_eq!((scaled.radius, scaled.length), (3.0, 15.0));
        assert!(cylinder.body().is_some());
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

    fn frame(x: f64) -> BoxFrame {
        BoxFrame::new(
            [x, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [2.0, 3.0, 4.0],
        )
    }

    #[test]
    fn a_move_keeps_the_record_and_it_remakes_the_moved_box() {
        let mut doc = Document::default();
        let id = boxed(&mut doc, &frame(0.0));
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
        let id = boxed(&mut doc, &frame(0.0));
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
        let id = boxed(&mut doc, &frame(0.0));
        doc.replace(
            id,
            curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap(),
        );
        assert!(doc.recipe_of(id).is_none());
    }

    #[test]
    fn a_size_row_changes_every_selected_box_as_one_undo_step() {
        let mut doc = Document::default();
        let a = boxed(&mut doc, &frame(0.0));
        let b = boxed(&mut doc, &frame(9.0));
        assert_eq!(
            doc.primitive_sizes(a).expect("rows")[2],
            ("ui.properties.size.height", 4.0)
        );
        doc.set_primitive_size(&[a, b], 2, 10.0).expect("a height");
        assert_eq!(doc.primitive_sizes(b).expect("rows")[2].1, 10.0);
        assert!(doc.undo(), "the change is one undo step");
        assert_eq!(doc.primitive_sizes(a).expect("rows")[2].1, 4.0);
        assert_eq!(doc.primitive_sizes(b).expect("rows")[2].1, 4.0);
    }

    #[test]
    fn a_refused_size_changes_nothing() {
        let mut doc = Document::default();
        let a = boxed(&mut doc, &frame(0.0));
        assert_eq!(
            doc.set_primitive_size(&[a], 0, 0.0),
            Err("error.size_refused")
        );
        assert_eq!(
            doc.set_primitive_size(&[a], 0, f64::NAN),
            Err("error.size_refused")
        );
        assert_eq!(doc.primitive_sizes(a).expect("rows")[0].1, 2.0);
    }

    #[test]
    fn a_cone_torus_and_tube_have_their_rows_and_refuse_what_the_command_refuses() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let cone = ConeFrame::new(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            2.0,
            [0.0, 0.0, 6.0],
            true,
        );
        let id = doc.add_shape(Shape::Body(cone.body().unwrap()));
        doc.record_recipe(id, Recipe::primitive_cone(&cone));
        assert_eq!(
            doc.primitive_sizes(id).expect("rows")[1],
            ("ui.properties.size.height", 6.0)
        );
        doc.set_primitive_size(&[id], 1, 9.0).expect("height");
        assert_eq!(doc.primitive_sizes(id).expect("rows")[1].1, 9.0);
        let torus = TorusFrame::new([0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 10.0, 2.0);
        let id = doc.add_shape(Shape::Body(torus.body().unwrap()));
        doc.record_recipe(id, Recipe::primitive_torus(&torus));
        assert_eq!(
            doc.set_primitive_size(&[id], 1, 10.0),
            Err("error.size_refused"),
            "a tube as wide as its ring"
        );
        assert_eq!(
            doc.set_primitive_size(&[id], 0, 1.0),
            Err("error.size_refused"),
            "a ring narrower than its tube"
        );
        doc.set_primitive_size(&[id], 0, 20.0)
            .expect("a wider ring");
        assert_eq!(doc.primitive_sizes(id).expect("rows")[0].1, 20.0);
        let tube = TubeFrame::new(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            5.0,
            3.0,
            10.0,
        );
        let id = doc.add_shape(Shape::Body(tube.body().unwrap()));
        doc.record_recipe(id, Recipe::primitive_tube(&tube));
        assert_eq!(
            doc.set_primitive_size(&[id], 0, 2.0),
            Err("error.size_refused"),
            "an outer radius inside the inner"
        );
        assert_eq!(
            doc.set_primitive_size(&[id], 1, 6.0),
            Err("error.size_refused"),
            "an inner radius outside the outer"
        );
        doc.set_primitive_size(&[id], 2, 12.0).expect("height");
        assert_eq!(doc.primitive_sizes(id).expect("rows")[2].1, 12.0);
    }

    #[test]
    fn a_sphere_and_a_cylinder_have_their_own_rows() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let sphere = SphereFrame {
            centre: [0.0; 3],
            radius: 2.0,
        };
        let id = doc.add_shape(Shape::Body(sphere.body().unwrap()));
        doc.record_recipe(id, Recipe::primitive_sphere(&sphere));
        assert_eq!(
            doc.primitive_sizes(id).expect("rows"),
            vec![("ui.properties.size.radius", 2.0)]
        );
        doc.set_primitive_size(&[id], 0, 5.0).expect("radius");
        assert_eq!(doc.primitive_sizes(id).expect("rows")[0].1, 5.0);
        let cylinder = CylinderFrame::new(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            1.0,
            5.0,
            true,
        );
        let id = doc.add_shape(Shape::Body(cylinder.body().unwrap()));
        doc.record_recipe(id, Recipe::primitive_cylinder(&cylinder));
        doc.set_primitive_size(&[id], 1, 8.0).expect("height");
        let (low, high) = doc.state().object(id).unwrap().shape.bounds().unwrap();
        assert!((high[2] - low[2] - 8.0).abs() < 1e-6);
        assert_eq!(
            doc.set_primitive_size(&[id], 2, 1.0),
            Err("error.size_refused"),
            "a cylinder has two sizes"
        );
    }
}
