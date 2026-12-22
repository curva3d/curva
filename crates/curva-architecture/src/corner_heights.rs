//! Corners between walls of different base or height (#1228). OPO mitres walls in plan only
//! (decision 0026), so where one wall stands alone above or below the other, half of the corner is
//! empty. Such a wall is built again in a scene without that neighbour, on a path run on past the
//! corner, then cut by the mitre over the height the two share and by the neighbour's outer face.
//! The stored path, the doors' places, the plan and the IFC axis do not change.

use crate::convert;
use crate::corner_geometry::{
    EPS, Plan, Span, along, dist, half_square, inner_outer, prism, stand, towards,
};
use crate::walls::{Built, Detail, WallError, failed, wall_type};
use curva_kernel::{Body, Combine};
use opo_engine::{Anchor, Evaluated, Placement, build_scene};
use serde_json::{Map, Value, json};

/// Corners flatter or sharper than this (the sine of their angle) are left as OPO builds them.
const LEAST_SINE: f64 = 0.25;

/// One straight wall in plan: its path's two ends (millimetres) and its height span.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Straight {
    ends: [Plan; 2],
    span: Span,
}

/// An end of a wall that must run on: which end of which wall, and the one wall it meets there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Lengthen {
    wall: usize,
    end: usize,
    neighbour: usize,
}

fn same(p: Plan, q: Plan) -> bool {
    dist(p, q) < EPS
}

/// The ends to lengthen: a wall whose end meets exactly one other wall at a corner, and which
/// stands alone at some height that neighbour does not.
fn lengthened_ends(walls: &[Straight]) -> Vec<Lengthen> {
    let mut out = Vec::new();
    for (i, w) in walls.iter().enumerate() {
        for end in 0..2 {
            let at = w.ends[end];
            let others: Vec<usize> = (0..walls.len())
                .filter(|&j| j != i && walls[j].ends.iter().any(|p| same(*p, at)))
                .collect();
            let [j] = others[..] else { continue };
            let o = walls[j];
            let other_far = if same(o.ends[0], at) {
                o.ends[1]
            } else {
                o.ends[0]
            };
            let (a, b) = (towards(at, w.ends[1 - end]), towards(at, other_far));
            let sine = (a[0] * b[1] - a[1] * b[0]).abs();
            if sine >= LEAST_SINE && !stand(w.span, o.span).alone.is_empty() {
                out.push(Lengthen {
                    wall: i,
                    end,
                    neighbour: j,
                });
            }
        }
    }
    out
}

/// Whether `p` lies on the wall's path.
fn on_path(p: Plan, w: &Straight) -> bool {
    let [a, b] = w.ends;
    dist(a, p) + dist(p, b) - dist(a, b) < 1e-3
}

/// The walls built beside `wall` in its own scene: those it meets (at a corner or a T), without
/// the neighbours it runs past.
fn scene_walls(walls: &[Straight], wall: usize, without: &[Lengthen]) -> Vec<usize> {
    let w = &walls[wall];
    let meets = |o: &Straight| {
        o.ends.iter().any(|p| on_path(*p, w)) || w.ends.iter().any(|p| on_path(*p, o))
    };
    std::iter::once(wall)
        .chain(
            (0..walls.len()).filter(|&j| {
                j != wall && without.iter().all(|l| l.neighbour != j) && meets(&walls[j])
            }),
        )
        .collect()
}

/// What one lengthened end needs: how far the path runs on, and the solids to take off.
struct End {
    extra: f64,
    cutters: Vec<Body>,
}

/// The run-on and cutters of the end `l`, in the wall's own frame (its base at height 0); the
/// walls are `thick` millimetres thick.
fn end_cut(walls: &[Straight], l: Lengthen, thick: (f64, f64)) -> Result<Option<End>, WallError> {
    let (w, n) = (walls[l.wall], walls[l.neighbour]);
    let joint = w.ends[l.end];
    let far = w.ends[1 - l.end];
    let other_far = if same(n.ends[0], joint) {
        n.ends[1]
    } else {
        n.ends[0]
    };
    let (tw, tn) = thick;
    let Some((inner, outer)) = inner_outer(joint, far, tw, other_far, tn) else {
        return Ok(None);
    };
    // Past the joint: beyond the outer corner, with room for the outer face to trim.
    let u = towards(far, joint);
    let past = |p: Plan| (p[0] - joint[0]) * u[0] + (p[1] - joint[1]) * u[1];
    let extra = past(outer).max(past(inner)).max(0.0) + tw + tn;
    let size = 4.0 * (extra + tw + tn);
    let base = w.span.0;
    let mut cutters = Vec::new();
    if let Some((from, to)) = stand(w.span, n.span).shared {
        let beyond_mitre = along(joint, u, size);
        let half = half_square(inner, outer, beyond_mitre, joint, size);
        cutters.push(prism(&half, from - base, to - base).map_err(failed)?);
    }
    // The neighbour's outer face: its long side further along the wall's run.
    let v = towards(joint, other_far);
    let side = [-v[1], v[0]];
    let sign = (u[0] * side[0] + u[1] * side[1]).signum();
    let normal = [side[0] * sign, side[1] * sign];
    let face = along(joint, normal, tn / 2.0);
    let half = half_square(
        face,
        along(face, v, 1.0),
        along(face, normal, size),
        face,
        size,
    );
    cutters.push(prism(&half, -1.0, w.span.1 - base + 1.0).map_err(failed)?);
    Ok(Some(End { extra, cutters }))
}

/// The wall build the corner solids are taken from.
struct Build<'a, 'o> {
    paths: &'a [(Value, Map<String, Value>)],
    walls: &'a [Evaluated<'o>],
    doors: &'a [Placement<'a, 'o>],
    straights: Vec<Straight>,
    detail: Detail,
}

impl Build<'_, '_> {
    /// The wall's total thickness in millimetres.
    fn thickness(&self, wall: usize) -> Result<f64, WallError> {
        let metres = self.walls[wall]
            .value("total_thickness")
            .map_err(failed)?
            .as_f64()
            .ok_or_else(|| WallError("the wall type has no total thickness".into()))?;
        Ok(metres * convert::MM)
    }

    /// Whether the corner geometry covers this wall: it is centred on its path.
    fn centred(&self, wall: usize) -> bool {
        self.paths[wall]
            .1
            .get("location_line")
            .and_then(Value::as_str)
            == Some("wall_centre")
    }

    /// The wall's solid with the corners of `ends` filled, in its own frame, or `None` when none
    /// of them can be.
    fn solid(
        &self,
        wall: usize,
        ends: &[Lengthen],
        built: &mut Built,
    ) -> Result<Option<Body>, WallError> {
        let mut path = self.straights[wall].ends;
        let u = towards(path[0], path[1]);
        let mut cutters = Vec::new();
        let mut taken = Vec::new();
        let mut before_start = 0.0;
        for &l in ends {
            if !self.centred(wall) || !self.centred(l.neighbour) {
                continue;
            }
            let thick = (self.thickness(wall)?, self.thickness(l.neighbour)?);
            let Some(end) = end_cut(&self.straights, l, thick)? else {
                continue;
            };
            if l.end == 0 {
                path[0] = along(path[0], u, -end.extra);
                before_start = end.extra;
            } else {
                path[1] = along(path[1], u, end.extra);
            }
            cutters.extend(end.cutters);
            taken.push(l);
        }
        if taken.is_empty() {
            return Ok(None);
        }
        let mm = convert::MM;
        let (library, object) = wall_type()?;
        let mut inputs = Map::new();
        inputs.insert("path".into(), json!(path.map(|p| [p[0] / mm, p[1] / mm])));
        let lengthened = object
            .evaluate(library, &self.paths[wall].1, &inputs, None)
            .map_err(failed)?;
        let beside = scene_walls(&self.straights, wall, &taken);
        let refs: Vec<&Evaluated<'_>> = std::iter::once(&lengthened)
            .chain(beside[1..].iter().map(|&j| &self.walls[j]))
            .collect();
        // The doors of these walls, OPO cutting their openings as in the main scene. A door's
        // place is measured along its path, so it moves with a start that ran on.
        let doors: Vec<Placement<'_, '_>> = self
            .doors
            .iter()
            .filter_map(|d| {
                let k = beside.iter().position(|&j| j == d.wall)?;
                Some(Placement {
                    object: d.object,
                    wall: k,
                    at: if k == 0 {
                        d.at + before_start / mm
                    } else {
                        d.at
                    },
                    height: 0.0,
                    offset: 0.0,
                    width: None,
                    from: Anchor::Start,
                })
            })
            .collect();
        let scene = build_scene(&refs, &doors, self.detail.lod()).map_err(failed)?;
        let mut body = convert::body(&scene.walls[0].body, &mut built.report)
            .map_err(failed)?
            .ok_or_else(|| WallError("the lengthened wall has no solid".into()))?;
        for cutter in &cutters {
            body = body
                .combined(cutter, Combine::Difference)
                .map_err(failed)?
                .ok_or_else(|| WallError("the cut leaves no wall".into()))?;
        }
        Ok(Some(body))
    }
}

/// Each wall's path ends and height span, from its path, values and base height.
fn straights(paths: &[(Value, Map<String, Value>)], bases: &[f64]) -> Vec<Straight> {
    let mm = convert::MM;
    paths
        .iter()
        .zip(bases)
        .map(|((path, values), base)| {
            let coordinate = |i: usize, k: usize| path[i][k].as_f64().unwrap_or(0.0) * mm;
            let height = values
                .get("unconnected_height")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                * mm;
            Straight {
                ends: [0, 1].map(|i| [coordinate(i, 0), coordinate(i, 1)]),
                span: (*base, base + height),
            }
        })
        .collect()
}

/// Puts the filled-corner solid of each wall that needs one in place of its solid in `built`.
/// `paths`, `walls` and `bases` are each wall's path and values, its evaluation and its base
/// height in millimetres; `doors` are the openings in them. Called after the walls are added.
///
/// # Errors
///
/// When a lengthened wall cannot be built or cut.
pub(crate) fn apply<'o>(
    paths: &[(Value, Map<String, Value>)],
    walls: &[Evaluated<'o>],
    doors: &[Placement<'_, 'o>],
    bases: &[f64],
    detail: Detail,
    built: &mut Built,
) -> Result<(), WallError> {
    let build = Build {
        paths,
        walls,
        doors,
        straights: straights(paths, bases),
        detail,
    };
    let ends = lengthened_ends(&build.straights);
    for (wall, base) in bases.iter().enumerate() {
        let here: Vec<Lengthen> = ends.iter().copied().filter(|l| l.wall == wall).collect();
        if here.is_empty() {
            continue;
        }
        let Some(solid) = built.solid_walls.iter().position(|&w| w == wall) else {
            continue;
        };
        if let Some(body) = build.solid(wall, &here, built)? {
            built.solids[solid] = body.translated([0.0, 0.0, *base]);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(a: Plan, b: Plan, span: Span) -> Straight {
        Straight { ends: [a, b], span }
    }

    fn lengthened(wall: usize, end: usize, neighbour: usize) -> Lengthen {
        Lengthen {
            wall,
            end,
            neighbour,
        }
    }

    const EAST: [Plan; 2] = [[0.0, 0.0], [4000.0, 0.0]];
    const NORTH: [Plan; 2] = [[4000.0, 0.0], [4000.0, 2000.0]];

    fn corner(a: Span, b: Span) -> [Straight; 2] {
        [
            straight(EAST[0], EAST[1], a),
            straight(NORTH[0], NORTH[1], b),
        ]
    }

    #[test]
    fn equal_walls_lengthen_nothing() {
        assert!(lengthened_ends(&corner((0.0, 2700.0), (0.0, 2700.0))).is_empty());
    }

    #[test]
    fn the_wall_that_stands_alone_somewhere_is_lengthened() {
        assert_eq!(
            lengthened_ends(&corner((500.0, 2700.0), (0.0, 2700.0))),
            vec![lengthened(1, 0, 0)]
        );
        assert_eq!(
            lengthened_ends(&corner((0.0, 3200.0), (0.0, 2700.0))),
            vec![lengthened(0, 1, 1)]
        );
        assert_eq!(
            lengthened_ends(&corner((0.0, 2700.0), (500.0, 3200.0))),
            vec![lengthened(0, 1, 1), lengthened(1, 0, 0)]
        );
    }

    #[test]
    fn walls_stacked_without_a_shared_height_both_run_to_the_outer_face() {
        assert_eq!(
            lengthened_ends(&corner((0.0, 1000.0), (1000.0, 2000.0))),
            vec![lengthened(0, 1, 1), lengthened(1, 0, 0)]
        );
    }

    #[test]
    fn walls_in_line_or_three_at_a_point_are_left() {
        let line = [
            straight(EAST[0], EAST[1], (500.0, 2700.0)),
            straight(EAST[1], [8000.0, 0.0], (0.0, 2700.0)),
        ];
        assert!(lengthened_ends(&line).is_empty());
        let three = [
            straight(EAST[0], EAST[1], (500.0, 2700.0)),
            straight(NORTH[0], NORTH[1], (0.0, 2700.0)),
            straight(EAST[1], [8000.0, 0.0], (0.0, 2700.0)),
        ];
        assert!(lengthened_ends(&three).is_empty());
    }

    #[test]
    fn a_walls_scene_holds_those_it_meets_but_not_the_ones_it_runs_past() {
        let walls = [
            straight(EAST[0], EAST[1], (0.0, 2700.0)),
            straight(NORTH[0], NORTH[1], (0.0, 2700.0)),
            // A corner at the start, a T onto the middle, and one far away.
            straight(EAST[0], [0.0, 2000.0], (0.0, 2700.0)),
            straight([2000.0, 0.0], [2000.0, -1000.0], (0.0, 2700.0)),
            straight([9000.0, 9000.0], [9000.0, 12000.0], (0.0, 2700.0)),
        ];
        assert_eq!(
            scene_walls(&walls, 0, &[lengthened(0, 1, 1)]),
            vec![0, 2, 3]
        );
    }
}

#[cfg(test)]
#[path = "corner_tests.rs"]
mod built_tests;
