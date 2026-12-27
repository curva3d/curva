//! The named points and lines of architecture objects that snapping offers, in model coordinates:
//! a wall's ends, middles and location line, an opening's jambs, centre and sill, a beam's ends
//! and middle, and a slab's corners, edge middles and holes. Read from the objects' own inputs and
//! host, so the snap search needs no built copy to find them.

use crate::opo::{BOUNDARY, Host, OpoObject, PATH};
use crate::{Shape, State};
use curva_kernel::Point;

/// Where a named point sits, as the snap names it: an end, a middle or a centre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceKind {
    /// An end, a corner, a jamb or a sill.
    End,
    /// The middle of a segment or an edge.
    Mid,
    /// The centre of an opening.
    Centre,
}

/// What one architecture object offers to snap to besides its solids' own edges.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnapPlaces {
    /// The named points.
    pub points: Vec<(PlaceKind, Point)>,
    /// The straight lines that Near, Perpendicular and Intersection can use: a wall's location
    /// line, a slab's edges.
    pub lines: Vec<[Point; 2]>,
}

/// The default width of a door or window in millimetres, when it has no nominal width of its own.
const DEFAULT_WIDTH_MM: f64 = 900.0;

/// The length of a path's segments, in model units, and the point at `distance` along it.
fn point_along(path: &[Point], distance: f64) -> Option<Point> {
    let mut left = distance;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let step = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if step > 0.0 && left <= step {
            let t = left / step;
            return Some([
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]);
        }
        left -= step;
    }
    None
}

/// A path's ends and the middle of each segment, with its segments as lines.
fn along_path(path: &[Point], places: &mut SnapPlaces) {
    for point in [path[0], path[path.len() - 1]] {
        places.points.push((PlaceKind::End, point));
    }
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        places.points.push((
            PlaceKind::Mid,
            [
                (a[0] + b[0]) / 2.0,
                (a[1] + b[1]) / 2.0,
                (a[2] + b[2]) / 2.0,
            ],
        ));
        places.lines.push([a, b]);
    }
}

/// An opening in its wall: jambs at each side, the centre, and the sill under the centre. Its
/// stored sizes are in metres, as the openings keep them; they are converted to model units by
/// `unit`, millimetres per model unit.
fn opening(object: &OpoObject, host: Host, wall: &OpoObject, unit: f64, places: &mut SnapPlaces) {
    let Some(path) = wall.inputs.get(PATH).filter(|p| p.len() >= 2) else {
        return;
    };
    let width_mm = object
        .values
        .get("nominal_width")
        .and_then(|v| v.as_f64())
        .map_or(DEFAULT_WIDTH_MM, |metres| metres * 1000.0);
    let half = width_mm / unit / 2.0;
    for distance in [host.distance - half, host.distance + half] {
        if let Some(at) = point_along(path, distance) {
            places.points.push((PlaceKind::End, at));
        }
    }
    if let Some(centre) = point_along(path, host.distance) {
        places.points.push((PlaceKind::Centre, centre));
        let sill_mm = object
            .values
            .get("sill_height")
            .and_then(|v| v.as_f64())
            .map_or(0.0, |metres| metres * 1000.0);
        let sill = [centre[0], centre[1], centre[2] + sill_mm / unit];
        places.points.push((PlaceKind::End, sill));
    }
}

/// The architecture object with `id`, if it is one.
fn opo_of(state: &State, id: u64) -> Option<&OpoObject> {
    state
        .objects
        .iter()
        .find(|o| o.id == id)
        .and_then(|o| match &o.shape {
            Shape::Opo(object) => Some(object),
            _ => None,
        })
}

/// The places of the object `id`, in model coordinates, for the snap search. An object that is not
/// an architecture object, or has nothing to offer, gives none.
#[must_use]
pub fn snap_places(state: &State, id: u64, unit: f64) -> SnapPlaces {
    let mut places = SnapPlaces::default();
    let Some(object) = opo_of(state, id) else {
        return places;
    };
    let kind = object.opo_type.as_str();
    if kind.starts_with("IfcWall") || kind.starts_with("IfcBeam") {
        if let Some(path) = object.inputs.get(PATH).filter(|p| p.len() >= 2) {
            along_path(path, &mut places);
        }
    } else if kind.starts_with("IfcSlab") {
        if let Some(outline) = object.inputs.get(BOUNDARY).filter(|o| o.len() >= 3) {
            let mut closed = outline.clone();
            closed.push(outline[0]);
            along_path(&closed, &mut places);
            for corner in outline {
                places.points.push((PlaceKind::End, *corner));
            }
            // A slab's holes, numbered from 0 as the slab keeps them.
            for n in 0.. {
                let Some(hole) = object
                    .inputs
                    .get(&format!("hole {n}"))
                    .filter(|h| h.len() >= 3)
                else {
                    break;
                };
                let mut closed = hole.clone();
                closed.push(hole[0]);
                along_path(&closed, &mut places);
                for corner in hole {
                    places.points.push((PlaceKind::End, *corner));
                }
            }
        }
    } else if kind.starts_with("door-") || kind.starts_with("window-") {
        if let Some(host) = object.host
            && let Some(wall) = opo_of(state, host.wall)
        {
            opening(object, host, wall, unit, &mut places);
        }
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;
    use crate::opo::OpoObject;

    fn wall_doc(path: Vec<Point>) -> (Document, u64) {
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new("IfcWall").with_input(PATH, path));
        (doc, id)
    }

    /// A wall from 0,0 to 5000,0: ends at 0 and 5000, middle at 2500, and its line.
    #[test]
    fn a_wall_gives_its_ends_and_middle() {
        let (doc, id) = wall_doc(vec![[0.0; 3], [5000.0, 0.0, 0.0]]);
        let places = snap_places(doc.state(), id, 1.0);
        assert!(places.points.contains(&(PlaceKind::End, [0.0; 3])));
        assert!(
            places
                .points
                .contains(&(PlaceKind::End, [5000.0, 0.0, 0.0]))
        );
        assert!(
            places
                .points
                .contains(&(PlaceKind::Mid, [2500.0, 0.0, 0.0]))
        );
        assert_eq!(places.lines, vec![[[0.0; 3], [5000.0, 0.0, 0.0]]]);
    }

    /// A 900 door centred at 2000 along that wall: jambs at 1550 and 2450, its centre at 2000.
    #[test]
    fn a_door_gives_its_jambs_and_centre() {
        let (mut doc, wall) = wall_doc(vec![[0.0; 3], [5000.0, 0.0, 0.0]]);
        let door = doc.add_opo(OpoObject {
            host: Some(Host::new(wall, 2000.0)),
            ..OpoObject::new("door-single-swing")
        });
        let places = snap_places(doc.state(), door, 1.0);
        assert!(
            places
                .points
                .contains(&(PlaceKind::End, [1550.0, 0.0, 0.0]))
        );
        assert!(
            places
                .points
                .contains(&(PlaceKind::End, [2450.0, 0.0, 0.0]))
        );
        assert!(
            places
                .points
                .contains(&(PlaceKind::Centre, [2000.0, 0.0, 0.0]))
        );
    }

    /// Sizes are stored in metres: a 0.8 m door with a 1.1 m sill, centred at 2000, has its jambs
    /// at 1600 and 2400 and its sill 1100 above the centre.
    #[test]
    fn an_opening_reads_its_sizes_in_metres() {
        let (mut doc, wall) = wall_doc(vec![[0.0; 3], [5000.0, 0.0, 0.0]]);
        let door = doc.add_opo(
            OpoObject {
                host: Some(Host::new(wall, 2000.0)),
                ..OpoObject::new("door-single-swing")
            }
            .with_value("nominal_width", serde_json::json!(0.8))
            .with_value("sill_height", serde_json::json!(1.1)),
        );
        let places = snap_places(doc.state(), door, 1.0);
        assert!(
            places
                .points
                .contains(&(PlaceKind::End, [1600.0, 0.0, 0.0]))
        );
        assert!(
            places
                .points
                .contains(&(PlaceKind::End, [2400.0, 0.0, 0.0]))
        );
        assert!(
            places
                .points
                .contains(&(PlaceKind::End, [2000.0, 0.0, 1100.0]))
        );
    }

    /// A slab's corners are ends, and each edge has its middle, the closing edge too.
    #[test]
    fn a_slab_gives_corners_and_edge_middles() {
        let mut doc = Document::default();
        let outline = vec![
            [0.0; 3],
            [4000.0, 0.0, 0.0],
            [4000.0, 3000.0, 0.0],
            [0.0, 3000.0, 0.0],
        ];
        let slab = doc.add_opo(OpoObject::new("IfcSlab").with_input(BOUNDARY, outline));
        let places = snap_places(doc.state(), slab, 1.0);
        assert!(
            places
                .points
                .contains(&(PlaceKind::End, [4000.0, 3000.0, 0.0]))
        );
        assert!(
            places
                .points
                .contains(&(PlaceKind::Mid, [0.0, 1500.0, 0.0]))
        );
        assert_eq!(places.lines.len(), 4);
    }

    /// An object that is not architecture gives nothing.
    #[test]
    fn a_plain_curve_gives_no_places() {
        let mut doc = Document::default();
        let id = doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        assert_eq!(snap_places(doc.state(), id, 1.0), SnapPlaces::default());
    }

    /// A slab's hole, a 1000 square in a 4000 by 3000 slab: its corners and edge middles too.
    #[test]
    fn a_slab_hole_gives_its_corners_and_edge_middles() {
        let mut doc = Document::default();
        let outline = vec![
            [0.0; 3],
            [4000.0, 0.0, 0.0],
            [4000.0, 3000.0, 0.0],
            [0.0, 3000.0, 0.0],
        ];
        let hole = vec![
            [1000.0, 1000.0, 0.0],
            [2000.0, 1000.0, 0.0],
            [2000.0, 2000.0, 0.0],
            [1000.0, 2000.0, 0.0],
        ];
        let slab = doc.add_opo(
            OpoObject::new("IfcSlab")
                .with_input(BOUNDARY, outline)
                .with_input("hole 0", hole),
        );
        let places = snap_places(doc.state(), slab, 1.0);
        assert!(
            places
                .points
                .contains(&(PlaceKind::End, [2000.0, 2000.0, 0.0]))
        );
        assert!(
            places
                .points
                .contains(&(PlaceKind::Mid, [1500.0, 1000.0, 0.0]))
        );
        assert_eq!(places.lines.len(), 8);
    }
}
