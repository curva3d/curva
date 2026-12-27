//! Edits of a closed outline in plan, as a room's or a slab's: moving one corner, or moving one
//! side parallel to itself, with its two neighbours following their own lines. These are points
//! only; the caller writes the outline.

use curva_kernel::Point;

/// Where the line through `a0`, `a1` meets the line through `b0`, `b1`, in plan. None when they are
/// parallel.
fn meet(a0: [f64; 2], a1: [f64; 2], b0: [f64; 2], b1: [f64; 2]) -> Option<[f64; 2]> {
    let r = [a1[0] - a0[0], a1[1] - a0[1]];
    let s = [b1[0] - b0[0], b1[1] - b0[1]];
    let denom = r[0] * s[1] - r[1] * s[0];
    if denom.abs() < 1e-12 {
        return None;
    }
    let qp = [b0[0] - a0[0], b0[1] - a0[1]];
    let t = (qp[0] * s[1] - qp[1] * s[0]) / denom;
    Some([a0[0] + t * r[0], a0[1] + t * r[1]])
}

fn flat(p: Point) -> [f64; 2] {
    [p[0], p[1]]
}

/// The outline with one corner moved to `to`, keeping its height.
#[must_use]
pub fn move_corner(outline: &[Point], corner: usize, to: Point) -> Vec<Point> {
    let mut moved = outline.to_vec();
    if let Some(p) = moved.get_mut(corner) {
        *p = [to[0], to[1], p[2]];
    }
    moved
}

/// The middle of a side, joining its corner to the next: the grip at the middle of an edge.
#[must_use]
pub fn side_middle(outline: &[Point], side: usize) -> Option<Point> {
    let n = outline.len();
    let (a, b) = (*outline.get(side)?, outline[(side + 1) % n]);
    Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]])
}

/// The outline with one side moved by `delta` in plan, parallel to itself. Its two corners slide
/// along the neighbouring sides' own lines to where those lines meet the moved side. None when the
/// outline has fewer than three corners, or a neighbour is parallel to the side and no corner meets.
#[must_use]
pub fn move_side(outline: &[Point], side: usize, delta: [f64; 2]) -> Option<Vec<Point>> {
    let n = outline.len();
    if n < 3 || side >= n {
        return None;
    }
    let (i, j) = (side, (side + 1) % n);
    let p = [
        flat(outline[i])[0] + delta[0],
        flat(outline[i])[1] + delta[1],
    ];
    let q = [
        flat(outline[j])[0] + delta[0],
        flat(outline[j])[1] + delta[1],
    ];
    let before = flat(outline[(i + n - 1) % n]);
    let after = flat(outline[(j + 1) % n]);
    let new_i = meet(before, flat(outline[i]), p, q)?;
    let new_j = meet(p, q, flat(outline[j]), after)?;
    let mut moved = outline.to_vec();
    moved[i] = [new_i[0], new_i[1], outline[i][2]];
    moved[j] = [new_j[0], new_j[1], outline[j][2]];
    Some(moved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::spaces::area;

    fn scaled(points: &[Point], by: f64) -> Vec<Point> {
        points
            .iter()
            .map(|p| [p[0] * by, p[1] * by, p[2]])
            .collect()
    }

    fn rectangle() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 3.0, 0.0],
            [0.0, 3.0, 0.0],
        ]
    }

    fn l_shape() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 2.0, 0.0],
            [2.0, 2.0, 0.0],
            [2.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
        ]
    }

    /// A rectangle's bottom side moved down a metre: its two sides lengthen to meet it, so the room
    /// is 4 m by 4 m, 16 m² in place of 12 m².
    #[test]
    fn a_side_of_a_rectangle_moves_parallel_and_the_room_grows() {
        let moved = move_side(&rectangle(), 0, [0.0, -1.0]).expect("the side moves");
        assert_eq!(moved[0], [0.0, -1.0, 0.0]);
        assert_eq!(moved[1], [4.0, -1.0, 0.0]);
        assert!((area(&moved) - 16.0).abs() < 1e-9);
    }

    /// In an L, moving the right side out a metre widens the lower arm only: 14 m² in place of 12.
    #[test]
    fn a_side_of_an_l_moves_and_its_neighbours_follow_their_lines() {
        let moved = move_side(&l_shape(), 1, [1.0, 0.0]).expect("the side moves");
        assert_eq!(moved[1], [5.0, 0.0, 0.0]);
        assert_eq!(moved[2], [5.0, 2.0, 0.0]);
        assert!((area(&moved) - 14.0).abs() < 1e-9);
    }

    /// The same moves in a millimetre model: the outline is scaled by a thousand, and the area by a
    /// million, with no change to the moves' geometry.
    #[test]
    fn a_side_move_in_a_millimetre_model_is_the_metre_move_scaled() {
        let mm = scaled(&rectangle(), 1000.0);
        let moved = move_side(&mm, 0, [0.0, -1000.0]).expect("the side moves");
        assert!((area(&moved) - 16.0e6).abs() < 1e-3);
        let l = scaled(&l_shape(), 1000.0);
        let moved_l = move_side(&l, 1, [1000.0, 0.0]).expect("the side moves");
        assert!((area(&moved_l) - 14.0e6).abs() < 1e-3);
    }

    /// Dragging a rectangle's far corner from (4, 3) to (4, 4) changes its area from 12 to 14: the
    /// corner moves alone, and the other corners stay.
    #[test]
    fn a_dragged_corner_changes_the_room_area() {
        let before = area(&rectangle());
        let moved = move_corner(&rectangle(), 2, [4.0, 4.0, 0.0]);
        assert_eq!(moved[2], [4.0, 4.0, 0.0]);
        assert_eq!(moved[0], [0.0, 0.0, 0.0]);
        assert!((before - 12.0).abs() < 1e-9);
        assert!((area(&moved) - 14.0).abs() < 1e-9);
    }

    /// The middle of a side is the grip the edge handle sits on.
    #[test]
    fn a_side_middle_is_halfway_along_its_side() {
        assert_eq!(side_middle(&rectangle(), 0), Some([2.0, 0.0, 0.0]));
    }
}
