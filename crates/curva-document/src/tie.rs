//! Ties: where on an object a dimension's point was snapped, so the dimension follows the object
//! when it moves or changes (spec `annotation.md` §3, decision 0035).

use crate::annotation::Annotation;
use crate::opo::{OpoObject, PATH};
use crate::{Document, Shape};
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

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
    WallFace { face: Face, along: Along },
    /// The left (`right: false`) or right edge of an opening in its wall, along the wall's centre
    /// line.
    OpeningEdge { right: bool },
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
        Place::WallFace { .. } | Place::OpeningEdge { .. } => None,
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

/// The user-text key under which a 3DM file keeps an object's ties.
pub const FILE_KEY: &str = "curva.ties";

/// A tie as a file keeps it: its object by a name the file knows (a uuid), the rest as it is.
#[derive(Serialize, Deserialize)]
struct TieText {
    object: String,
    part: Option<usize>,
    place: Place,
    at: Point,
}

/// The ties as the text a file keeps. Each tied object is named by `name_of`; a tie to an object
/// without a name is dropped.
#[must_use]
pub fn ties_text(ties: &[Option<Tie>], name_of: &dyn Fn(u64) -> Option<String>) -> Option<String> {
    let entries: Vec<Option<TieText>> = ties
        .iter()
        .map(|tie| {
            let tie = (*tie)?;
            Some(TieText {
                object: name_of(tie.object)?,
                part: tie.part,
                place: tie.place,
                at: tie.at,
            })
        })
        .collect();
    serde_json::to_string(&entries).ok()
}

/// The ties a file's text holds, each object found again by `id_of`. A tie to an object that is
/// not there is dropped; text that does not read gives no ties.
#[must_use]
pub fn ties_from_text(text: &str, id_of: &dyn Fn(&str) -> Option<u64>) -> Vec<Option<Tie>> {
    let entries: Vec<Option<TieText>> = serde_json::from_str(text).unwrap_or_default();
    entries
        .into_iter()
        .map(|entry| {
            let entry = entry?;
            Some(Tie {
                object: id_of(&entry.object)?,
                part: entry.part,
                place: entry.place,
                at: entry.at,
            })
        })
        .collect()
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

    /// How many edges each solid that a tie names has now.
    fn solid_edge_counts(&self) -> std::collections::BTreeMap<u64, usize> {
        let mut counts = std::collections::BTreeMap::new();
        for tie in self
            .state
            .objects
            .iter()
            .flat_map(|o| o.ties.iter().flatten())
            .filter(|t| t.part.is_some())
        {
            if counts.contains_key(&tie.object) {
                continue;
            }
            if let Some(Shape::Body(body)) = self.state.object(tie.object).map(|o| &o.shape) {
                if let Ok(edges) = body.edge_curves() {
                    counts.insert(tie.object, edges.len());
                }
            }
        }
        counts
    }

    /// The tie as it is now. A solid whose edge count changed may have renumbered its edges, so a
    /// tie whose edge at its index no longer holds the point is found again: on the edge with the
    /// same place that passes through the old point within the document's tolerance, and of those,
    /// the one nearest its old index. A solid with the same count, or none seen before, keeps its
    /// index, so an edge that is simply dragged takes its dimension along. Otherwise the tie is kept.
    fn refound(
        &self,
        tie: Tie,
        before: &std::collections::BTreeMap<u64, usize>,
        now: &std::collections::BTreeMap<u64, usize>,
    ) -> Tie {
        let (Some(part), Some(count)) = (tie.part, now.get(&tie.object)) else {
            return tie;
        };
        match before.get(&tie.object) {
            Some(old) if old != count => {}
            _ => return tie,
        }
        let Some(object) = self.state.object(tie.object) else {
            return tie;
        };
        let Shape::Body(body) = &object.shape else {
            return tie;
        };
        let per_metre = 1000.0 / self.state.unit.millimetres();
        if place_of(&object.shape, Some(part), tie.place, per_metre)
            .is_some_and(|p| same(p, tie.at))
        {
            return tie;
        }
        let Ok(edges) = body.edge_curves() else {
            return tie;
        };
        let tolerance = self.state.unit.tolerance();
        edges
            .iter()
            .enumerate()
            .filter_map(|(j, curve)| {
                let p = place_on(curve, tie.place)?;
                let gap = curva_kernel::gap(p, tie.at);
                (gap <= tolerance).then_some(j)
            })
            .min_by_key(|j| j.abs_diff(part))
            .map_or(tie, |j| Tie {
                part: Some(j),
                ..tie
            })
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
        let now = self.solid_edge_counts();
        let before = std::mem::replace(&mut self.tie_edge_counts, now.clone());
        for index in 0..self.state.objects.len() {
            let object = &self.state.objects[index];
            if object.ties.iter().all(Option::is_none) {
                continue;
            }
            let Shape::Annotation(annotation) = &object.shape else {
                continue;
            };
            let points = tied_points(annotation);
            let mut ties = object.ties.clone();
            ties.resize(points.len(), None);
            let mut moved = points.clone();
            for (slot, tie) in ties.iter_mut().enumerate() {
                if let Some(held) = *tie {
                    let held = self.refound(held, &before, &now);
                    (*tie, moved[slot]) = follow(held, points[slot], self.tie_point(&held));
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_on_lines_polylines_arcs_and_circles() {
        let polyline = Curve::Polyline {
            points: vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 2.0, 0.0]],
            closed: true,
        };
        assert_eq!(place_on(&polyline, Place::Corner(1)), Some([4.0, 0.0, 0.0]));
        assert_eq!(
            place_on(&polyline, Place::SegmentMid(0)),
            Some([2.0, 0.0, 0.0])
        );
        // A closed polyline's last segment returns to the first corner.
        assert_eq!(
            place_on(&polyline, Place::SegmentMid(2)),
            Some([2.0, 1.0, 0.0])
        );
        assert_eq!(place_on(&polyline, Place::SegmentMid(3)), None);
        assert_eq!(place_on(&polyline, Place::Corner(3)), None);
        let arc = Curve::Arc {
            centre: [1.0, 1.0, 0.0],
            radius: 2.0,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            sweep: std::f64::consts::PI,
        };
        let near = |a: Option<Point>, b: Point| {
            let a = a.expect("a place");
            assert!(curva_kernel::gap(a, b) < 1e-9, "{a:?} is not {b:?}");
        };
        near(place_on(&arc, Place::Start), [3.0, 1.0, 0.0]);
        near(place_on(&arc, Place::End), [-1.0, 1.0, 0.0]);
        near(place_on(&arc, Place::Mid), [1.0, 3.0, 0.0]);
        near(place_on(&arc, Place::Center), [1.0, 1.0, 0.0]);
        let line = Curve::Line {
            start: [0.0, 0.0, 0.0],
            end: [2.0, 0.0, 0.0],
        };
        assert_eq!(place_on(&line, Place::Center), None);
    }

    #[test]
    fn a_tie_finds_its_place_on_the_object_and_none_once_it_is_gone() {
        let mut doc = Document::default();
        let id = doc.add(Curve::Line {
            start: [0.0, 0.0, 0.0],
            end: [2.0, 0.0, 0.0],
        });
        let tie = Tie {
            object: id,
            part: None,
            place: Place::End,
            at: [2.0, 0.0, 0.0],
        };
        assert_eq!(doc.tie_point(&tie), Some([2.0, 0.0, 0.0]));
        // A single curve has no parts.
        assert_eq!(
            doc.tie_point(&Tie {
                part: Some(0),
                ..tie
            }),
            None
        );
        doc.remove(&[id]);
        assert_eq!(doc.tie_point(&tie), None);
    }

    /// A line from (0, 0) to (100, 0), and a horizontal dimension of it, tied to both its ends
    /// unless `ends` says otherwise.
    fn dimensioned(ends: [bool; 2]) -> (Document, u64, u64) {
        use crate::annotation::{Dimension, DimensionKind};
        let mut doc = Document::default();
        let line = doc.add(Curve::Line {
            start: [0.0, 0.0, 0.0],
            end: [100.0, 0.0, 0.0],
        });
        let dimension = doc.add_annotation(Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [0.0, 0.0, 0.0],
            second: [100.0, 0.0, 0.0],
            line: [50.0, 20.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: doc.current_annotation_style(),
            text: None,
        }));
        let tie = |i: usize, at: Point| {
            ends[i].then_some(Tie {
                object: line,
                part: None,
                place: Place::Corner(i),
                at,
            })
        };
        doc.set_ties(
            dimension,
            vec![tie(0, [0.0, 0.0, 0.0]), tie(1, [100.0, 0.0, 0.0])],
        );
        (doc, line, dimension)
    }

    fn dimension_of(doc: &Document, id: u64) -> crate::annotation::Dimension {
        match &doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
        {
            Shape::Annotation(Annotation::Dimension(d)) => d.clone(),
            _ => panic!("not a dimension"),
        }
    }

    #[test]
    fn a_dimension_moves_whole_with_its_moved_line() {
        let (mut doc, line, dimension) = dimensioned([true, true]);
        doc.translate(&[line], [10.0, 5.0, 0.0]);
        doc.refresh_history();
        let d = dimension_of(&doc, dimension);
        assert_eq!(d.first, [10.0, 5.0, 0.0]);
        assert_eq!(d.second, [110.0, 5.0, 0.0]);
        // Its line moves with it.
        assert_eq!(d.line, [60.0, 25.0, 0.0]);
        assert_eq!(doc.ties_of(dimension).len(), 2);
    }

    #[test]
    fn a_dimension_follows_its_line_stretched_and_scaled() {
        let (mut doc, line, dimension) = dimensioned([true, true]);
        doc.replace(
            line,
            Curve::Line {
                start: [0.0, 0.0, 0.0],
                end: [160.0, 0.0, 0.0],
            },
        );
        doc.refresh_history();
        let d = dimension_of(&doc, dimension);
        assert_eq!((d.first, d.second), ([0.0, 0.0, 0.0], [160.0, 0.0, 0.0]));
        // Only one end moved, so the dimension's line stays.
        assert_eq!(d.line, [50.0, 20.0, 0.0]);
        doc.transform(&[line], &curva_kernel::Similarity::scaling([0.0; 3], 0.5));
        doc.refresh_history();
        assert!((dimension_of(&doc, dimension).value() - 80.0).abs() < 1e-9);
    }

    #[test]
    fn an_untied_point_stays_where_it_was() {
        let (mut doc, line, dimension) = dimensioned([false, true]);
        doc.translate(&[line], [0.0, 10.0, 0.0]);
        doc.refresh_history();
        let d = dimension_of(&doc, dimension);
        assert_eq!(d.first, [0.0, 0.0, 0.0]);
        assert_eq!(d.second, [100.0, 10.0, 0.0]);
    }

    #[test]
    fn a_dimension_moved_with_its_line_stays_tied_and_one_moved_alone_lets_go() {
        let (mut doc, line, dimension) = dimensioned([true, true]);
        doc.translate(&[line, dimension], [0.0, 30.0, 0.0]);
        doc.refresh_history();
        assert_eq!(doc.ties_of(dimension).iter().flatten().count(), 2);
        doc.translate(&[dimension], [0.0, 30.0, 0.0]);
        doc.refresh_history();
        assert!(doc.ties_of(dimension).is_empty());
        // Untied, it no longer follows the line.
        doc.translate(&[line], [5.0, 0.0, 0.0]);
        doc.refresh_history();
        assert_eq!(dimension_of(&doc, dimension).first, [0.0, 60.0, 0.0]);
    }

    #[test]
    fn a_dimension_stays_when_its_line_is_deleted() {
        let (mut doc, line, dimension) = dimensioned([true, true]);
        doc.remove(&[line]);
        doc.refresh_history();
        assert!(doc.ties_of(dimension).is_empty());
        assert_eq!(dimension_of(&doc, dimension).second, [100.0, 0.0, 0.0]);
    }

    #[test]
    fn a_dimension_follows_the_corners_of_a_reshaped_polyline() {
        use crate::annotation::{Dimension, DimensionKind};
        let mut doc = Document::default();
        let polyline = |corner: Point| Curve::Polyline {
            points: vec![[0.0, 0.0, 0.0], corner, [40.0, 30.0, 0.0]],
            closed: false,
        };
        let shape = doc.add(polyline([40.0, 0.0, 0.0]));
        let dimension = doc.add_annotation(Annotation::Dimension(Dimension {
            kind: DimensionKind::Aligned,
            first: [40.0, 0.0, 0.0],
            second: [40.0, 30.0, 0.0],
            line: [50.0, 15.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: doc.current_annotation_style(),
            text: None,
        }));
        let tie = |i: usize, at: Point| {
            Some(Tie {
                object: shape,
                part: None,
                place: Place::Corner(i),
                at,
            })
        };
        doc.set_ties(
            dimension,
            vec![tie(1, [40.0, 0.0, 0.0]), tie(2, [40.0, 30.0, 0.0])],
        );
        // The middle corner dragged down: only the first end of the dimension follows it.
        doc.replace(shape, polyline([40.0, -10.0, 0.0]));
        doc.refresh_history();
        let d = dimension_of(&doc, dimension);
        assert_eq!((d.first, d.second), ([40.0, -10.0, 0.0], [40.0, 30.0, 0.0]));
        assert!((d.value() - 40.0).abs() < 1e-9);
        assert_eq!(doc.ties_of(dimension).iter().flatten().count(), 2);
    }

    #[test]
    fn a_point_tied_to_a_solid_edge_follows_the_solid() {
        let mut doc = Document::default();
        let solid = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [4.0, 3.0, 2.0]).unwrap());
        let shape = doc.state().objects[0].shape.clone();
        let start = place_of(&shape, Some(0), Place::Start, 1000.0).unwrap();
        let end = place_of(&shape, Some(0), Place::End, 1000.0).unwrap();
        let dimension = doc.add_annotation(Annotation::Dimension(crate::annotation::Dimension {
            kind: crate::annotation::DimensionKind::Aligned,
            first: start,
            second: end,
            line: [-1.0, -1.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: doc.current_annotation_style(),
            text: None,
        }));
        let tie = |place, at| Tie {
            object: solid,
            part: Some(0),
            place,
            at,
        };
        doc.set_ties(
            dimension,
            vec![Some(tie(Place::Start, start)), Some(tie(Place::End, end))],
        );
        doc.translate(&[solid], [0.0, 0.0, 7.0]);
        doc.refresh_history();
        let d = dimension_of(&doc, dimension);
        assert!(curva_kernel::gap(d.first, [start[0], start[1], start[2] + 7.0]) < 1e-9);
        assert!(curva_kernel::gap(d.second, [end[0], end[1], end[2] + 7.0]) < 1e-9);
    }

    #[test]
    fn ties_are_saved_and_read_back() {
        let (mut doc, _, dimension) = dimensioned([true, false]);
        let folder = std::env::temp_dir().join(format!("curva-ties-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("ties.curva");
        doc.save(&file).unwrap();
        let back = Document::open(&file).unwrap();
        assert_eq!(back.ties_of(dimension), doc.ties_of(dimension));
        assert!(back.ties_of(dimension)[0].is_some());
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_picked_tie_counts_only_for_the_point_it_came_with() {
        let mut doc = Document::default();
        let tie = Tie {
            object: 1,
            part: None,
            place: Place::End,
            at: [1.0, 2.0, 0.0],
        };
        doc.set_pick_tie(Some(tie));
        assert_eq!(doc.pick_tie_at([1.0, 2.0, 0.0]), Some(tie));
        // A point moved after it snapped, by ortho or a typed distance, is not tied.
        assert_eq!(doc.pick_tie_at([1.0, 3.0, 0.0]), None);
    }

    /// A wall from `a` to `b` in model units, 200 mm thick.
    fn wall_between(doc: &mut Document, a: Point, b: Point) -> u64 {
        let mut wall = OpoObject::new("IfcWall").with_input(PATH, vec![a, b]);
        wall.values.insert(
            "layers".to_owned(),
            serde_json::json!([{ "thickness": 0.2 }]),
        );
        doc.add_opo(wall)
    }

    /// A tie to `place` on `object`, with its point as it is now.
    fn tied(doc: &Document, object: u64, place: Place) -> Tie {
        let at = doc
            .tie_point(&Tie {
                object,
                part: None,
                place,
                at: [0.0; 3],
            })
            .expect("the place is there");
        Tie {
            object,
            part: None,
            place,
            at,
        }
    }

    /// An aligned dimension between two tied points, with both ties kept.
    fn dimension_between(doc: &mut Document, first: Tie, second: Tie) -> u64 {
        use crate::annotation::{Dimension, DimensionKind};
        let p = doc.tie_point(&first).expect("first point");
        let q = doc.tie_point(&second).expect("second point");
        let id = doc.add_annotation(Annotation::Dimension(Dimension {
            kind: DimensionKind::Aligned,
            first: p,
            second: q,
            line: [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0 + 500.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: doc.current_annotation_style(),
            text: None,
        }));
        doc.set_ties(id, vec![Some(first), Some(second)]);
        id
    }

    #[test]
    fn a_wall_face_is_measured_at_its_ends_and_along_it_in_model_units() {
        let mut doc = Document::default();
        let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
        let at = |face: Face, along: Along| {
            doc.tie_point(&Tie {
                object: wall,
                part: None,
                place: Place::WallFace { face, along },
                at: [0.0; 3],
            })
        };
        // A 200 mm wall: its left face is 100 mm to the left of the centre line.
        assert_eq!(at(Face::Left, Along::Start), Some([0.0, 100.0, 0.0]));
        assert_eq!(at(Face::Right, Along::End), Some([5000.0, -100.0, 0.0]));
        assert_eq!(
            at(Face::Centre, Along::Distance(2000.0)),
            Some([2000.0, 0.0, 0.0])
        );
        assert_eq!(
            at(Face::Centre, Along::Distance(9000.0)),
            Some([5000.0, 0.0, 0.0]),
            "kept within the wall"
        );
    }

    #[test]
    fn a_dimension_on_a_wall_follows_it_when_it_moves_and_when_its_end_moves() {
        let mut doc = Document::default();
        let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
        let first = tied(
            &doc,
            wall,
            Place::WallFace {
                face: Face::Left,
                along: Along::Start,
            },
        );
        let second = tied(
            &doc,
            wall,
            Place::WallFace {
                face: Face::Right,
                along: Along::End,
            },
        );
        let dimension = dimension_between(&mut doc, first, second);
        doc.translate(&[wall], [0.0, 300.0, 0.0]);
        doc.refresh_history();
        let moved = dimension_of(&doc, dimension);
        assert_eq!(moved.first, [0.0, 400.0, 0.0]);
        assert_eq!(moved.second, [5000.0, 200.0, 0.0]);
        // The wall's last point moves 1000 further: the dimension's end follows it.
        doc.edit_opo(wall, |o| {
            o.inputs.insert(
                PATH.to_owned(),
                vec![[0.0, 300.0, 0.0], [6000.0, 300.0, 0.0]],
            );
        });
        doc.refresh_history();
        assert_eq!(dimension_of(&doc, dimension).second, [6000.0, 200.0, 0.0]);
    }

    #[test]
    fn a_dimension_on_an_opening_edge_follows_the_opening_when_it_slides() {
        use crate::opo::Host;
        let mut doc = Document::default();
        let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
        let mut door = OpoObject::new("door-single-swing").hosted(Host::new(wall, 2000.0));
        door.values
            .insert("nominal_width".to_owned(), serde_json::json!(1.0));
        let door = doc.add_opo(door);
        let left = tied(&doc, door, Place::OpeningEdge { right: false });
        let right = tied(&doc, door, Place::OpeningEdge { right: true });
        assert_eq!(left.at, [1500.0, 0.0, 0.0]);
        let dimension = dimension_between(&mut doc, left, right);
        // Slide the door 500 mm along the wall.
        doc.edit_opo(door, |o| {
            if let Some(host) = o.host.as_mut() {
                host.distance = 2500.0;
            }
        });
        doc.refresh_history();
        let moved = dimension_of(&doc, dimension);
        assert_eq!(moved.first, [2000.0, 0.0, 0.0]);
        assert_eq!(moved.second, [3000.0, 0.0, 0.0]);
    }

    #[test]
    fn a_dimension_stays_where_it_was_when_its_wall_is_deleted() {
        let mut doc = Document::default();
        let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
        let first = tied(
            &doc,
            wall,
            Place::WallFace {
                face: Face::Left,
                along: Along::Start,
            },
        );
        let second = tied(
            &doc,
            wall,
            Place::WallFace {
                face: Face::Right,
                along: Along::End,
            },
        );
        let dimension = dimension_between(&mut doc, first, second);
        doc.remove(&[wall]);
        doc.refresh_history();
        assert_eq!(dimension_of(&doc, dimension).first, [0.0, 100.0, 0.0]);
        assert!(doc.ties_of(dimension).iter().all(Option::is_none));
    }

    #[test]
    fn a_wall_moved_with_its_dimension_is_one_undo_step() {
        let mut doc = Document::default();
        let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
        let first = tied(
            &doc,
            wall,
            Place::WallFace {
                face: Face::Left,
                along: Along::Start,
            },
        );
        let second = tied(
            &doc,
            wall,
            Place::WallFace {
                face: Face::Right,
                along: Along::End,
            },
        );
        let dimension = dimension_between(&mut doc, first, second);
        let before = doc.state().clone();
        doc.translate(&[wall], [0.0, 300.0, 0.0]);
        doc.refresh_history();
        doc.record_change(before);
        assert_eq!(dimension_of(&doc, dimension).first, [0.0, 400.0, 0.0]);
        assert!(doc.undo());
        assert_eq!(dimension_of(&doc, dimension).first, [0.0, 100.0, 0.0]);
    }

    #[test]
    fn a_dimension_keeps_its_ties_when_its_line_is_dragged_further_out() {
        let mut doc = Document::default();
        let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
        let first = tied(
            &doc,
            wall,
            Place::WallFace {
                face: Face::Left,
                along: Along::Start,
            },
        );
        let second = tied(
            &doc,
            wall,
            Place::WallFace {
                face: Face::Right,
                along: Along::End,
            },
        );
        let dimension = dimension_between(&mut doc, first, second);
        let mut moved = dimension_of(&doc, dimension);
        moved.line[1] += 700.0;
        doc.replace_shape(dimension, Shape::Annotation(Annotation::Dimension(moved)));
        doc.refresh_history();
        assert!(doc.ties_of(dimension).iter().all(Option::is_some));
        assert_eq!(dimension_of(&doc, dimension).line[1], 1200.0);
    }

    /// The edges of a solid, in `Body::edge_curves` order.
    fn edges_of(doc: &Document, solid: u64) -> Vec<Curve> {
        match &doc.state().object(solid).expect("the solid").shape {
            Shape::Body(body) => body.edge_curves().expect("edges"),
            _ => panic!("a solid"),
        }
    }

    /// A prism on the polygon `corners` (in millimetres), 2 m high, in a model whose unit is
    /// `per_mm` of a millimetre's length.
    fn prism(corners: &[[f64; 2]], per_mm: f64) -> curva_kernel::Body {
        let points: Vec<Point> = corners
            .iter()
            .map(|c| [c[0] * per_mm, c[1] * per_mm, 0.0])
            .collect();
        curva_kernel::Body::extruded(
            &[Curve::Polyline {
                points,
                closed: true,
            }],
            [0.0, 0.0, 1.0],
            2000.0 * per_mm,
            true,
        )
        .expect("a prism")
    }

    /// A model in millimetres, or in metres when `per_mm` is 0.001, set before anything is added.
    fn model_for(per_mm: f64) -> Document {
        let mut doc = Document::default();
        if per_mm != 1.0 {
            doc.set_unit(crate::state::Unit::Metres, false);
        }
        doc
    }

    fn a_slab_edge_dragged_takes_its_dimension_along(per_mm: f64) {
        let mut doc = model_for(per_mm);
        let square = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]];
        let solid = doc.add_body(prism(&square, per_mm));
        let edges = edges_of(&doc, solid);
        let start = place_on(&edges[0], Place::Start).expect("a start");
        let end = place_on(&edges[0], Place::End).expect("an end");
        let dimension = dimension_between(
            &mut doc,
            Tie {
                object: solid,
                part: Some(0),
                place: Place::Start,
                at: start,
            },
            Tie {
                object: solid,
                part: Some(0),
                place: Place::End,
                at: end,
            },
        );
        // Drag the corner that edge 0 starts at 500 mm along x: the count stays the same.
        let dragged: Vec<[f64; 2]> = square
            .iter()
            .map(|c| {
                if (c[0] * per_mm - start[0]).abs() < 1e-9
                    && (c[1] * per_mm - start[1]).abs() < 1e-9
                {
                    [c[0] + 500.0, c[1]]
                } else {
                    *c
                }
            })
            .collect();
        doc.replace_shape(solid, Shape::Body(prism(&dragged, per_mm)));
        doc.refresh_history();
        assert_eq!(edges_of(&doc, solid).len(), edges.len());
        let moved = dimension_of(&doc, dimension);
        let shift = 500.0 * per_mm;
        assert!(
            close(moved.first, [start[0] + shift, start[1], start[2]]),
            "the dimension follows its edge's start: {:?}",
            moved.first
        );
    }

    fn a_corner_added_before_a_tied_edge_keeps_the_dimension_on_its_vertex(per_mm: f64) {
        let mut doc = model_for(per_mm);
        let square = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]];
        let solid = doc.add_body(prism(&square, per_mm));
        let edges = edges_of(&doc, solid);
        let start = place_on(&edges[0], Place::Start).expect("a start");
        let end = place_on(&edges[0], Place::End).expect("an end");
        let dimension = dimension_between(
            &mut doc,
            Tie {
                object: solid,
                part: Some(0),
                place: Place::Start,
                at: start,
            },
            Tie {
                object: solid,
                part: Some(0),
                place: Place::End,
                at: end,
            },
        );
        // A corner is added after the first corner: 12 edges become 15, and the tied edges move
        // their index. Both ends stay on their corners.
        let with_corner = [
            [0.0, 0.0],
            [2000.0, -500.0],
            [4000.0, 0.0],
            [4000.0, 3000.0],
            [0.0, 3000.0],
        ];
        doc.replace_shape(solid, Shape::Body(prism(&with_corner, per_mm)));
        doc.refresh_history();
        assert_eq!(edges_of(&doc, solid).len(), 15);
        let moved = dimension_of(&doc, dimension);
        assert!(
            close(moved.first, start),
            "the start stays: {:?}",
            moved.first
        );
        assert!(
            close(moved.second, end),
            "the end stays: {:?}",
            moved.second
        );
    }

    #[test]
    fn a_slab_edge_dragged_takes_its_dimension_along_in_millimetres() {
        a_slab_edge_dragged_takes_its_dimension_along(1.0);
    }

    #[test]
    fn a_slab_edge_dragged_takes_its_dimension_along_in_metres() {
        a_slab_edge_dragged_takes_its_dimension_along(0.001);
    }

    #[test]
    fn a_corner_added_before_a_tied_edge_keeps_the_dimension_on_the_same_corners_in_millimetres() {
        a_corner_added_before_a_tied_edge_keeps_the_dimension_on_its_vertex(1.0);
    }

    #[test]
    fn a_corner_added_before_a_tied_edge_keeps_the_dimension_on_the_same_corners_in_metres() {
        a_corner_added_before_a_tied_edge_keeps_the_dimension_on_its_vertex(0.001);
    }
}
