//! Where straight guides cross in plan, for `Column` with `OnGuides`: one column at each crossing.
//! Only the straight pieces of a guide count (a line, or each straight part of a polyline). A
//! crossing is a point where two pieces meet, an end included, so a grid's corners get one too.

use curva_kernel::Point;

/// The crossings of straight pieces in plan, each once. Two pieces that are parallel give none. A
/// crossing within `tol` (in the model's unit) of one already found is the same crossing.
#[must_use]
pub fn crossings(pieces: &[[Point; 2]], tol: f64) -> Vec<[f64; 2]> {
    let mut found: Vec<[f64; 2]> = Vec::new();
    for (i, a) in pieces.iter().enumerate() {
        for b in &pieces[i + 1..] {
            let Some(point) = crossing(*a, *b) else {
                continue;
            };
            let same = found
                .iter()
                .any(|q| (q[0] - point[0]).hypot(q[1] - point[1]) <= tol);
            if !same {
                found.push(point);
            }
        }
    }
    found
}

/// Where two pieces meet in plan, if they do: the point where the lines through them cross, when
/// that point lies on both pieces (an end included). Parallel pieces meet nowhere.
fn crossing(a: [Point; 2], b: [Point; 2]) -> Option<[f64; 2]> {
    let p = [a[0][0], a[0][1]];
    let r = [a[1][0] - a[0][0], a[1][1] - a[0][1]];
    let q = [b[0][0], b[0][1]];
    let s = [b[1][0] - b[0][0], b[1][1] - b[0][1]];
    let denom = r[0] * s[1] - r[1] * s[0];
    if denom.abs() < 1e-12 {
        return None;
    }
    let qp = [q[0] - p[0], q[1] - p[1]];
    let t = (qp[0] * s[1] - qp[1] * s[0]) / denom;
    let u = (qp[0] * r[1] - qp[1] * r[0]) / denom;
    let on = |v: f64| (-1e-9..=1.0 + 1e-9).contains(&v);
    (on(t) && on(u)).then(|| [p[0] + t * r[0], p[1] + t * r[1]])
}

#[cfg(test)]
mod tests {
    use super::crossings;

    fn seg(a: [f64; 2], b: [f64; 2]) -> [[f64; 3]; 2] {
        [[a[0], a[1], 0.0], [b[0], b[1], 0.0]]
    }

    #[test]
    fn two_guides_that_cross_give_one_point_where_they_meet() {
        // A line along x and one along y, crossing at (5, 0).
        let found = crossings(
            &[seg([0.0, 0.0], [10.0, 0.0]), seg([5.0, -5.0], [5.0, 5.0])],
            1.0,
        );
        assert_eq!(found, vec![[5.0, 0.0]]);
    }

    #[test]
    fn a_grid_of_three_by_three_gives_nine_crossings() {
        // Lines at x = 0, 4, 8 and y = 0, 3, 6, each 12 long; every x line meets every y line.
        let mut pieces = Vec::new();
        for x in [0.0, 4.0, 8.0] {
            pieces.push(seg([x, -3.0], [x, 9.0]));
        }
        for y in [0.0, 3.0, 6.0] {
            pieces.push(seg([-2.0, y], [10.0, y]));
        }
        let found = crossings(&pieces, 1.0);
        assert_eq!(found.len(), 9, "{found:?}");
        assert!(found.contains(&[4.0, 3.0]));
    }

    #[test]
    fn parallel_guides_meet_nowhere() {
        let found = crossings(
            &[seg([0.0, 0.0], [10.0, 0.0]), seg([0.0, 2.0], [10.0, 2.0])],
            1.0,
        );
        assert!(found.is_empty());
    }

    #[test]
    fn a_crossing_past_the_end_of_a_guide_is_not_a_crossing() {
        // The y line starts at y = 1 and stops short of the x line at y = 0 by 1 unit.
        let found = crossings(
            &[seg([0.0, 0.0], [10.0, 0.0]), seg([5.0, 1.0], [5.0, 4.0])],
            1.0,
        );
        assert!(found.is_empty());
    }

    #[test]
    fn a_corner_where_two_guides_end_counts_once() {
        // Two guides that meet at (10, 0) end to end: one crossing, at their shared end.
        let found = crossings(
            &[seg([0.0, 0.0], [10.0, 0.0]), seg([10.0, 0.0], [10.0, 5.0])],
            1.0,
        );
        assert_eq!(found, vec![[10.0, 0.0]]);
    }

    #[test]
    fn near_duplicates_within_the_tolerance_are_one_crossing() {
        // Two near-equal lines both cross the horizontal one 0.4 apart: one crossing, not two.
        let found = crossings(
            &[
                seg([0.0, 0.0], [10.0, 0.0]),
                seg([5.0, -5.0], [5.0, 5.0]),
                seg([5.4, -5.0], [5.4, 5.0]),
            ],
            1.0,
        );
        assert_eq!(found.len(), 1, "{found:?}");
    }
}
