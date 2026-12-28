//! Edits of a stored loop, as plain geometry with no screen in them: move a corner, move a straight
//! side, drag an arc's middle, set a circle's centre or radius, add and remove a corner. Each takes a
//! loop and returns the new one, or the plain reason it cannot be done. Neighbours that the edit does
//! not touch stay as they are; an arc whose ends move keeps its bulge, its middle moving with its
//! chord. Outlines and holes use the same functions.

use crate::loops::{StoredEdge, arc_frame, on};
use curva_kernel::Point;
use std::f64::consts::{PI, TAU};

/// Under this a point is taken to be on another point, or an angle at a join.
const SAME: f64 = 1e-9;

fn add(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}

fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}

fn scale(a: Point, k: f64) -> Point {
    std::array::from_fn(|i| a[i] * k)
}

/// The edge with its start moved by `d_start` and its end by `d_end`. An arc keeps its bulge: its
/// middle moves by the mean of its ends' moves.
fn shifted(edge: &StoredEdge, d_start: Point, d_end: Point) -> Result<StoredEdge, &'static str> {
    match edge {
        StoredEdge::Line { start, end } => Ok(StoredEdge::Line {
            start: add(*start, d_start),
            end: add(*end, d_end),
        }),
        StoredEdge::Arc {
            start,
            through,
            end,
        } => {
            let moved = StoredEdge::Arc {
                start: add(*start, d_start),
                through: add(*through, scale(add(d_start, d_end), 0.5)),
                end: add(*end, d_end),
            };
            if let StoredEdge::Arc {
                start,
                through,
                end,
            } = &moved
                && arc_frame(*start, *through, *end).is_none()
            {
                return Err("the arc would become straight or fold back on itself");
            }
            Ok(moved)
        }
        StoredEdge::Circle { .. } => Err("a circle has no corners or sides to move"),
        StoredEdge::Curve { .. } => {
            Err("a general curve is kept as points; its corners cannot be moved")
        }
        StoredEdge::Other(_) => Err("an edge this version does not know cannot be edited"),
    }
}

fn check_index(edges: &[StoredEdge], index: usize) -> Result<(), &'static str> {
    if index < edges.len() {
        Ok(())
    } else {
        Err("there is no such corner or side")
    }
}

/// The loop with corner `index` (the start of edge `index`) moved to `to`. The edges on either side
/// of it change; the rest do not.
///
/// # Errors
///
/// When the index is out of range, the loop has no corners (a circle), an edge cannot be moved, or
/// an arc would fold.
pub fn move_corner(
    edges: &[StoredEdge],
    index: usize,
    to: Point,
) -> Result<Vec<StoredEdge>, &'static str> {
    check_index(edges, index)?;
    let n = edges.len();
    let previous = (index + n - 1) % n;
    let old = edges[index].start().ok_or("the corner is not known")?;
    let delta = sub(to, old);
    let mut out = edges.to_vec();
    out[previous] = shifted(&edges[previous], [0.0; 3], delta)?;
    out[index] = shifted(&edges[index], delta, [0.0; 3])?;
    Ok(out)
}

/// The loop with side `index` (edge `index`) moved by `offset`, both its corners with it. The two
/// edges that meet it at its corners change their ends; the rest do not.
///
/// # Errors
///
/// When the index is out of range, the side is a circle or a general curve, or an arc would fold.
pub fn move_side(
    edges: &[StoredEdge],
    index: usize,
    offset: Point,
) -> Result<Vec<StoredEdge>, &'static str> {
    check_index(edges, index)?;
    let n = edges.len();
    let previous = (index + n - 1) % n;
    let next = (index + 1) % n;
    let mut out = edges.to_vec();
    out[previous] = shifted(&edges[previous], [0.0; 3], offset)?;
    out[index] = shifted(&edges[index], offset, offset)?;
    out[next] = shifted(&edges[next], offset, [0.0; 3])?;
    Ok(out)
}

/// The loop with the middle of arc `index` dragged to `to`, so its bulge changes; the arc still
/// starts and ends where it did.
///
/// # Errors
///
/// When the index is out of range, the edge is not an arc, or the arc would be straight.
pub fn drag_arc_middle(
    edges: &[StoredEdge],
    index: usize,
    to: Point,
) -> Result<Vec<StoredEdge>, &'static str> {
    check_index(edges, index)?;
    let StoredEdge::Arc { start, end, .. } = edges[index] else {
        return Err("only an arc has a middle to drag; a straight side moves as a side");
    };
    let moved = StoredEdge::Arc {
        start,
        through: to,
        end,
    };
    let StoredEdge::Arc {
        start,
        through,
        end,
    } = &moved
    else {
        return Err("the arc is not known");
    };
    if arc_frame(*start, *through, *end).is_none() {
        return Err("the arc would be straight");
    }
    let mut out = edges.to_vec();
    out[index] = moved;
    Ok(out)
}

/// The loop with its circle's centre and/or radius set. A circle is the only edge with these.
///
/// # Errors
///
/// When the edge is not a circle, or the radius is not above zero.
pub fn set_circle(
    edges: &[StoredEdge],
    index: usize,
    new_centre: Option<Point>,
    new_radius: Option<f64>,
) -> Result<Vec<StoredEdge>, &'static str> {
    check_index(edges, index)?;
    let StoredEdge::Circle {
        centre,
        radius,
        x,
        y,
    } = edges[index]
    else {
        return Err("only a circle has a centre and a radius");
    };
    let radius = new_radius.unwrap_or(radius);
    if radius.partial_cmp(&SAME) != Some(std::cmp::Ordering::Greater) {
        return Err("a circle's radius must be above zero");
    }
    let mut out = edges.to_vec();
    out[index] = StoredEdge::Circle {
        centre: new_centre.unwrap_or(centre),
        radius,
        x,
        y,
    };
    Ok(out)
}

/// The loop with a corner added on edge `index` at `at`, projected onto the edge: a straight side
/// splits in two, an arc in two arcs through their middles, a circle in two half circles.
///
/// # Errors
///
/// When the index is out of range, the point is on an existing corner, or the edge is a general
/// curve or unknown.
pub fn add_corner(
    edges: &[StoredEdge],
    index: usize,
    at: Point,
) -> Result<Vec<StoredEdge>, &'static str> {
    check_index(edges, index)?;
    let parts: Vec<StoredEdge> = match &edges[index] {
        StoredEdge::Line { start, end } => {
            let dir = sub(*end, *start);
            let len2 = dir.iter().map(|v| v * v).sum::<f64>();
            if len2.partial_cmp(&SAME) != Some(std::cmp::Ordering::Greater) {
                return Err("the side has no length to put a corner on");
            }
            let t = (sub(at, *start)
                .iter()
                .zip(&dir)
                .map(|(a, b)| a * b)
                .sum::<f64>()
                / len2)
                .clamp(0.0, 1.0);
            if t < 1e-9 || t > 1.0 - 1e-9 {
                return Err("a corner there would sit on an existing corner");
            }
            let p = add(*start, scale(dir, t));
            vec![
                StoredEdge::Line {
                    start: *start,
                    end: p,
                },
                StoredEdge::Line {
                    start: p,
                    end: *end,
                },
            ]
        }
        StoredEdge::Arc {
            start,
            through,
            end,
        } => {
            let (centre, radius, x, y, sweep) =
                arc_frame(*start, *through, *end).ok_or("the arc is not known")?;
            let t = angle_on(centre, x, y, at);
            if t <= 1e-9 || t >= sweep - 1e-9 {
                return Err("a corner there would sit on an existing corner");
            }
            let p = on(centre, radius, x, y, t);
            vec![
                StoredEdge::Arc {
                    start: *start,
                    through: on(centre, radius, x, y, t / 2.0),
                    end: p,
                },
                StoredEdge::Arc {
                    start: p,
                    through: on(centre, radius, x, y, (t + sweep) / 2.0),
                    end: *end,
                },
            ]
        }
        StoredEdge::Circle {
            centre,
            radius,
            x,
            y,
        } => {
            let t = angle_on(*centre, *x, *y, at);
            let at_angle = |k: f64| on(*centre, *radius, *x, *y, t + k * PI);
            vec![
                StoredEdge::Arc {
                    start: at_angle(0.0),
                    through: at_angle(0.5),
                    end: at_angle(1.0),
                },
                StoredEdge::Arc {
                    start: at_angle(1.0),
                    through: at_angle(1.5),
                    end: at_angle(2.0),
                },
            ]
        }
        StoredEdge::Curve { .. } => {
            return Err("a general curve is kept as points; a corner cannot be added to it");
        }
        StoredEdge::Other(_) => return Err("an edge this version does not know cannot be split"),
    };
    let mut out = edges[..index].to_vec();
    out.extend(parts);
    out.extend_from_slice(&edges[index + 1..]);
    Ok(out)
}

/// The angle of `at`, projected onto the circle, measured from `x` towards `y`, in `[0, TAU)`.
fn angle_on(centre: Point, x: Point, y: Point, at: Point) -> f64 {
    let v = sub(at, centre);
    let dot = |a: Point, b: Point| a.iter().zip(&b).map(|(p, q)| p * q).sum::<f64>();
    dot(v, y).atan2(dot(v, x)).rem_euclid(TAU)
}

/// The loop with corner `index` removed, the two sides on either side of it made one. Only a corner
/// between two straight sides can go, and a loop keeps at least three sides.
///
/// # Errors
///
/// When fewer than three sides would remain, or the corner is between curves.
pub fn remove_corner(edges: &[StoredEdge], index: usize) -> Result<Vec<StoredEdge>, &'static str> {
    check_index(edges, index)?;
    let n = edges.len();
    if n <= 3 {
        return Err("a loop keeps at least three sides");
    }
    let previous = (index + n - 1) % n;
    let (StoredEdge::Line { start, .. }, StoredEdge::Line { end, .. }) =
        (&edges[previous], &edges[index])
    else {
        return Err("only a corner between two straight sides can be removed");
    };
    let merged = StoredEdge::Line {
        start: *start,
        end: *end,
    };
    let mut out = edges.to_vec();
    out[previous] = merged;
    out.remove(index);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loops::loop_points;

    fn square() -> Vec<StoredEdge> {
        let p = [
            [0.0, 0.0, 0.0],
            [1000.0, 0.0, 0.0],
            [1000.0, 1000.0, 0.0],
            [0.0, 1000.0, 0.0],
        ];
        (0..4)
            .map(|i| StoredEdge::Line {
                start: p[i],
                end: p[(i + 1) % 4],
            })
            .collect()
    }

    fn circle() -> Vec<StoredEdge> {
        vec![StoredEdge::Circle {
            centre: [0.0, 0.0, 0.0],
            radius: 1000.0,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        }]
    }

    #[test]
    fn moving_a_corner_changes_only_the_two_sides_that_meet_it() {
        let moved = move_corner(&square(), 1, [1200.0, 0.0, 0.0]).expect("a corner moves");
        assert_eq!(moved.len(), 4);
        assert_eq!(moved[0].end(), Some([1200.0, 0.0, 0.0]));
        assert_eq!(moved[1].start(), Some([1200.0, 0.0, 0.0]));
        assert_eq!(moved[2], square()[2], "the far side is untouched");
    }

    #[test]
    fn an_arc_whose_end_moves_keeps_its_bulge() {
        let mut edges = square();
        edges[1] = StoredEdge::Arc {
            start: [1000.0, 0.0, 0.0],
            through: [1100.0, 500.0, 0.0],
            end: [1000.0, 1000.0, 0.0],
        };
        let moved = move_corner(&edges, 2, [1000.0, 1100.0, 0.0]).expect("the corner moves");
        let StoredEdge::Arc { through, .. } = moved[1] else {
            panic!("still an arc");
        };
        assert!((through[0] - 1100.0).abs() < 1e-9 && (through[1] - 550.0).abs() < 1e-9);
    }

    #[test]
    fn moving_a_side_moves_both_its_corners_and_the_sides_that_meet_it() {
        let moved = move_side(&square(), 0, [0.0, -100.0, 0.0]).expect("the side moves");
        assert_eq!(moved[0].start(), Some([0.0, -100.0, 0.0]));
        assert_eq!(moved[0].end(), Some([1000.0, -100.0, 0.0]));
        assert_eq!(moved[2], square()[2]);
    }

    #[test]
    fn a_circle_has_no_corners_to_move_and_its_centre_and_radius_can_be_set() {
        assert!(move_corner(&circle(), 0, [1.0, 1.0, 0.0]).is_err());
        let set = set_circle(&circle(), 0, Some([5.0, 5.0, 0.0]), Some(250.0)).expect("set");
        assert!(matches!(
            set[0],
            StoredEdge::Circle { centre, radius, .. } if centre == [5.0, 5.0, 0.0] && radius == 250.0
        ));
        assert!(set_circle(&circle(), 0, None, Some(0.0)).is_err());
        assert!(set_circle(&square(), 0, None, Some(10.0)).is_err());
    }

    #[test]
    fn dragging_an_arc_middle_changes_only_its_bulge() {
        let mut edges = square();
        edges[0] = StoredEdge::Arc {
            start: [0.0, 0.0, 0.0],
            through: [500.0, -50.0, 0.0],
            end: [1000.0, 0.0, 0.0],
        };
        let dragged = drag_arc_middle(&edges, 0, [500.0, -200.0, 0.0]).expect("drags");
        assert_eq!(dragged[0].start(), Some([0.0, 0.0, 0.0]));
        assert_eq!(dragged[0].end(), Some([1000.0, 0.0, 0.0]));
        assert!(
            drag_arc_middle(&edges, 0, [500.0, 0.0, 0.0]).is_err(),
            "a straight arc is refused"
        );
        assert!(drag_arc_middle(&square(), 0, [500.0, -1.0, 0.0]).is_err());
    }

    #[test]
    fn a_corner_added_on_a_side_splits_it_and_on_a_corner_is_refused() {
        let split = add_corner(&square(), 0, [400.0, 0.0, 0.0]).expect("a corner is added");
        assert_eq!(split.len(), 5);
        assert_eq!(split[0].end(), Some([400.0, 0.0, 0.0]));
        assert!(add_corner(&square(), 0, [0.0, 0.0, 0.0]).is_err());
    }

    #[test]
    fn a_corner_added_on_a_circle_makes_two_half_arcs_that_join() {
        let split = add_corner(&circle(), 0, [1000.0, 0.0, 0.0]).expect("split");
        assert_eq!(split.len(), 2);
        assert_eq!(split[0].end(), split[1].start());
        assert_eq!(split[1].end(), split[0].start());
        assert_eq!(loop_points(&split).len(), 2 * crate::loops::ARC_SAMPLES);
    }

    #[test]
    fn a_corner_between_straight_sides_is_removed_and_keeps_three_sides() {
        let removed = remove_corner(&square(), 1).expect("removed");
        assert_eq!(removed.len(), 3);
        assert_eq!(removed[0].start(), Some([0.0, 0.0, 0.0]));
        assert_eq!(removed[0].end(), Some([1000.0, 1000.0, 0.0]));
        let triangle = remove_corner(&square(), 1).expect("removed");
        assert!(
            remove_corner(&triangle, 0).is_err(),
            "a triangle keeps its three sides"
        );
    }
}
