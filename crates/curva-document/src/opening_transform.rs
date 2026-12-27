//! Doors and windows after a transform (spec: a transformed opening stays in its wall). Move,
//! Copy, Mirror, Rotate, Array, paste and the gumball all come through here. An opening takes
//! the distance along its wall that its new place gives, and the side the transform gives it: a
//! door mirrored with its wall stays hinged where it was for the person passing through. An
//! opening whose new place is past either end of its wall stays as it was.

use crate::opo::{Host, PATH, host_frame};
use crate::{Document, Shape};
use curva_kernel::Point;

/// An opening's place in plan before a transform: its origin and its two plan axes, as the host
/// placed them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    origin: Point,
    x: [f64; 2],
    y: [f64; 2],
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

    /// The plan path of wall `wall`, if it is a wall.
    fn wall_path(&self, wall: u64) -> Option<Vec<Point>> {
        match &self.state.object(wall)?.shape {
            Shape::Opo(opo) => opo.inputs.get(PATH).cloned(),
            _ => None,
        }
    }

    /// Hosts each opening in `places` (ids of the openings as they are now) again, after the
    /// transform `map` gives: on its wall, at the distance along it of its new origin, with the
    /// flips that keep its plan axes. An opening whose origin is not along its wall is left as it is.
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
            let Some(path) = self.wall_path(host.wall) else {
                stayed += 1;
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
            let Some((distance, wall)) = along(&path, origin) else {
                stayed += 1;
                continue;
            };
            let across = [-wall[1], wall[0]];
            let flipped = |axis: [f64; 2], wall_axis: [f64; 2]| {
                axis[0] * wall_axis[0] + axis[1] * wall_axis[1] < 0.0
            };
            let moved = Host {
                wall: host.wall,
                distance,
                hinge_flipped: flipped(x, wall),
                swing_flipped: flipped(y, across),
                at: host.at,
            };
            if let Some(object) = self.state.object_mut(id) {
                let object = std::sync::Arc::make_mut(object);
                if let Shape::Opo(opo) = &mut object.shape {
                    opo.host = Some(moved);
                }
                object.recipe = None;
            }
        }
        stayed
    }
}

/// `v` as a unit vector in plan; `None` for no length.
fn unit(v: [f64; 2]) -> Option<[f64; 2]> {
    let n = v[0].hypot(v[1]);
    (n > f64::EPSILON).then(|| [v[0] / n, v[1] / n])
}

/// The distance along `path` of the point of it nearest `at` in plan, and the unit direction of
/// the piece there. `None` when that nearest point is past either end of the path.
fn along(path: &[Point], at: Point) -> Option<(f64, [f64; 2])> {
    let mut walked = 0.0;
    // (squared distance, distance along, its raw fraction along its piece, direction)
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
    let (_, distance, raw, direction) = best?;
    (0.0..=1.0).contains(&raw).then_some((distance, direction))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opo::OpoObject;
    use curva_kernel::Similarity;

    /// A wall from (0,0) to (5000,0), and a door in it 2000 along.
    fn wall_and_door() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new("test-wall").with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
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
        assert!(!host_of(&doc, door).hinge_flipped && !host_of(&doc, door).swing_flipped);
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
    }
}
