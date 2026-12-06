//! Arcs that stop short of the corner a fillet or chamfer is for, as Rhino's `ExtendArcsBy` carries
//! them on (#845, measured): round their own circle, or straight along their end tangent.

use crate::corner_smooth::{chamfer_smooth, fillet_smooth, is_smooth};
use crate::fillet::{carrier_of, end_segment, meetings};
use crate::{
    Chamfered, Curve, KernelError, Point, Reach, chamfer_curves, cross, fillet_curves, gap,
};

/// How an arc that stops short is carried on to the corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArcReach {
    /// Round its own circle: it stays one arc.
    Arc,
    /// Straight along its end tangent: an arc and a line, joined.
    Line,
}

/// How near the corner must be to an arc for the arc to reach it.
const ON_ARC: f64 = 1e-6;

/// A curve made to reach the corner: what to work with, where it is picked, and the arc behind it
/// when only a line from the arc's end is worked with.
struct Reaching {
    curve: Curve,
    pick: Point,
    behind: Option<Curve>,
}

impl Reaching {
    /// What is kept of the curve, with the arc behind it put back.
    fn whole(self, kept: Curve) -> Result<Curve, KernelError> {
        match self.behind {
            // The kept line runs on from the arc's end, whichever way it was given.
            Some(arc) => {
                let path = kept.sample()?;
                let starts = gap(path[0], self.pick) <= gap(path[path.len() - 1], self.pick);
                Curve::compound(vec![arc, if starts { kept } else { kept.reversed() }])
            }
            None => Ok(kept),
        }
    }
}

/// `curve` made to reach its corner with `other`, if it is an arc that stops short of it.
fn reaching(
    curve: &Curve,
    pick: Point,
    (other, other_pick): (&Curve, Point),
    by: ArcReach,
) -> Result<Reaching, KernelError> {
    let as_it_is = || Reaching {
        curve: curve.clone(),
        pick,
        behind: None,
    };
    let Curve::Arc {
        centre,
        radius,
        x,
        y,
        sweep,
    } = curve
    else {
        return Ok(as_it_is());
    };
    let (other, _) = end_segment(other, other_pick)?;
    let (Ok(mine), Ok(theirs)) = (carrier_of(curve), carrier_of(&other)) else {
        return Ok(as_it_is());
    };
    let off = |c: &Curve, p: Point| c.closest_point(p).map_or(f64::INFINITY, |q| gap(p, q));
    let Some(corner) = meetings(mine, theirs, cross(*x, *y))
        .into_iter()
        .min_by(|p, q| {
            (off(curve, *p) + off(&other, *p)).total_cmp(&(off(curve, *q) + off(&other, *q)))
        })
    else {
        return Ok(as_it_is());
    };
    if off(curve, corner) <= ON_ARC {
        return Ok(as_it_is());
    }
    // From here on the arc runs towards the end nearer the corner.
    let path = curve.sample()?;
    let (start, end) = (path[0], path[path.len() - 1]);
    let forward = if gap(corner, end) <= gap(corner, start) {
        curve.clone()
    } else {
        curve.reversed()
    };
    let Curve::Arc { x, y, .. } = &forward else {
        return Ok(as_it_is());
    };
    let at = |angle: f64| -> Point {
        let (sin, cos) = angle.sin_cos();
        std::array::from_fn(|i| centre[i] + radius * (cos * x[i] + sin * y[i]))
    };
    match by {
        // Almost all the way round; the fillet or chamfer cuts it back.
        ArcReach::Arc => Ok(Reaching {
            curve: Curve::Arc {
                centre: *centre,
                radius: *radius,
                x: *x,
                y: *y,
                sweep: std::f64::consts::TAU - 1e-6,
            },
            pick,
            behind: None,
        }),
        ArcReach::Line => {
            let (sin, cos) = sweep.sin_cos();
            let tip = at(*sweep);
            // Far enough to cross anything near the corner.
            let far = 10.0 * (radius + gap(tip, corner));
            let beyond = std::array::from_fn(|i| tip[i] + far * (cos * y[i] - sin * x[i]));
            Ok(Reaching {
                curve: Curve::line(tip, beyond)?,
                pick: tip,
                behind: Some(forward),
            })
        }
    }
}

/// [`fillet_curves`] with curves that stop short carried on to the corner as `by` says: arcs
/// either way, and NURBS curves, which are rounded as Rhino rounds them (#845).
pub fn fillet_reaching(
    (first, first_pick): (&Curve, Point),
    (second, second_pick): (&Curve, Point),
    radius: f64,
    same: bool,
    by: Reach,
) -> Result<Vec<Curve>, KernelError> {
    if same {
        return fillet_curves(first, first_pick, second, second_pick, radius, same);
    }
    if is_smooth(first) || is_smooth(second) {
        return fillet_smooth((first, first_pick), (second, second_pick), radius, by);
    }
    let a = reaching(first, first_pick, (second, second_pick), by.arcs)?;
    let b = reaching(second, second_pick, (first, first_pick), by.arcs)?;
    let mut made = fillet_curves(&a.curve, a.pick, &b.curve, b.pick, radius, same)?.into_iter();
    let (Some(one), Some(two)) = (made.next(), made.next()) else {
        return Err(KernelError("those curves could not be rounded".to_owned()));
    };
    let mut whole = vec![a.whole(one)?, b.whole(two)?];
    whole.extend(made);
    Ok(whole)
}

/// [`chamfer_curves`] with curves that stop short carried on to the corner as `by` says: arcs
/// either way, and NURBS curves, which are chamfered as Rhino chamfers them (#845).
pub fn chamfer_reaching(
    (first, first_pick, first_distance): (&Curve, Point, f64),
    (second, second_pick, second_distance): (&Curve, Point, f64),
    by: Reach,
) -> Result<Chamfered, KernelError> {
    if is_smooth(first) || is_smooth(second) {
        return chamfer_smooth(
            (first, first_pick, first_distance),
            (second, second_pick, second_distance),
            by,
        );
    }
    let a = reaching(first, first_pick, (second, second_pick), by.arcs)?;
    let b = reaching(second, second_pick, (first, first_pick), by.arcs)?;
    let done = chamfer_curves(
        &a.curve,
        a.pick,
        &b.curve,
        b.pick,
        first_distance,
        second_distance,
    )?;
    Ok(Chamfered {
        first: a.whole(done.first)?,
        second: b.whole(done.second)?,
        across: done.across,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `by` for arcs, NURBS curves carried on straight.
    fn arcs(by: ArcReach) -> Reach {
        Reach {
            arcs: by,
            others: crate::OtherReach::Line,
        }
    }

    /// The arc round 5,0 of radius 5 between two angles in degrees, from the first to the second.
    fn arc(from: f64, to: f64) -> Curve {
        let at = |d: f64| {
            let (sin, cos) = d.to_radians().sin_cos();
            [5.0 + 5.0 * cos, 5.0 * sin, 0.0]
        };
        let (sin, cos) = from.to_radians().sin_cos();
        let turn = (to - from).signum();
        let x = [cos, sin, 0.0];
        let y = [-sin * turn, cos * turn, 0.0];
        Curve::arc([5.0, 0.0, 0.0], at(from), at(to), x, y).unwrap()
    }

    #[test]
    fn an_arc_that_stops_short_is_carried_on_as_in_rhino() {
        // Rhino 8 (#845): a line stopping 3 short of the corner and an arc from 90 to 150
        // degrees; the line left, the arc left and the new piece.
        let line = Curve::line([-10.0, 0.0, 0.0], [-3.0, 0.0, 0.0]).unwrap();
        let on_arc = [2.5, 5.0 * 0.75_f64.sqrt(), 0.0];
        let picked = [-6.0, 0.0, 0.0];
        let lengths =
            |curves: &[Curve]| -> Vec<f64> { curves.iter().map(|c| c.length().unwrap()).collect() };
        for (by, fillet, chamfer) in [
            (
                ArcReach::Arc,
                [9.083_920, 7.016_741, 1.403_348],
                [9.0, 6.852_307, 1.483_240],
            ),
            (
                ArcReach::Line,
                [8.649_147, 7.545_389, std::f64::consts::FRAC_PI_3],
                [8.226_497, 7.122_739, 1.732_051],
            ),
        ] {
            // Drawn either way round, the arc gives the same.
            for arc in [arc(90.0, 150.0), arc(150.0, 90.0)] {
                let made =
                    fillet_reaching((&line, picked), (&arc, on_arc), 1.0, false, arcs(by)).unwrap();
                let got = lengths(&made);
                let near = |got: &[f64], want: [f64; 3]| {
                    got.len() == 3 && got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-5)
                };
                assert!(near(&got, fillet), "{by:?} fillet {got:?}");
                let done =
                    chamfer_reaching((&line, picked, 1.0), (&arc, on_arc, 1.0), arcs(by)).unwrap();
                let got = lengths(&[done.first, done.second, done.across]);
                assert!(near(&got, chamfer), "{by:?} chamfer {got:?}");
            }
        }
    }

    #[test]
    fn an_arc_that_reaches_the_corner_is_left_as_it_is() {
        let line = Curve::line([-10.0, 0.0, 0.0], [2.0, 0.0, 0.0]).unwrap();
        let on_arc = [2.5, 5.0 * 0.75_f64.sqrt(), 0.0];
        for by in [ArcReach::Arc, ArcReach::Line] {
            let made = fillet_reaching(
                (&line, [-6.0, 0.0, 0.0]),
                (&arc(90.0, 180.0), on_arc),
                1.0,
                false,
                arcs(by),
            )
            .unwrap();
            assert!(matches!(made[1], Curve::Arc { .. }), "{by:?}");
            assert!((made[0].length().unwrap() - 9.083_920).abs() < 1e-5);
            assert!((made[1].length().unwrap() - 7.016_741).abs() < 1e-5);
        }
    }
}
