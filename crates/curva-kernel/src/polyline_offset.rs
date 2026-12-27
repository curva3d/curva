//! A polyline moved sideways, with its corners kept sharp: the offset of a wall's or a railing's
//! run. Shared by the commands and the document, which follows a railing to its slab's sides.

use crate::Point;

/// The run moved sideways by `distance` (in the model's unit): to the left of its direction for
/// a positive distance and to the right for a negative one, with its corners kept sharp. A closed
/// run stays closed. Zero is the run itself. `None` when a side of the run reverses or vanishes, as a short side does when the offset
/// is larger than it: the walls would cross, so there is no wall to make.
pub fn offset_run(run: &[Point], distance: f64) -> Option<Vec<Point>> {
    let out = offset_points(run, distance);
    if distance == 0.0 || run.len() < 2 {
        return Some(out);
    }
    // Each side of the offset run must keep its direction and have a length. Past the middle of a
    // closed run its sides turn round, and a short side turns round too whatever the run.
    let collapsed = run.windows(2).zip(out.windows(2)).any(|(a, b)| {
        let (d, e) = (
            [a[1][0] - a[0][0], a[1][1] - a[0][1]],
            [b[1][0] - b[0][0], b[1][1] - b[0][1]],
        );
        let (len, new_len) = (d[0].hypot(d[1]), e[0].hypot(e[1]));
        new_len <= 1e-9 * len || d[0] * e[0] + d[1] * e[1] <= 0.0
    });
    (!collapsed).then_some(out)
}

/// The run moved sideways, as [`offset_run`] without the check for a collapsed closed run.
fn offset_points(run: &[Point], distance: f64) -> Vec<Point> {
    if distance == 0.0 || run.len() < 2 {
        return run.to_vec();
    }
    let closed = run.len() >= 4 && crate::gap(run[0], run[run.len() - 1]) < 1e-9;
    let pts: &[Point] = if closed { &run[..run.len() - 1] } else { run };
    let n = pts.len();
    // The segments' unit directions and left normals, in plan. A segment of no length is none.
    let segment = |a: Point, b: Point| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        (len > f64::EPSILON).then(|| ([dx / len, dy / len], [-dy / len, dx / len]))
    };
    let segs: Vec<Option<([f64; 2], [f64; 2])>> = (0..if closed { n } else { n - 1 })
        .map(|i| segment(pts[i], pts[(i + 1) % n]))
        .collect();
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..n {
        let prev = if closed {
            segs[(i + n - 1) % n]
        } else {
            i.checked_sub(1).and_then(|j| segs[j])
        };
        let next = if closed {
            segs[i]
        } else {
            segs.get(i).copied().flatten()
        };
        let p = pts[i];
        let moved = match (prev, next) {
            (Some((u1, n1)), Some((u2, n2))) => {
                let cross = u1[0] * u2[1] - u1[1] * u2[0];
                if cross.abs() < 1e-12 {
                    // Parallel: the shared normal is the joint's.
                    [p[0] + distance * n1[0], p[1] + distance * n1[1]]
                } else {
                    // The two offset lines meet: the mitre.
                    let a1 = [p[0] + distance * n1[0], p[1] + distance * n1[1]];
                    let a2 = [p[0] + distance * n2[0], p[1] + distance * n2[1]];
                    let t = ((a2[0] - a1[0]) * u2[1] - (a2[1] - a1[1]) * u2[0]) / cross;
                    [a1[0] + t * u1[0], a1[1] + t * u1[1]]
                }
            }
            (Some((_, n1)), None) => [p[0] + distance * n1[0], p[1] + distance * n1[1]],
            (None, Some((_, n2))) => [p[0] + distance * n2[0], p[1] + distance * n2[1]],
            (None, None) => [p[0], p[1]],
        };
        out.push([moved[0], moved[1], p[2]]);
    }
    if closed {
        out.push(out[0]);
    }
    out
}
