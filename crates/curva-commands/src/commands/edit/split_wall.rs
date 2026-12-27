//! Cutting a wall where curves or other walls cross its path: the pieces it becomes, each keeping
//! the wall's style, height and level, and the doors and windows that keep to the piece their
//! centre lies on. Used by `Split` and `Trim`.

use curva_architecture::doors::{self, DoorSize};
use curva_architecture::wall_cut::{Piece, cut_path, length_of, place_openings};
use curva_architecture::walls::WALL_TYPE;
use curva_architecture::windows::{self, WINDOW_TYPE};
use curva_document::Document;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::{Curve, KernelError, Point};

/// A wall cut into pieces: the pieces as objects, and the openings each keeps, by the opening's
/// id, its new distance, and the index of its piece.
pub(crate) struct Cut {
    pub pieces: Vec<OpoObject>,
    pub rehost: Vec<(usize, u64, f64)>,
}

/// The path of `id` when it is a wall.
pub(crate) fn wall_path(doc: &Document, id: u64) -> Option<Vec<Point>> {
    doc.opo_object(id)
        .filter(|object| object.opo_type == WALL_TYPE)?
        .inputs
        .get(PATH)
        .cloned()
}

/// The arc length along `path` of the place nearest to `at`.
fn arc_of(path: &[Point], at: Point) -> f64 {
    let mut walked = 0.0;
    let mut best = (f64::INFINITY, 0.0);
    for w in path.windows(2) {
        let (r, seg) = (
            [w[1][0] - w[0][0], w[1][1] - w[0][1]],
            (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]),
        );
        let t = if seg > 0.0 {
            (((at[0] - w[0][0]) * r[0] + (at[1] - w[0][1]) * r[1]) / (seg * seg)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let proj = [w[0][0] + t * r[0], w[0][1] + t * r[1]];
        let distance = (at[0] - proj[0]).hypot(at[1] - proj[1]);
        if distance < best.0 {
            best = (distance, walked + t * seg);
        }
        walked += seg;
    }
    best.1
}

/// The arc lengths along `path` where a plan segment of `other` crosses it.
fn crossings_with_path(path: &[Point], other: &[Point]) -> Vec<f64> {
    let mut found = Vec::new();
    let mut walked = 0.0;
    for w in path.windows(2) {
        let r = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let seg = r[0].hypot(r[1]);
        for o in other.windows(2) {
            let s = [o[1][0] - o[0][0], o[1][1] - o[0][1]];
            let denom = r[0] * s[1] - r[1] * s[0];
            if denom.abs() <= 1e-12 * seg * s[0].hypot(s[1]) {
                continue;
            }
            // Solve a + t r = c + u s for t and u, where q = c - a.
            let q = [o[0][0] - w[0][0], o[0][1] - w[0][1]];
            let t = (q[0] * s[1] - q[1] * s[0]) / denom;
            let u = (q[0] * r[1] - q[1] * r[0]) / denom;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                found.push(walked + t * seg);
            }
        }
        walked += seg;
    }
    found
}

/// The arc lengths along `path` where the cutting curves and walls cross it.
fn cut_positions(
    path: &[Point],
    curves: &[Curve],
    paths: &[Vec<Point>],
) -> Result<Vec<f64>, KernelError> {
    let mut cuts = Vec::new();
    for curve in curves {
        for w in path.windows(2) {
            let Ok(segment) = Curve::line(w[0], w[1]) else {
                continue;
            };
            for point in curva_kernel::crossings(&segment, curve)? {
                cuts.push(arc_of(path, point));
            }
        }
    }
    for other in paths {
        cuts.extend(crossings_with_path(path, other));
    }
    Ok(cuts)
}

/// The wall `wall` cut where `curves` and the walls with paths `paths` cross it. None when it is
/// not a wall, or when nothing cuts it into two or more pieces.
pub(crate) fn cut_wall(
    doc: &Document,
    wall: u64,
    curves: &[Curve],
    paths: &[Vec<Point>],
) -> Result<Option<Cut>, KernelError> {
    let Some(object) = doc.opo_object(wall).filter(|o| o.opo_type == WALL_TYPE) else {
        return Ok(None);
    };
    let Some(path) = object.inputs.get(PATH) else {
        return Ok(None);
    };
    let pieces = cut_path(path, &cut_positions(path, curves, paths)?);
    if pieces.len() < 2 {
        return Ok(None);
    }
    let unit = doc.state().unit.millimetres();
    let openings: Vec<(u64, f64, f64)> = doc
        .hosted_by(wall)
        .into_iter()
        .filter_map(|door| {
            let item = doc.opo_object(door)?;
            let host = item.host?;
            Some((door, host.distance, half_width(item, unit)))
        })
        .collect();
    Ok(Some(Cut {
        rehost: place_openings(&pieces, &openings),
        pieces: pieces
            .iter()
            .map(|piece| piece_object(object, piece))
            .collect(),
    }))
}

/// Half the width of an opening in the model's unit: its own width, or the fit width of its type
/// when it has none, as the door-fit check takes it.
fn half_width(item: &OpoObject, unit: f64) -> f64 {
    let fallback = match item.opo_type.as_str() {
        WINDOW_TYPE => windows::FIT_WIDTH_MM,
        _ => doors::FIT_WIDTH_MM,
    };
    let width = DoorSize::of(&item.opo_type, &item.values)
        .width
        .unwrap_or(fallback);
    width / unit / 2.0
}

/// What a wall cut into `pieces` becomes, for a make: its longest piece replaces the wall, so the
/// wall keeps its id, name, colour and user text; the other pieces are new objects, with the look
/// of the wall (`base` is how many derived objects the make has before these). The openings are
/// re-hosted on the pieces they stand on, and an opening that stands on none is removed with
/// the wall it was in.
pub(crate) fn cut_made(
    doc: &Document,
    wall: u64,
    pieces: Vec<OpoObject>,
    rehost: &[(usize, u64, f64)],
    base: usize,
) -> crate::recipe::Made {
    use crate::recipe::{Derived, Edit, Made, Target};
    use curva_document::Shape;
    let length = |piece: &OpoObject| piece.inputs.get(PATH).map_or(0.0, |p| length_of(p));
    let longest = (0..pieces.len()).fold(0, |best, i| {
        if length(&pieces[i]) > length(&pieces[best]) {
            i
        } else {
            best
        }
    });
    let mut made = Made::default();
    let mut target = Vec::with_capacity(pieces.len());
    let mut added = base;
    for (i, piece) in pieces.iter().enumerate() {
        if i == longest {
            target.push(Target::Kept(wall));
            made.replace.push((wall, Shape::Opo(piece.clone())));
        } else {
            target.push(Target::Added(added));
            added += 1;
            made.derived.push(Derived {
                shape: Shape::Opo(piece.clone()),
                from: wall,
                history: None,
            });
        }
    }
    let kept: Vec<u64> = rehost.iter().map(|&(_, opening, _)| opening).collect();
    made.remove.extend(
        doc.hosted_by(wall)
            .into_iter()
            .filter(|opening| !kept.contains(opening)),
    );
    made.edits.push(Edit::Follow(vec![(wall, target.clone())]));
    made.edits.push(Edit::Rehost(
        rehost
            .iter()
            .map(|&(index, opening, distance)| (target[index], opening, distance))
            .collect(),
    ));
    made
}

/// A wall object for one piece: the wall's own settings and level, on the piece's path.
fn piece_object(wall: &OpoObject, piece: &Piece) -> OpoObject {
    let mut object = wall.clone();
    object.inputs.insert(PATH.to_owned(), piece.path.clone());
    object.host = None;
    object
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::Host;

    /// A 6000 mm wall along x, with a door centred at 1000 and one at 5000 along it.
    fn wall_with_doors(doc: &mut Document) -> (u64, u64, u64) {
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        );
        let door = |distance: f64| {
            let mut object = OpoObject::new(curva_architecture::doors::DOOR_TYPE);
            object.host = Some(Host {
                wall,
                distance,
                hinge_flipped: false,
                swing_flipped: false,
                at: None,
            });
            object
        };
        let near = doc.add_opo(door(1000.0));
        let far = doc.add_opo(door(5000.0));
        (wall, near, far)
    }

    #[test]
    fn a_wall_cut_by_a_line_at_2000_and_3500_keeps_each_door_on_its_own_piece() {
        let mut doc = Document::default();
        let (wall, near, far) = wall_with_doors(&mut doc);
        let across_2000 = Curve::line([2000.0, -500.0, 0.0], [2000.0, 500.0, 0.0]).unwrap();
        let across_3500 = Curve::line([3500.0, -500.0, 0.0], [3500.0, 500.0, 0.0]).unwrap();
        let cut = cut_wall(&doc, wall, &[across_2000, across_3500], &[])
            .unwrap()
            .expect("a wall cut into pieces");
        let lengths: Vec<f64> = cut
            .pieces
            .iter()
            .map(|p| length_between(&p.inputs[PATH]))
            .collect();
        assert_eq!(lengths, vec![2000.0, 1500.0, 2500.0]);
        // The door centred at 1000 stays 1000 along the first piece; the one at 5000 is 1500
        // along the third, which starts at 3500.
        assert!(cut.rehost.contains(&(0, near, 1000.0)), "{:?}", cut.rehost);
        assert!(cut.rehost.contains(&(2, far, 1500.0)), "{:?}", cut.rehost);
    }

    #[test]
    fn a_curve_that_misses_the_wall_cuts_nothing() {
        let mut doc = Document::default();
        let (wall, _, _) = wall_with_doors(&mut doc);
        let beside = Curve::line([0.0, 900.0, 0.0], [6000.0, 900.0, 0.0]).unwrap();
        assert!(cut_wall(&doc, wall, &[beside], &[]).unwrap().is_none());
    }

    #[test]
    fn a_wall_crossing_the_path_cuts_it_where_they_meet() {
        let mut doc = Document::default();
        let (wall, _, _) = wall_with_doors(&mut doc);
        let crossing = vec![[2000.0, -500.0, 0.0], [2000.0, 500.0, 0.0]];
        let cut = cut_wall(&doc, wall, &[], &[crossing])
            .unwrap()
            .expect("cut");
        assert_eq!(cut.pieces.len(), 2);
    }

    fn length_between(path: &[Point]) -> f64 {
        path.windows(2)
            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
            .sum()
    }
}
