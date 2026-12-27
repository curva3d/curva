//! Lines hidden by a filled section. A shaded plan draws the edges of its solids that lie under a
//! cut; where a section covers them on paper, they are left out (#1717).

/// How far, on paper, either side of a line is tested for cover (0.05 mm).
const SIDE_MM: f64 = 0.05;

/// The parts of paper runs that no filled section covers. Each segment is split where it crosses
/// a section's outline, and a piece is covered when both of its sides lie inside some section, so
/// a line along a section's own edge, with paper on one side, still prints.
pub(super) fn uncovered(
    runs: Vec<Vec<[f64; 2]>>,
    covers: &[Vec<Vec<[f64; 2]>>],
) -> Vec<Vec<[f64; 2]>> {
    if covers.is_empty() {
        return runs;
    }
    let mut out = Vec::new();
    for run in runs {
        let mut kept: Vec<[f64; 2]> = Vec::new();
        for pair in run.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            for window in split_at_outlines(a, b, covers).windows(2) {
                let (p, q) = (window[0], window[1]);
                // Crossings at the same point leave no piece to test.
                if (q[0] - p[0]).hypot(q[1] - p[1]) < 1e-9 {
                    continue;
                }
                if segment_covered(p, q, covers) {
                    if kept.len() >= 2 {
                        out.push(std::mem::take(&mut kept));
                    }
                    kept.clear();
                } else {
                    if kept.is_empty() {
                        kept.push(p);
                    }
                    kept.push(q);
                }
            }
        }
        if kept.len() >= 2 {
            out.push(kept);
        }
    }
    out
}

/// The points of the segment from `a` to `b`, with each point where it crosses an outline of a
/// section.
fn split_at_outlines(a: [f64; 2], b: [f64; 2], covers: &[Vec<Vec<[f64; 2]>>]) -> Vec<[f64; 2]> {
    let mut params = vec![0.0, 1.0];
    for contour in covers.iter().flatten() {
        for (c, d) in contour.iter().zip(contour.iter().cycle().skip(1)) {
            if let Some(t) = crossing(a, b, *c, *d) {
                params.push(t);
            }
        }
    }
    params.sort_by(f64::total_cmp);
    params
        .into_iter()
        .map(|t| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
        .collect()
}

/// Where the segment from `a` to `b` crosses the segment from `c` to `d`, as a share of `a` to
/// `b`; `None` when they do not cross.
fn crossing(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> Option<f64> {
    let cross = |u: [f64; 2], v: [f64; 2]| u[0] * v[1] - u[1] * v[0];
    let ab = [b[0] - a[0], b[1] - a[1]];
    let cd = [d[0] - c[0], d[1] - c[1]];
    let ac = [c[0] - a[0], c[1] - a[1]];
    let denominator = cross(ab, cd);
    if denominator.abs() < 1e-12 {
        return None;
    }
    let t = cross(ac, cd) / denominator;
    let u = cross(ac, ab) / denominator;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

fn segment_covered(a: [f64; 2], b: [f64; 2], covers: &[Vec<Vec<[f64; 2]>>]) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length < 1e-9 {
        return false;
    }
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let normal = [-dy / length * SIDE_MM, dx / length * SIDE_MM];
    let either = |p: [f64; 2]| covers.iter().any(|section| inside_contours(p, section));
    either([mid[0] + normal[0], mid[1] + normal[1]])
        && either([mid[0] - normal[0], mid[1] - normal[1]])
}

/// Whether a point lies inside a section's contours, counting crossings: a hole inside an outline
/// is outside.
fn inside_contours(p: [f64; 2], contours: &[Vec<[f64; 2]>]) -> bool {
    let mut inside = false;
    for contour in contours {
        for (a, b) in contour.iter().zip(contour.iter().cycle().skip(1)) {
            if (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
            {
                inside = !inside;
            }
        }
    }
    inside
}
