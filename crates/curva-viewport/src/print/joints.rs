//! Joined parts (VisualARQ's "same look, no line"): where two parts look the same where they are cut, the
//! line between them is left out. This is the pure geometry: given each part's cut outline and its look,
//! it gives back the lines to draw. The page and the print sheet both call it, so they cannot differ.

/// One part's cut outline: a closed loop of points on the sheet, and its look (its fill, hatch and colour
/// as a key). Parts with equal looks look the same, so no line is drawn between them.
pub(crate) struct Outline {
    /// The loop's corners, in order; it closes back to the first.
    pub(crate) points: Vec<[f64; 2]>,
    /// The part's look as a key: equal keys look the same.
    pub(crate) look: String,
}

/// The lines to draw for `outlines`: each outline's edges, except the stretches that lie along an
/// outline of the same look within `tolerance`, so a joint between two such parts has no line. Each line
/// is two points.
#[must_use]
pub(crate) fn joint_lines(outlines: &[Outline], tolerance: f64) -> Vec<[[f64; 2]; 2]> {
    let mut lines = Vec::new();
    for (index, outline) in outlines.iter().enumerate() {
        let n = outline.points.len();
        for k in 0..n {
            let (a, b) = (outline.points[k], outline.points[(k + 1) % n]);
            let covered = covering(outlines, index, a, b, tolerance);
            for (from, to) in uncovered(covered) {
                lines.push([lerp(a, b, from), lerp(a, b, to)]);
            }
        }
    }
    lines
}

/// The stretches of the edge `a`-`b` (as fractions 0 to 1 along it) that lie along an edge of another
/// outline of the same look, within `tolerance` of its line.
fn covering(
    outlines: &[Outline],
    index: usize,
    a: [f64; 2],
    b: [f64; 2],
    tolerance: f64,
) -> Vec<(f64, f64)> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = (dx * dx + dy * dy).sqrt();
    if length <= 0.0 {
        return Vec::new();
    }
    let (ux, uy) = (dx / length, dy / length);
    let along = |p: [f64; 2]| ((p[0] - a[0]) * ux + (p[1] - a[1]) * uy) / length;
    let across = |p: [f64; 2]| ((p[0] - a[0]) * -uy + (p[1] - a[1]) * ux).abs();
    let look = &outlines[index].look;
    let mut stretches = Vec::new();
    for (other_index, other) in outlines.iter().enumerate() {
        if other_index == index || &other.look != look {
            continue;
        }
        let n = other.points.len();
        for k in 0..n {
            let (c, d) = (other.points[k], other.points[(k + 1) % n]);
            if across(c) > tolerance || across(d) > tolerance {
                continue;
            }
            let (lo, hi) = (
                along(c).min(along(d)).max(0.0),
                along(c).max(along(d)).min(1.0),
            );
            if hi > lo {
                stretches.push((lo, hi));
            }
        }
    }
    stretches
}

/// The parts of [0, 1] that no stretch covers, as (from, to) pairs.
fn uncovered(mut covered: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    covered.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut gaps = Vec::new();
    let mut at = 0.0;
    for (lo, hi) in covered {
        if lo > at {
            gaps.push((at, lo));
        }
        at = at.max(hi);
    }
    if at < 1.0 {
        gaps.push((at, 1.0));
    }
    gaps
}

fn lerp(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64, look: &str) -> Outline {
        Outline {
            points: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
            look: look.to_owned(),
        }
    }

    /// The total length of the lines that lie on a horizontal `y` or vertical `x` line.
    fn length_on_y(lines: &[[[f64; 2]; 2]], y: f64) -> f64 {
        lines
            .iter()
            .filter(|[a, b]| (a[1] - y).abs() < 1e-9 && (b[1] - y).abs() < 1e-9)
            .map(|[a, b]| (b[0] - a[0]).abs())
            .sum()
    }

    fn length_on_x(lines: &[[[f64; 2]; 2]], x: f64) -> f64 {
        lines
            .iter()
            .filter(|[a, b]| (a[0] - x).abs() < 1e-9 && (b[0] - x).abs() < 1e-9)
            .map(|[a, b]| (b[1] - a[1]).abs())
            .sum()
    }

    /// Two same-look walls side by side: the joint at x = 1 has no line, and the outer edges keep theirs.
    #[test]
    fn two_walls_of_one_look_have_no_line_between_them() {
        let lines = joint_lines(
            &[
                rect(0.0, 0.0, 1.0, 1.0, "brick"),
                rect(1.0, 0.0, 2.0, 1.0, "brick"),
            ],
            0.01,
        );
        assert!(length_on_x(&lines, 1.0).abs() < 1e-9, "{lines:?}");
        assert!((length_on_y(&lines, 0.0) - 2.0).abs() < 1e-9);
    }

    /// An L: a long wall and a wall turning up from its end. The part of the long wall's top that lies
    /// under the other wall has no line; the rest of it keeps its line.
    #[test]
    fn an_l_of_one_look_keeps_only_the_free_stretch() {
        let lines = joint_lines(
            &[
                rect(0.0, 0.0, 2.0, 1.0, "brick"),
                rect(1.0, 1.0, 2.0, 3.0, "brick"),
            ],
            0.01,
        );
        assert!((length_on_y(&lines, 1.0) - 1.0).abs() < 1e-9, "{lines:?}");
    }

    /// A T: a wall standing on the middle of another. Its foot has no line, and the wall it stands on keeps
    /// its line only where it is free.
    #[test]
    fn a_t_of_one_look_leaves_no_line_under_the_stem() {
        let lines = joint_lines(
            &[
                rect(0.0, 0.0, 4.0, 1.0, "brick"),
                rect(1.0, 1.0, 2.0, 3.0, "brick"),
            ],
            0.01,
        );
        let under: f64 = lines
            .iter()
            .filter(|[a, b]| (a[1] - 1.0).abs() < 1e-9 && (b[1] - 1.0).abs() < 1e-9)
            .map(|[a, b]| {
                let (lo, hi) = (a[0].min(b[0]), a[0].max(b[0]));
                (hi.min(2.0) - lo.max(1.0)).max(0.0)
            })
            .sum();
        assert!(under.abs() < 1e-9, "{lines:?}");
    }

    /// A slab with another look, touching a wall: the edge between them keeps its line.
    #[test]
    fn a_part_with_another_look_keeps_its_line() {
        let lines = joint_lines(
            &[
                rect(0.0, 0.0, 2.0, 1.0, "brick"),
                rect(0.0, 1.0, 2.0, 2.0, "slab"),
            ],
            0.01,
        );
        assert!((length_on_y(&lines, 1.0) - 4.0).abs() < 1e-9, "{lines:?}");
    }

    /// Two same-look walls with a gap wider than the tolerance: the edges do not coincide, so both keep their
    /// lines along the gap.
    #[test]
    fn a_gap_wider_than_the_tolerance_keeps_both_lines() {
        let lines = joint_lines(
            &[
                rect(0.0, 0.0, 1.0, 1.0, "brick"),
                rect(1.2, 0.0, 2.2, 1.0, "brick"),
            ],
            0.1,
        );
        assert!((length_on_x(&lines, 1.0) - 1.0).abs() < 1e-9, "{lines:?}");
        assert!((length_on_x(&lines, 1.2) - 1.0).abs() < 1e-9, "{lines:?}");
    }
}
