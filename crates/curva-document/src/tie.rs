//! Ties: where on an object a dimension's point was snapped, so the dimension follows the object
//! when it moves or changes (spec `annotation.md` §3, decision 0035).

use crate::annotation::Annotation;
use crate::opo::{OpoObject, PATH};
use crate::{Document, Shape};
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

mod face;
#[cfg(test)]
mod face_tests;
mod untouched;
pub use face::{FacePose, face_of_tie, face_pose};

/// Which line across a wall a point sits on: its left face, its centre line or its right face,
/// seen from the wall's first point towards its last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Face {
    /// The face on the left.
    Left,
    /// The centre line.
    Centre,
    /// The face on the right.
    Right,
}

/// Where a point sits along a wall's line: at its first point, at its last, or a distance from
/// its first point in model units (kept within the wall's length).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Along {
    /// At the wall's first point.
    Start,
    /// At the wall's last point.
    End,
    /// This far from the wall's first point.
    Distance(f64),
}

/// A place that a point can be tied to: on a curve, on a wall, or on an opening in a wall.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Place {
    /// Where the curve starts.
    Start,
    /// Where it ends.
    End,
    /// Half way along it.
    Mid,
    /// The centre of a circle, an arc or an ellipse.
    Center,
    /// A corner of a line or polyline, by its number among the curve's points (a point object
    /// has one, number 0).
    Corner(usize),
    /// The middle of a line's or polyline's segment, by number: segment `i` runs from corner `i`
    /// to the next.
    SegmentMid(usize),
    /// A line across a wall, at a place along it: its end, or a distance along its face.
    WallFace {
        /// Which face of the wall.
        face: Face,
        /// Where along it.
        along: Along,
    },
    /// The left (`right: false`) or right edge of an opening in its wall, along the wall's centre
    /// line.
    OpeningEdge {
        /// Whether it is the right edge.
        right: bool,
    },
    /// A face of a solid, by its number in the tie's `part`: the point on the face nearest to where
    /// the tie was last seen. A slope mark on a face is tied this way.
    Face,
}

/// Where a point is tied: an object, the part of it (a joined curve's segment, or an edge of a
/// surface or solid), the place on that part, and where that place was when last seen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tie {
    /// The object's id.
    pub object: u64,
    /// For a joined curve, which segment; for a surface or solid, which edge, numbered as
    /// `Body::edge_curves` lists them; `None` for the whole of a single curve.
    pub part: Option<usize>,
    /// The place on the curve or part.
    pub place: Place,
    /// Where the place was when the tie was made or last followed.
    pub at: Point,
    /// For a face: the face's centre and direction when the tie was made or last followed. The
    /// number of a face can change when its solid is rebuilt; its pose finds the face again.
    /// `None` for ties made before poses were kept, which use the face's number.
    #[serde(default)]
    pub face: Option<FacePose>,
}

/// The middle of the segment from `a` to `b`.
fn middle(a: Point, b: Point) -> Point {
    [
        (a[0] + b[0]) / 2.0,
        (a[1] + b[1]) / 2.0,
        (a[2] + b[2]) / 2.0,
    ]
}

/// The corners of a line, a polyline or a point object, and whether it closes back to the
/// first; `None` for other curves.
fn corners(curve: &Curve) -> Option<(Vec<Point>, bool)> {
    match curve {
        Curve::Point { at } => Some((vec![*at], false)),
        Curve::Line { start, end } => Some((vec![*start, *end], false)),
        Curve::Polyline { points, closed } => Some((points.clone(), *closed)),
        _ => None,
    }
}

/// Where `place` is on a single curve, if the curve has it.
#[must_use]
pub fn place_on(curve: &Curve, place: Place) -> Option<Point> {
    match place {
        Place::Start => curve.sample().ok()?.first().copied(),
        Place::End => curve.sample().ok()?.last().copied(),
        Place::Mid => curve.divided(2).ok()?.get(1).copied(),
        Place::Center => match curve {
            Curve::Circle { centre, .. } | Curve::Arc { centre, .. } => Some(*centre),
            _ => curve.as_ellipse().map(|e| e.centre),
        },
        Place::Corner(i) => corners(curve)?.0.get(i).copied(),
        Place::SegmentMid(i) => {
            let (points, closed) = corners(curve)?;
            let segments = if closed {
                points.len()
            } else {
                points.len().saturating_sub(1)
            };
            (i < segments).then(|| middle(points[i], points[(i + 1) % points.len()]))
        }
        // Walls and openings are not curves: see `place_of` and `Document::tie_point`.
        Place::WallFace { .. } | Place::OpeningEdge { .. } | Place::Face => None,
    }
}

/// A wall's line in model units: its first point, its unit direction in plan, its length and its
/// total thickness.
struct WallGeometry {
    a: Point,
    u: [f64; 2],
    length: f64,
    thickness: f64,
}

/// A wall's geometry from its path and its thickness, in model units. The thickness is the total
/// of its layers, else its own `thickness`, else none; both are kept in metres.
fn wall_geometry(wall: &OpoObject, per_metre: f64) -> Option<WallGeometry> {
    let path = wall.inputs.get(PATH)?;
    let (a, b) = (path.first()?, path.last()?);
    let length = (b[0] - a[0]).hypot(b[1] - a[1]);
    if length <= f64::EPSILON {
        return None;
    }
    let layers = wall
        .values
        .get("layers")
        .and_then(serde_json::Value::as_array)
        .filter(|layers| !layers.is_empty())
        .map(|layers| {
            layers
                .iter()
                .filter_map(|layer| layer.get("thickness").and_then(serde_json::Value::as_f64))
                .sum::<f64>()
        });
    let metres = layers
        .or_else(|| {
            wall.values
                .get("thickness")
                .and_then(serde_json::Value::as_f64)
        })
        .unwrap_or(0.0);
    Some(WallGeometry {
        a: *a,
        u: [(b[0] - a[0]) / length, (b[1] - a[1]) / length],
        length,
        thickness: metres * per_metre,
    })
}

/// The point on a wall's face or centre line at `along`, at the wall's first point's height.
fn wall_point(geometry: &WallGeometry, face: Face, along: Along) -> Point {
    let distance = match along {
        Along::Start => 0.0,
        Along::End => geometry.length,
        Along::Distance(d) => d.clamp(0.0, geometry.length),
    };
    let offset = match face {
        Face::Left => geometry.thickness / 2.0,
        Face::Centre => 0.0,
        Face::Right => -geometry.thickness / 2.0,
    };
    let [ux, uy] = geometry.u;
    let (nx, ny) = (-uy, ux);
    [
        geometry.a[0] + ux * distance + nx * offset,
        geometry.a[1] + uy * distance + ny * offset,
        geometry.a[2],
    ]
}

/// Where a tie's place is on a shape now, if the shape still has that part and place. `per_metre`
/// is the model's units per metre.
#[must_use]
pub fn place_of(shape: &Shape, part: Option<usize>, place: Place, per_metre: f64) -> Option<Point> {
    match (shape, part, place) {
        (Shape::Curve(curve), None, _) => place_on(curve, place),
        (Shape::Curve(Curve::Compound { segments }), Some(i), _) => {
            place_on(segments.get(i)?, place)
        }
        (Shape::Body(body), Some(i), _) => place_on(body.edge_curves().ok()?.get(i)?, place),
        (Shape::Opo(wall), None, Place::WallFace { face, along }) => {
            Some(wall_point(&wall_geometry(wall, per_metre)?, face, along))
        }
        _ => None,
    }
}

/// Whether two points are the same, allowing for rounding.
fn same(a: Point, b: Point) -> bool {
    let size = a.iter().chain(&b).fold(1.0_f64, |m, v| m.max(v.abs()));
    curva_kernel::gap(a, b) <= 1e-9 * size
}

/// The points of an annotation that can be tied, in order: a linear dimension's two measured
/// points, an ordinate dimension's measured point; none for other annotation.
#[must_use]
pub fn tied_points(annotation: &Annotation) -> Vec<Point> {
    match annotation {
        Annotation::Dimension(d) => vec![d.first, d.second],
        Annotation::Ordinate(d) => vec![d.point],
        Annotation::Level(l) => vec![l.point],
        Annotation::Slope(s) => vec![s.point],
        _ => Vec::new(),
    }
}

/// The annotation with its tied points, in `tied_points` order, moved to `points`.
fn with_tied_points(annotation: &Annotation, points: &[Point]) -> Annotation {
    let mut moved = annotation.clone();
    match (&mut moved, points) {
        (Annotation::Dimension(d), [first, second]) => {
            d.first = *first;
            d.second = *second;
        }
        (Annotation::Ordinate(d), [point]) => d.point = *point,
        (Annotation::Level(l), [point]) => l.point = *point,
        (Annotation::Slope(s), [point]) => s.point = *point,
        _ => {}
    }
    moved
}

/// What becomes of one tied point: the tie as it now is, if it holds, and where the point goes.
fn follow(tie: Tie, point: Point, now: Option<Point>) -> (Option<Tie>, Point) {
    match now {
        // The object or the place on it is gone: the point stays, untied.
        None => (None, point),
        // The point is at the place (both moved together, or neither): the tie holds.
        Some(now) if same(point, now) => (Some(Tie { at: now, ..tie }), point),
        // The object changed and the point did not: the point follows.
        Some(now) if same(point, tie.at) => (Some(Tie { at: now, ..tie }), now),
        // The point was moved by itself: the tie is dropped, as in Rhino.
        Some(_) => (None, point),
    }
}

impl Document {
    /// Where a tie's place is now, if its object is still there with that part and place.
    #[must_use]
    pub fn tie_point(&self, tie: &Tie) -> Option<Point> {
        let object = self.state.object(tie.object)?;
        let per_metre = 1000.0 / self.state.unit.millimetres();
        match (tie.place, &object.shape) {
            (Place::OpeningEdge { right }, Shape::Opo(opening)) => {
                self.opening_edge(opening, right, per_metre)
            }
            (Place::Face, Shape::Body(body)) => {
                let face = face_of_tie(body, tie)?;
                body.face_closest_point(face, tie.at).ok()
            }
            _ => place_of(&object.shape, tie.part, tie.place, per_metre),
        }
    }

    /// The left or right edge of an opening, on its wall's centre line: its host's distance along
    /// the wall, less or plus half its nominal width (both in model units). None when it has no
    /// host, or the host is not a wall with a path.
    fn opening_edge(&self, opening: &OpoObject, right: bool, per_metre: f64) -> Option<Point> {
        let host = opening.host.as_ref()?;
        let Shape::Opo(wall) = &self.state.object(host.wall)?.shape else {
            return None;
        };
        let geometry = wall_geometry(wall, per_metre)?;
        let width = opening
            .values
            .get("nominal_width")
            .and_then(serde_json::Value::as_f64)?
            * per_metre;
        let half = if right { width / 2.0 } else { -width / 2.0 };
        Some(wall_point(
            &geometry,
            Face::Centre,
            Along::Distance(host.distance + half),
        ))
    }

    /// Notes the tie that came with the point being clicked, for a command to keep, or clears
    /// it once the click is handled.
    pub fn set_pick_tie(&mut self, tie: Option<Tie>) {
        self.pick_tie = tie;
    }

    /// The tie that came with the clicked point `at`, if there is one and the point was not moved
    /// after it snapped (by a typed distance, ortho or a guide).
    #[must_use]
    pub fn pick_tie_at(&self, at: Point) -> Option<Tie> {
        self.pick_tie
            .filter(|tie| same(tie.at, at))
            .map(|tie| Tie { at, ..tie })
    }

    /// Replaces object `id`'s shape after its picked points were moved by hand. A tied point that
    /// moved loses its tie, unless it now sits on an object (a snap, `pick_tie_at`), so a later
    /// change to the object does not pull it back to the old place.
    pub fn replace_moved_shape(&mut self, id: u64, shape: Shape) {
        let before = match self.state.object(id).map(|o| &o.shape) {
            Some(Shape::Annotation(annotation)) => tied_points(annotation),
            _ => Vec::new(),
        };
        let after = match &shape {
            Shape::Annotation(annotation) => tied_points(annotation),
            _ => Vec::new(),
        };
        if before.is_empty() {
            self.replace_shape(id, shape);
            return;
        }
        let mut ties = self.ties_of(id);
        ties.resize(after.len(), None);
        for (i, (old, new)) in before.iter().zip(&after).enumerate() {
            if !same(*old, *new) {
                ties[i] = self.pick_tie_at(*new);
            }
        }
        self.replace_shape(id, shape);
        self.set_ties(id, ties);
    }

    /// Ties object `id`'s points, in `tied_points` order.
    pub fn set_ties(&mut self, id: u64, ties: Vec<Option<Tie>>) {
        let ties = if ties.iter().all(Option::is_none) {
            Vec::new()
        } else {
            ties
        };
        if let Some(object) = self.state.object_mut(id) {
            std::sync::Arc::make_mut(object).ties = ties;
        }
    }

    /// Where object `id`'s points are tied, in `tied_points` order; empty when none is.
    #[must_use]
    pub fn ties_of(&self, id: u64) -> Vec<Option<Tie>> {
        self.state
            .objects
            .iter()
            .find(|o| o.id == id)
            .map(|o| o.ties.clone())
            .unwrap_or_default()
    }

    /// Moves every tied dimension whose objects changed. A dimension whose tied points all
    /// moved the same way moves whole, its line and text with them; otherwise only its points
    /// move.
    pub(crate) fn refresh_ties(&mut self) {
        let (mut lost, mut marks) = (0, 0);
        for index in 0..self.state.objects.len() {
            let object = &self.state.objects[index];
            if object.ties.iter().all(Option::is_none) {
                continue;
            }
            let Shape::Annotation(annotation) = &object.shape else {
                continue;
            };
            let mark = is_mark(annotation);
            let points = tied_points(annotation);
            let mut ties = object.ties.clone();
            ties.resize(points.len(), None);
            let mut moved = points.clone();
            for (slot, tie) in ties.iter_mut().enumerate() {
                if let Some(held) = *tie {
                    let now = self.tie_point(&held);
                    if now.is_none() {
                        lost += usize::from(!mark);
                        marks += usize::from(mark);
                    }
                    (*tie, moved[slot]) = follow(held, points[slot], now);
                    if let Some(kept) = *tie {
                        *tie = Some(self.reposed_tie(kept));
                    }
                }
            }
            let shifts: Vec<Point> = points
                .iter()
                .zip(&moved)
                .map(|(p, m)| std::array::from_fn(|i| m[i] - p[i]))
                .collect();
            let whole = matches!(annotation, Annotation::Dimension(_))
                && shifts.iter().all(|s| same(*s, shifts[0]))
                && !same(shifts[0], [0.0; 3]);
            let changed = if whole {
                annotation.translated(shifts[0])
            } else {
                with_tied_points(annotation, &moved)
            };
            if ties.iter().all(Option::is_none) {
                ties.clear();
            }
            let changed = self.reread_slope(changed, ties.first().copied().flatten());
            let shape_changed = changed != *annotation;
            if !shape_changed && ties == object.ties {
                continue;
            }
            let object = std::sync::Arc::make_mut(&mut self.state.objects[index]);
            if shape_changed {
                object.shape = Shape::Annotation(changed);
            }
            object.ties = ties;
        }
        say_lost(lost, marks);
    }
}

/// Whether `annotation` is a mark (a level or a slope mark), as opposed to a dimension.
fn is_mark(annotation: &Annotation) -> bool {
    matches!(annotation, Annotation::Level(_) | Annotation::Slope(_))
}

/// Writes the notices for lost ties: one for the dimension ends that lost theirs, one for the
/// marks that lost their tie to their face. Each is written only when there is one to say.
pub(crate) fn say_lost(dimensions: usize, marks: usize) {
    if dimensions > 0 {
        let log =
            format!("{dimensions} dimension end(s) lost their tie: the object or place is gone");
        crate::log_file::say(TIE_LOST, vec![dimensions.to_string()], &log);
    }
    if marks > 0 {
        let log = format!("{marks} mark(s) lost their tie to their face");
        crate::log_file::say(MARK_TIE_LOST, vec![marks.to_string()], &log);
    }
}

/// The notice, as a catalogue key, that a dimension's tied end lost its object (it stays where it
/// was, untied), in `curva-commands`' catalogue.
pub const TIE_LOST: &str = "ui.dimension_tie_lost";

/// The notice, as a catalogue key, that a mark is no longer tied to its face (it stays where it
/// was, untied). A mark is not a dimension, so it does not get the dimension notice.
pub const MARK_TIE_LOST: &str = "ui.mark_tie_lost";

#[cfg(test)]
mod moved_tie_tests;
#[cfg(test)]
mod tests;
