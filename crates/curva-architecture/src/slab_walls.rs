//! The outline of a slab made from walls: the walls' outer face, joined where they meet, offset to
//! the edge asked for (the outer face, the centre line or the inner face), as the floor areas
//! measure them (`curva_document::floor_area`).

use crate::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::floor_area::Measure;
use curva_document::floor_area::wall_outlines;
use curva_document::follows_walls::{COURTYARDS_KEY, Courtyard, FollowsWalls, outline_again};
use curva_document::opo::PATH;
use curva_document::rooms::{WallLine, level_walls};
use curva_kernel::{Curve, Point};

/// Which face of the walls a slab's outline follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    OuterFace,
    Center,
    Inner,
}

impl Edge {
    /// The floor-area measure this edge is.
    #[must_use]
    pub fn measure(self) -> Measure {
        match self {
            Edge::OuterFace => Measure::Outer,
            Edge::Center => Measure::Centre,
            Edge::Inner => Measure::Inner,
        }
    }
}

/// A wall's thickness in the model's units: the sum of its layers' thicknesses, given in metres.
#[must_use]
pub fn thickness_of(doc: &Document, wall: u64) -> f64 {
    let Some(object) = doc.opo_object(wall) else {
        return 0.0;
    };
    let metres: f64 = object
        .values
        .get("layers")
        .and_then(serde_json::Value::as_array)
        .map(|layers| {
            layers
                .iter()
                .filter_map(|layer| layer.get("thickness").and_then(serde_json::Value::as_f64))
                .sum()
        })
        .unwrap_or(0.0);
    metres * 1000.0 / doc.state().unit.millimetres()
}

/// The key a slab's follow record is kept under in its values, so the file keeps it with them.
pub const FOLLOWS: &str = curva_document::follows_walls::FOLLOWS_KEY;

/// The record a slab keeps, when it follows walls. None for a slab drawn by hand, and for a slab
/// from a file made before the record existed.
#[must_use]
pub fn record_of(values: &serde_json::Map<String, serde_json::Value>) -> Option<FollowsWalls> {
    values
        .get(FOLLOWS)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
}

/// The record as a slab's values keep it.
#[must_use]
pub fn record_value(record: &FollowsWalls) -> serde_json::Value {
    serde_json::to_value(record).unwrap_or(serde_json::Value::Null)
}

/// The courtyards a follower's values keep, under [`COURTYARDS_KEY`]; none when it keeps none.
#[must_use]
pub fn courtyards_of(values: &serde_json::Map<String, serde_json::Value>) -> Vec<Courtyard> {
    values
        .get(COURTYARDS_KEY)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default()
}

/// The courtyards as a follower's values keep them.
#[must_use]
pub fn courtyards_value(courtyards: &[Courtyard]) -> serde_json::Value {
    serde_json::to_value(courtyards).unwrap_or(serde_json::Value::Null)
}

/// The walls round a courtyard point: among `walls`, those whose own outer loop is the smallest loop that holds
/// `point`. The house round a courtyard holds it too, but its loop is larger. Empty when no loop holds the point.
///
/// # Errors
///
/// A message when the walls' outlines do not join into closed loops.
pub fn courtyard_walls(doc: &Document, walls: &[u64], point: Point) -> Result<Vec<u64>, String> {
    use curva_document::follows_walls::{loop_area, loop_holds};
    let (outlines, _, _) = record_outlines(doc, walls)?;
    let millimetres = doc.state().unit.millimetres();
    let outer = FollowsWalls {
        walls: walls.to_vec(),
        measure: Measure::Outer,
        offset: 0.0,
    };
    let mut loops: Vec<(u64, Vec<Point>)> = Vec::new();
    for &id in walls {
        let Some(path) = doc
            .opo_object(id)
            .filter(|o| o.opo_type == WALL_TYPE)
            .and_then(|o| o.inputs.get(PATH))
            .filter(|p| p.len() >= 2)
        else {
            continue;
        };
        let (first, last) = (path[0], path[path.len() - 1]);
        let pick = [(first[0] + last[0]) / 2.0, (first[1] + last[1]) / 2.0, 0.0];
        if let Ok(loop_) = outline_again(&outlines, pick, millimetres, &outer) {
            loops.push((id, loop_));
        }
    }
    let smallest = loops
        .iter()
        .filter(|(_, l)| loop_holds(l, point))
        .map(|(_, l)| l)
        .min_by(|a, b| loop_area(a).total_cmp(&loop_area(b)));
    let Some(smallest) = smallest else {
        return Ok(Vec::new());
    };
    Ok(loops
        .iter()
        .filter(|(_, l)| l == smallest)
        .map(|(id, _)| *id)
        .collect())
}

/// The courtyards the points pick, in order. Each point gives the walls of the smallest loop that holds it
/// (see [`courtyard_walls`]). A point in a courtyard already picked, with the same walls, takes it away again,
/// so a second click in one loop undoes the first.
///
/// # Errors
///
/// A message when the walls do not join into closed loops, or a point is in no loop of the walls.
pub fn courtyards_of_points(
    doc: &Document,
    walls: &[u64],
    points: &[Point],
) -> Result<Vec<curva_document::follows_walls::Courtyard>, String> {
    use curva_document::follows_walls::Courtyard;
    let mut found: Vec<Courtyard> = Vec::new();
    for &at in points {
        let own = courtyard_walls(doc, walls, at)?;
        if own.is_empty() {
            return Err("no walls go round that point".to_owned());
        }
        match found.iter().position(|c| c.walls == own) {
            Some(index) => {
                found.remove(index);
            }
            None => found.push(Courtyard {
                point: at,
                walls: own,
            }),
        }
    }
    Ok(found)
}

/// The picked walls' outlines, the centre of each picked wall (the picks), and the height of their base: the
/// walls the record names, on their level, united only where they are picked.
fn record_outlines(doc: &Document, walls: &[u64]) -> Result<(Vec<Curve>, Vec<Point>, f64), String> {
    let millimetres = doc.state().unit.millimetres();
    let reach = curva_document::follows_walls::reach_for(millimetres);
    let level = walls
        .iter()
        .find_map(|&id| doc.opo_object(id).and_then(|o| o.level))
        .map(|level| level.id);
    // The picked walls' path segments, by their end points: only their footprints are united.
    let mut segments: Vec<(Point, Point)> = Vec::new();
    let mut picks = Vec::new();
    let mut base: f64 = 0.0;
    for &id in walls {
        let Some(object) = doc.opo_object(id).filter(|o| o.opo_type == WALL_TYPE) else {
            continue;
        };
        let Some(path) = object.inputs.get(PATH).filter(|p| p.len() >= 2) else {
            continue;
        };
        for pair in path.windows(2) {
            segments.push((pair[0], pair[1]));
        }
        let first = path[0];
        let last = path[path.len() - 1];
        picks.push([(first[0] + last[0]) / 2.0, (first[1] + last[1]) / 2.0, 0.0]);
        base = first[2];
    }
    let lines: Vec<WallLine> = level_walls(doc, level)
        .into_iter()
        .filter(|line| on_a_segment(line.start, line.end, &segments, reach))
        .collect();
    Ok((wall_outlines(&lines)?, picks, base))
}

/// The outer loops the walls of a record make, at the height of their base, in the model's units.
///
/// # Errors
///
/// A message when the walls' outlines do not join into a closed loop.
pub fn outline_for_record(
    doc: &Document,
    record: &FollowsWalls,
) -> Result<Vec<Vec<Point>>, String> {
    let (outlines, picks, base) = record_outlines(doc, &record.walls)?;
    let millimetres = doc.state().unit.millimetres();
    let mut loops: Vec<Vec<Point>> = Vec::new();
    for pick in &picks {
        let mut loop_ = outline_again(&outlines, *pick, millimetres, record)?;
        for point in &mut loop_ {
            point[2] = base;
        }
        if !loops.contains(&loop_) {
            loops.push(loop_);
        }
    }
    Ok(loops)
}

/// The courtyards a record leaves open, as the loops the holes of their walls make, at the height of their base.
/// A courtyard whose walls are gone gives no hole.
///
/// # Errors
///
/// A message when the walls' outlines do not join into closed loops.
pub fn holes_for_record(
    doc: &Document,
    courtyards: &[curva_document::follows_walls::Courtyard],
) -> Result<Vec<Vec<Point>>, String> {
    let mut holes = Vec::new();
    for courtyard in courtyards {
        let (outlines, picks, base) = record_outlines(doc, &courtyard.walls)?;
        if picks.is_empty() {
            continue;
        }
        let mut hole =
            curva_document::follows_walls::courtyard_hole(&outlines, &picks, courtyard.point)?;
        for point in &mut hole {
            point[2] = base;
        }
        holes.push(hole);
    }
    Ok(holes)
}

/// The outline the walls make at `edge`, as the command first draws it: the walls as a record with
/// no offset.
///
/// # Errors
///
/// As [`outline_for_record`].
pub fn walls_outline(doc: &Document, walls: &[u64], edge: Edge) -> Result<Vec<Vec<Point>>, String> {
    let record = FollowsWalls {
        walls: walls.to_vec(),
        measure: edge.measure(),
        offset: 0.0,
    };
    outline_for_record(doc, &record)
}

/// Sets a slab's outline from the walls its record names. It is called by the change that moved or
/// re-thicknessed those walls, so the new outline is one undo step with that change. A slab with no
/// record is left alone. When the walls no longer close, the slab keeps its last outline and the
/// command bar says so.
///
/// # Errors
///
/// The gap's message, when the walls do not close.
pub fn set_outline_from_record(doc: &mut Document, slab: u64) -> Result<(), String> {
    let Some(record) = doc.opo_object(slab).and_then(|o| record_of(&o.values)) else {
        return Ok(());
    };
    let loops = match outline_for_record(doc, &record) {
        Ok(loops) => loops,
        Err(gap) => {
            curva_document::log_file::say("ui.slab_walls_gap", Vec::new(), &gap);
            return Err(gap);
        }
    };
    // No wall of the record is left to draw from: the slab keeps its outline, and says so.
    let Some(outline) = loops.into_iter().next() else {
        let gone = "The walls this slab follows are gone, so it keeps its outline.".to_owned();
        curva_document::log_file::say("ui.slab_walls_gap", Vec::new(), &gone);
        return Err(gone);
    };
    doc.edit_opo(slab, |object| {
        object
            .inputs
            .insert(crate::slabs::BOUNDARY.to_owned(), outline);
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::floor_area::{measured_outline, offset_loop, square_metres};

    #[test]
    fn a_slab_from_before_the_record_has_none_and_a_record_round_trips_through_the_values() {
        let mut values = serde_json::Map::new();
        assert_eq!(record_of(&values), None, "an old slab follows no walls");
        let record = FollowsWalls {
            walls: vec![3, 4, 5],
            measure: Measure::Inner,
            offset: 0.25,
        };
        values.insert(FOLLOWS.to_owned(), record_value(&record));
        assert_eq!(record_of(&values), Some(record));
    }

    /// A square 8000 by 6000 with its corners at the origin, counter-clockwise.
    fn rectangle() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [8000.0, 0.0, 0.0],
            [8000.0, 6000.0, 0.0],
            [0.0, 6000.0, 0.0],
        ]
    }

    fn span(loop_: &[Point]) -> ([f64; 2], [f64; 2]) {
        let xs = loop_.iter().map(|p| p[0]);
        let ys = loop_.iter().map(|p| p[1]);
        (
            [
                xs.clone().fold(f64::MAX, f64::min),
                ys.clone().fold(f64::MAX, f64::min),
            ],
            [xs.fold(f64::MIN, f64::max), ys.fold(f64::MIN, f64::max)],
        )
    }

    #[test]
    fn the_outer_face_keeps_the_outer_loop_and_the_others_move_half_and_all_a_thickness_in() {
        let outer = rectangle();
        let t = 300.0;
        let outer_face = measured_outline(&offset_loop(&outer, t / 2.0), t, Measure::Outer);
        assert_eq!(span(&outer_face), ([0.0, 0.0], [8000.0, 6000.0]));
        let centre = measured_outline(&offset_loop(&outer, t / 2.0), t, Measure::Centre);
        assert_eq!(span(&centre), ([150.0, 150.0], [7850.0, 5850.0]));
        let inner = measured_outline(&offset_loop(&outer, t / 2.0), t, Measure::Inner);
        assert_eq!(span(&inner), ([300.0, 300.0], [7700.0, 5700.0]));
    }

    #[test]
    fn the_outer_face_of_an_8000_by_6000_box_is_48_square_metres() {
        // In millimetres, one unit to the millimetre: 8 m by 6 m.
        let area = square_metres(&rectangle(), 1.0);
        assert!((area - 48.0 * 1e6 / 1e6).abs() < 1e-9, "area {area}");
    }
}
/// Whether the segment from `a` to `b` is one of `segments`, in either direction, each end within `reach` of the
/// segment's own end (the file's reach, a millimetre, converted to the model's units once by the caller). So an
/// end on any rounding edge matches its own wall.
#[must_use]
pub fn on_a_segment(a: Point, b: Point, segments: &[(Point, Point)], reach: f64) -> bool {
    let same = |p: Point, q: Point| (p[0] - q[0]).hypot(p[1] - q[1]) <= reach;
    segments
        .iter()
        .any(|&(p, q)| (same(p, a) && same(q, b)) || (same(p, b) && same(q, a)))
}

#[cfg(test)]
mod match_tests {
    use super::*;

    #[test]
    fn an_end_on_a_rounding_edge_still_matches_its_wall_and_a_wall_1_mm_off_does_not() {
        // A millimetre model: the file's reach is 1 mm, so ends a fraction of a nanometre apart across the old rounding edge (0.0005
        // mm) match, and an end 2 mm away does not. In a metre model the same reach is 0.001 m.
        let reach = curva_document::follows_walls::reach_for(1.0);
        let segments = [([0.0004999999, 0.0, 0.0], [4000.0, 0.0, 0.0])];
        let line = ([0.0005000001, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        assert!(on_a_segment(line.0, line.1, &segments, reach));
        assert!(on_a_segment(line.1, line.0, &segments, reach));
        assert!(!on_a_segment([2.0, 0.0, 0.0], line.1, &segments, reach));
        let metres = [([0.0, 0.0, 0.0], [4.0, 0.0, 0.0])];
        let metre_reach = 1.0 / 1000.0;
        assert!(on_a_segment(
            [0.0004, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            &metres,
            metre_reach
        ));
        assert!(!on_a_segment(
            [0.002, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            &metres,
            metre_reach
        ));
    }
}
