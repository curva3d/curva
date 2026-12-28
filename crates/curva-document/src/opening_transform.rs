//! Doors and windows after a transform (spec: a transformed opening stays in its wall). Move,
//! Copy, Mirror, Rotate, Array, paste and the gumball all come through here. An opening takes
//! the wall it now stands in: its own, or another one whose thickness it sits within. Along that
//! wall it takes the distance its new centre gives, and the side the transform gives it: a door
//! mirrored with its wall keeps the swing side of the room it had. An opening its new place does
//! not put in any wall stays as it was, and the command line says how many did.

use crate::opo::{Host, host_frame};
use crate::{Document, Shape};
use curva_kernel::Point;

/// The type of a wall object, as the architecture crate names it.
const WALL: &str = "IfcWall";

/// The thickness a wall without layers is taken to have, in millimetres: a door dragged a little
/// off a wall's centre line still finds that wall.
const DEFAULT_THICKNESS_MM: f64 = 300.0;

/// How far past a wall's face, in millimetres, an opening may sit and still be in that wall.
const SLOP_MM: f64 = 1.0;

/// An opening's place in plan before a transform: its origin and its two plan axes, as the host
/// placed them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    origin: Point,
    x: [f64; 2],
    y: [f64; 2],
}

/// Where a point sits along a wall: the distance along it, the wall's unit direction there, and
/// how far the point is from the wall's centre line.
#[derive(Clone, Copy, Debug)]
struct Along {
    distance: f64,
    direction: [f64; 2],
    off: f64,
}

impl Document {
    /// Each of `ids` that is a door or window in a wall, with its place before a transform.
    pub(crate) fn places_of(&self, ids: &[u64]) -> Vec<(u64, Place)> {
        ids.iter()
            .filter_map(|&id| {
                let object = self.state.object(id)?;
                let Shape::Opo(opo) = &object.shape else {
                    return None;
                };
                let host = opo.host?;
                let frame = host_frame(&self.wall_path(host.wall)?, &host)?;
                Some((
                    id,
                    Place {
                        origin: [frame[3][0], frame[3][1], frame[3][2]],
                        x: [frame[0][0], frame[0][1]],
                        y: [frame[1][0], frame[1][1]],
                    },
                ))
            })
            .collect()
    }

    /// The walls of the document, by id.
    fn walls(&self) -> Vec<u64> {
        self.state
            .objects
            .iter()
            .filter_map(|object| match &object.shape {
                Shape::Opo(opo) if opo.opo_type == WALL && opo.host.is_none() => Some(object.id),
                _ => None,
            })
            .collect()
    }

    /// Half the thickness of wall `wall` in model units: its layers' sum, or a default for a wall
    /// without layers.
    fn half_thickness(&self, wall: u64) -> f64 {
        let layers = self
            .state
            .object(wall)
            .and_then(|object| match &object.shape {
                Shape::Opo(opo) => opo.values.get("layers").and_then(|v| v.as_array()).cloned(),
                _ => None,
            });
        let thickness_mm = match layers {
            Some(layers) if !layers.is_empty() => {
                layers
                    .iter()
                    .filter_map(|l| l["thickness"].as_f64())
                    .sum::<f64>()
                    * 1000.0
            }
            _ => DEFAULT_THICKNESS_MM,
        };
        thickness_mm / 2.0 / self.state.unit.millimetres()
    }

    /// The wall an opening at `origin` is in: its own wall when it is within that wall's thickness,
    /// otherwise the nearest other wall it is within. `None` when no wall has it.
    fn wall_for(&self, own: u64, origin: Point) -> Option<u64> {
        let slop = SLOP_MM / self.state.unit.millimetres();
        let within = |wall: u64| -> Option<Along> {
            let along = along(&self.wall_path(wall)?, origin)?;
            (along.off <= self.half_thickness(wall) + slop).then_some(along)
        };
        if within(own).is_some() {
            return Some(own);
        }
        let mut best: Option<(f64, u64)> = None;
        for wall in self.walls() {
            if wall == own {
                continue;
            }
            if let Some(along) = within(wall)
                && best.is_none_or(|(off, _)| along.off < off)
            {
                best = Some((along.off, wall));
            }
        }
        best.map(|(_, wall)| wall)
    }

    /// Hosts each opening in `places` again, after the transform `map` gives: on the wall it is
    /// within (see [`Document::wall_for`]), at the distance along it of its new origin, with the
    /// flips that keep its plan axes. Returns how many were left where they were, because no wall
    /// has their new place.
    pub(crate) fn rehost_places(
        &mut self,
        places: &[(u64, Place)],
        map: impl Fn(Point) -> Point,
    ) -> usize {
        let mut stayed = 0;
        for &(id, place) in places {
            let Some(host) = self
                .state
                .object(id)
                .and_then(|object| match &object.shape {
                    Shape::Opo(opo) => opo.host,
                    _ => None,
                })
            else {
                continue;
            };
            let origin = map(place.origin);
            let axis = |v: [f64; 2]| {
                let p = map([
                    place.origin[0] + v[0],
                    place.origin[1] + v[1],
                    place.origin[2],
                ]);
                unit([p[0] - origin[0], p[1] - origin[1]])
            };
            let (Some(x), Some(y)) = (axis(place.x), axis(place.y)) else {
                stayed += 1;
                continue;
            };
            let Some(wall) = self.wall_for(host.wall, origin) else {
                stayed += 1;
                continue;
            };
            let Some(along) = self.wall_path(wall).and_then(|path| along(&path, origin)) else {
                stayed += 1;
                continue;
            };
            let across = [-along.direction[1], along.direction[0]];
            let flipped = |axis: [f64; 2], wall_axis: [f64; 2]| {
                axis[0] * wall_axis[0] + axis[1] * wall_axis[1] < 0.0
            };
            let moved = Host {
                wall,
                distance: along.distance,
                hinge_flipped: flipped(x, along.direction),
                swing_flipped: flipped(y, across),
                at: host.at,
            };
            // A window's sill moves with it, and stays in its wall (spec `object-memory.md` §6, §7).
            let Some(new_sill) = self.sill_after_move(id, wall, origin[2] - place.origin[2]) else {
                stayed += 1;
                continue;
            };
            if let Some(object) = self.state.object_mut(id) {
                let object = std::sync::Arc::make_mut(object);
                if let Shape::Opo(opo) = &mut object.shape {
                    opo.host = Some(moved);
                    if let Some(s) = new_sill {
                        opo.values
                            .insert("sill_height".to_owned(), serde_json::json!(s));
                    }
                }
                object.recipe = None;
            }
        }
        stayed
    }

    /// The sill height an opening keeps when its wall moves it by `rise` (in model units): its
    /// height above the wall base follows the new z, in metres as the window keeps it. None when
    /// the sill would go below the wall base or past the top of `wall`, so the opening stays put.
    fn sill_after_move(&self, id: u64, wall: u64, rise: f64) -> Option<Option<f64>> {
        let unit_mm = self.state.unit.millimetres();
        let sill = self
            .state
            .object(id)
            .and_then(|object| match &object.shape {
                Shape::Opo(opo) => opo.values.get("sill_height").and_then(|v| v.as_f64()),
                _ => None,
            });
        let new_sill = sill.map(|s| s + rise * unit_mm / 1000.0);
        // The sill must also stay below the top of the wall it now sits on, whose height is
        // kept in millimetres (spec `object-memory.md` §6).
        let wall_top = self
            .state
            .object(wall)
            .and_then(|object| match &object.shape {
                Shape::Opo(opo) => opo.values.get("height").and_then(|v| v.as_f64()),
                _ => None,
            })
            .map(|height| height / 1000.0);
        if new_sill.is_some_and(|s| s < 0.0 || wall_top.is_some_and(|top| s >= top)) {
            return None;
        }
        Some(new_sill)
    }

    /// Changes `ids` with `change`, and places the doors and windows in the walls among them again
    /// after the change, as `map` moves their walls: a door keeps its place along a wall that was
    /// stretched, and does not stay at its old distance past the new end. The openings are read
    /// before the change, so `change` may replace the walls' shapes. Returns how many were left
    /// where they were.
    pub fn change_with_openings(
        &mut self,
        ids: &[u64],
        map: impl Fn(Point) -> Point,
        change: impl FnOnce(&mut Document),
    ) -> usize {
        let mut all: Vec<u64> = ids.to_vec();
        for &id in ids {
            all.extend(self.hosted_by(id));
        }
        let places = self.places_of(&all);
        change(self);
        self.rehost_places(&places, map)
    }
}

/// `v` as a unit vector in plan; `None` for no length.
fn unit(v: [f64; 2]) -> Option<[f64; 2]> {
    let n = v[0].hypot(v[1]);
    (n > f64::EPSILON).then(|| [v[0] / n, v[1] / n])
}

/// Where `at` sits along `path` in plan: the nearest point of the path, its distance along the path,
/// the unit direction of the piece there, and how far `at` is from that point. `None` when the
/// nearest point is past either end of the path.
fn along(path: &[Point], at: Point) -> Option<Along> {
    let mut walked = 0.0;
    // (squared distance to the path, distance along it, raw fraction along its piece, direction)
    let mut best: Option<(f64, f64, f64, [f64; 2])> = None;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let len2 = d[0] * d[0] + d[1] * d[1];
        if len2 <= f64::EPSILON {
            continue;
        }
        let len = len2.sqrt();
        let raw = ((at[0] - a[0]) * d[0] + (at[1] - a[1]) * d[1]) / len2;
        let t = raw.clamp(0.0, 1.0);
        let q = [a[0] + t * d[0], a[1] + t * d[1]];
        let dist2 = (at[0] - q[0]).powi(2) + (at[1] - q[1]).powi(2);
        if best.is_none_or(|(b2, ..)| dist2 < b2) {
            best = Some((dist2, walked + t * len, raw, [d[0] / len, d[1] / len]));
        }
        walked += len;
    }
    let (dist2, distance, raw, direction) = best?;
    (0.0..=1.0).contains(&raw).then_some(Along {
        distance,
        direction,
        off: dist2.sqrt(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opo::{OpoObject, PATH};
    use curva_kernel::Similarity;

    /// A wall from (0,0) to (5000,0), and a door in it 2000 along.
    fn wall_and_door() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let door = doc.add_opo(OpoObject::new("test-opening").hosted(Host::new(wall, 2000.0)));
        (doc, wall, door)
    }

    fn host_of(doc: &Document, id: u64) -> Host {
        doc.opo_object(id).and_then(|o| o.host).expect("a host")
    }

    #[test]
    fn moved_along_its_wall_the_door_takes_the_new_distance() {
        let (mut doc, _, door) = wall_and_door();
        doc.translate(&[door], [1000.0, 0.0, 0.0]);
        assert_eq!(host_of(&doc, door).distance, 3000.0);
        let host = host_of(&doc, door);
        assert!(!host.hinge_flipped && !host.swing_flipped);
    }

    #[test]
    fn mirrored_across_its_wall_the_door_swings_the_other_way() {
        let (mut doc, _, door) = wall_and_door();
        let mirror = Similarity::mirror([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        doc.transform(&[door], &mirror);
        let host = host_of(&doc, door);
        assert_eq!(host.distance, 2000.0);
        assert!(!host.hinge_flipped && host.swing_flipped, "{host:?}");
    }

    #[test]
    fn mirrored_across_the_wall_line_the_door_hinges_the_other_way() {
        let (mut doc, _, door) = wall_and_door();
        let mirror = Similarity::mirror([2000.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        doc.transform(&[door], &mirror);
        let host = host_of(&doc, door);
        assert!(host.hinge_flipped && !host.swing_flipped, "{host:?}");
    }

    #[test]
    fn a_wall_mirrored_along_its_path_with_its_door_keeps_the_door_on_the_same_side() {
        let (mut doc, wall, door) = wall_and_door();
        let mirror = Similarity::mirror([2500.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        doc.transform(&[wall, door], &mirror);
        let host = host_of(&doc, door);
        assert_eq!(
            host.distance, 2000.0,
            "the door is 2000 from the wall's new start"
        );
        // The leaf still swings to the same side of the room; the reversed wall counts that side as
        // the other one, so the swing flag is set.
        assert!(!host.hinge_flipped && host.swing_flipped, "{host:?}");
    }

    #[test]
    fn an_opening_moved_past_the_end_of_its_wall_stays_as_it_was() {
        let (mut doc, _, door) = wall_and_door();
        doc.translate(&[door], [9000.0, 0.0, 0.0]);
        assert_eq!(host_of(&doc, door).distance, 2000.0);
        assert_eq!(doc.openings_stayed(), 1, "the command line says it stayed");
    }

    #[test]
    fn a_window_moved_up_keeps_its_height_on_its_wall_with_the_sill_raised() {
        let (mut doc, _, door) = wall_and_door();
        let id = doc.state().objects.last().expect("the opening").id;
        let _ = door;
        let mut opening = doc.opo_object(id).cloned().expect("the opening");
        opening
            .values
            .insert("sill_height".to_owned(), serde_json::json!(0.9));
        doc.edit_opo(id, |o| *o = opening.clone());
        doc.translate(&[id], [0.0, 0.0, 500.0]);
        let sill = doc
            .opo_object(id)
            .and_then(|o| o.values.get("sill_height"))
            .and_then(|v| v.as_f64());
        assert!((sill.expect("a sill") - 1.4).abs() < 1e-9, "{sill:?}");
    }

    #[test]
    fn a_sill_that_would_pass_the_top_of_its_wall_is_not_moved_in_a_millimetre_model() {
        let (mut doc, wall, _) = wall_and_door();
        doc.edit_opo(wall, |o| {
            o.values
                .insert("height".to_owned(), serde_json::json!(3000.0));
        });
        let id = doc.state().objects.last().expect("the opening").id;
        let mut opening = doc.opo_object(id).cloned().expect("the opening");
        opening
            .values
            .insert("sill_height".to_owned(), serde_json::json!(0.9));
        doc.edit_opo(id, |o| *o = opening.clone());
        // A sill of 0.9 m raised by 2.5 m would stand at 3.4 m, above the 3 m wall.
        doc.translate(&[id], [0.0, 0.0, 2500.0]);
        let sill = doc
            .opo_object(id)
            .and_then(|o| o.values.get("sill_height"))
            .and_then(|v| v.as_f64());
        assert!((sill.expect("a sill") - 0.9).abs() < 1e-9, "{sill:?}");
    }

    #[test]
    fn a_sill_that_would_pass_the_top_of_its_wall_is_not_moved_in_a_metre_model() {
        let (mut doc, wall, _) = wall_and_door();
        doc.set_unit(crate::state::Unit::Metres, false);
        doc.edit_opo(wall, |o| {
            o.values
                .insert("height".to_owned(), serde_json::json!(3000.0));
        });
        let id = doc.state().objects.last().expect("the opening").id;
        let mut opening = doc.opo_object(id).cloned().expect("the opening");
        opening
            .values
            .insert("sill_height".to_owned(), serde_json::json!(0.9));
        doc.edit_opo(id, |o| *o = opening.clone());
        doc.translate(&[id], [0.0, 0.0, 2.5]);
        let sill = doc
            .opo_object(id)
            .and_then(|o| o.values.get("sill_height"))
            .and_then(|v| v.as_f64());
        assert!((sill.expect("a sill") - 0.9).abs() < 1e-9, "{sill:?}");
    }

    #[test]
    fn an_opening_moved_into_another_wall_within_its_thickness_is_hosted_by_it() {
        let (mut doc, wall, door) = wall_and_door();
        let other = doc.add_opo(
            OpoObject::new(WALL).with_input(PATH, vec![[0.0, 1000.0, 0.0], [5000.0, 1000.0, 0.0]]),
        );
        doc.translate(&[door], [0.0, 1000.0, 0.0]);
        let host = host_of(&doc, door);
        assert_eq!(host.wall, other, "it moved onto the other wall");
        assert_eq!(host.distance, 2000.0);
        assert_eq!(doc.openings_stayed(), 0);
        assert_ne!(host.wall, wall);
    }

    /// A wall stretched twice along x with its door changes the door's place with it: the door, 2000
    /// along a 5000 wall, is 4000 along the 10000 wall, and it is still in that wall.
    #[test]
    fn a_door_follows_its_wall_when_the_wall_is_stretched() {
        let (mut doc, wall, door) = wall_and_door();
        let left = doc.change_with_openings(
            &[wall],
            |p| [p[0] * 2.0, p[1], p[2]],
            |doc| {
                doc.edit_opo(wall, |o| {
                    o.inputs
                        .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]]);
                });
            },
        );
        assert_eq!(left, 0, "the door is in the wall, so none is left behind");
        let host = doc
            .opo_object(door)
            .and_then(|o| o.host)
            .expect("still hosted");
        assert_eq!(host.wall, wall);
        assert!((host.distance - 4000.0).abs() < 1e-6, "{}", host.distance);
    }
}
