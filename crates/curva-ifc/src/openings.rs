//! Openings cut into a rectangular extrusion, such as a wall: an opening's box, in the wall's own
//! frame, is taken out, which leaves up to six boxes around it. Each box is a closed mesh with its
//! faces out, so the wall stays one closed solid per piece.

use crate::model::Frame;

/// Points and triangles of indices into them, counted from 0.
pub(crate) type Mesh = (Vec<[f64; 3]>, Vec<[u32; 3]>);

/// Smallest side a piece may have, in model units: thinner slivers are not kept.
const SLIVER: f64 = 1e-6;

/// An axis-aligned box in some frame: its lowest and highest corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Block {
    pub(crate) lo: [f64; 3],
    pub(crate) hi: [f64; 3],
}

/// The point `p`, given in the root frame, as it is in `frame`.
pub(crate) fn to_local(frame: &Frame, p: [f64; 3]) -> [f64; 3] {
    let d = [
        p[0] - frame.origin[0],
        p[1] - frame.origin[1],
        p[2] - frame.origin[2],
    ];
    let dot = |a: [f64; 3]| a[0] * d[0] + a[1] * d[1] + a[2] * d[2];
    [dot(frame.x), dot(frame.y), dot(frame.z)]
}

/// The box an opening takes out, in `frame`, from its points in the root frame. Only an opening
/// whose points are the corners of a box lined up with `frame` can be cut.
pub(crate) fn box_in(frame: &Frame, points: &[[f64; 3]]) -> Result<Block, String> {
    if points.is_empty() {
        return Err("an opening has no body".to_owned());
    }
    let local: Vec<[f64; 3]> = points.iter().map(|p| to_local(frame, *p)).collect();
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in &local {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let tol = 1e-6 * (1.0 + (0..3).map(|i| hi[i] - lo[i]).fold(0.0_f64, f64::max));
    let corner = local
        .iter()
        .all(|p| (0..3).all(|i| (p[i] - lo[i]).abs() <= tol || (p[i] - hi[i]).abs() <= tol));
    if !corner {
        return Err("an opening not lined up with its wall is not cut yet".to_owned());
    }
    Ok(Block { lo, hi })
}

/// What is left of `whole` once each of `holes` is taken out.
pub(crate) fn subtract(whole: Block, holes: &[Block]) -> Vec<Block> {
    let mut pieces = vec![whole];
    for hole in holes {
        pieces = pieces.iter().flat_map(|p| cut_one(*p, *hole)).collect();
    }
    pieces
}

/// `p` without `h`: the parts beside, below and above the overlap, each a box.
fn cut_one(p: Block, h: Block) -> Vec<Block> {
    let lo = [0, 1, 2].map(|i| p.lo[i].max(h.lo[i]));
    let hi = [0, 1, 2].map(|i| p.hi[i].min(h.hi[i]));
    if (0..3).any(|i| hi[i] - lo[i] <= SLIVER) {
        return vec![p];
    }
    let block = |lo: [f64; 3], hi: [f64; 3]| Block { lo, hi };
    let candidates = [
        // Beside the opening, along x.
        block(p.lo, [lo[0], p.hi[1], p.hi[2]]),
        block([hi[0], p.lo[1], p.lo[2]], p.hi),
        // Across the opening's width, along y, for its x range.
        block([lo[0], p.lo[1], p.lo[2]], [hi[0], lo[1], p.hi[2]]),
        block([lo[0], hi[1], p.lo[2]], [hi[0], p.hi[1], p.hi[2]]),
        // Below and above it, for its x and y range.
        block([lo[0], lo[1], p.lo[2]], [hi[0], hi[1], lo[2]]),
        block([lo[0], lo[1], hi[2]], [hi[0], hi[1], p.hi[2]]),
    ];
    candidates
        .into_iter()
        .filter(|b| (0..3).all(|i| b.hi[i] - b.lo[i] > SLIVER))
        .collect()
}

/// A box as a closed mesh in `frame`, with its faces out, and its points in the root frame.
pub(crate) fn block_mesh(frame: &Frame, b: Block) -> Mesh {
    let corner = |i: usize| -> [f64; 3] {
        let pick = |axis: usize| {
            if (i >> axis) & 1 == 1 {
                b.hi[axis]
            } else {
                b.lo[axis]
            }
        };
        frame.apply([pick(0), pick(1), pick(2)])
    };
    let points: Vec<[f64; 3]> = (0..8).map(corner).collect();
    let mut triangles = Vec::with_capacity(12);
    for axis in 0..3 {
        for side in [0usize, 1] {
            let (b1, b2) = ((axis + 1) % 3, (axis + 2) % 3);
            // The four corners of this face, in a cycle over the two other axes.
            let at = |u: usize, v: usize| (side << axis) | (u << b1) | (v << b2);
            let mut quad = [at(0, 0), at(1, 0), at(1, 1), at(0, 1)];
            let mut normal = [0.0; 3];
            normal[axis] = if side == 1 { 1.0 } else { -1.0 };
            let (a, u, c) = (points[quad[0]], points[quad[1]], points[quad[2]]);
            let cross = cross(sub(u, a), sub(c, a));
            if dot(cross, normal) < 0.0 {
                quad.reverse();
            }
            let idx = quad.map(|q| q as u32);
            triangles.push([idx[0], idx[1], idx[2]]);
            triangles.push([idx[0], idx[2], idx[3]]);
        }
    }
    (points, triangles)
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The volume a closed mesh encloses, positive when its faces point out.
pub(crate) fn signed_volume(points: &[[f64; 3]], tris: &[[u32; 3]]) -> f64 {
    tris.iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| points[i as usize]);
            a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum::<f64>()
        / 6.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: Block = Block {
        lo: [0.0, 0.0, 0.0],
        hi: [5000.0, 230.0, 3000.0],
    };

    fn volume_of(blocks: &[Block]) -> f64 {
        blocks
            .iter()
            .map(|b| (0..3).map(|i| b.hi[i] - b.lo[i]).product::<f64>())
            .sum()
    }

    #[test]
    fn a_hole_through_a_wall_leaves_pieces_that_add_up_to_the_wall_less_the_hole() {
        let hole = Block {
            lo: [1000.0, -10.0, 0.0],
            hi: [1900.0, 240.0, 2100.0],
        };
        let pieces = subtract(WHOLE, &[hole]);
        // The hole is 900 x 230 x 2100 inside the wall: beside it, and the piece above.
        let expected = 5000.0 * 230.0 * 3000.0 - 900.0 * 230.0 * 2100.0;
        assert!((volume_of(&pieces) - expected).abs() < 1.0, "{pieces:?}");
        assert_eq!(pieces.len(), 3, "{pieces:?}");
    }

    #[test]
    fn a_hole_not_touching_the_wall_leaves_it_whole() {
        let hole = Block {
            lo: [9000.0, 0.0, 0.0],
            hi: [9100.0, 230.0, 100.0],
        };
        assert_eq!(subtract(WHOLE, &[hole]), vec![WHOLE]);
    }

    #[test]
    fn every_piece_is_a_closed_mesh_with_faces_out() {
        let hole = Block {
            lo: [1000.0, 50.0, 500.0],
            hi: [1900.0, 180.0, 2100.0],
        };
        for piece in subtract(WHOLE, &[hole]) {
            let frame = Frame::ROOT;
            let (points, tris) = block_mesh(&frame, piece);
            let volume = signed_volume(&points, &tris);
            let expected: f64 = (0..3).map(|i| piece.hi[i] - piece.lo[i]).product();
            assert!((volume - expected).abs() < 1.0, "{piece:?}: {volume}");
        }
    }

    #[test]
    fn an_opening_lined_up_with_its_wall_gives_its_box_and_one_turned_is_refused() {
        let wall = Frame::ROOT;
        let mut points = Vec::new();
        for &x in &[1.0, 4.0] {
            for &y in &[2.0, 6.0] {
                for &z in &[3.0, 9.0] {
                    points.push([x, y, z]);
                }
            }
        }
        let b = box_in(&wall, &points).expect("a box");
        assert_eq!(b.lo, [1.0, 2.0, 3.0]);
        assert_eq!(b.hi, [4.0, 6.0, 9.0]);
        // The same box with one corner moved off its face is not a box lined up with the wall.
        points[0][0] = 2.0;
        assert!(box_in(&wall, &points).is_err());
    }
}
