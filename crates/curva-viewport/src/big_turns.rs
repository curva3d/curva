//! Silhouettes of big meshes, such as scans, where faces hide nothing (#824). Smaller ones place
//! every turn for drawing (`turns.rs`); a mesh of a million triangles has about a million, so here
//! each turn is four vertex numbers into the mesh's points, which the graphics card holds once
//! and looks up (`gpu/big_turns.rs`).
//!
//! Turns near each other are held in groups, each with a cone its triangles' directions lie in.
//! Where a whole group faces the viewer, or faces away, none of its turns is on the silhouette,
//! so the processor leaves it out of the frame: most of the mesh. (Cones of normals: Sander et
//! al., "Silhouette clipping", SIGGRAPH 2000.)

use std::sync::Arc;

use curva_kernel::Point;
use rayon::prelude::*;

use crate::turns::{cross, dot, minus, unit};

/// Two triangles of a big mesh meeting at less than this angle's cosine are a turn: about a
/// four-hundredth of a degree. Finely divided, a curved surface bends too little between
/// neighbours for the smaller meshes' limit, which would leave gaps in its silhouette.
const BENT: f64 = 1.0 - 1e-9;

/// Turns in one group.
const GROUP: usize = 256;

/// Groups left out between two drawn ones are drawn too when there are at most this many, as a
/// few more turns cost the graphics card less than another draw.
const BRIDGED: usize = 2;

/// Neighbouring turns, and what tells whether any of them may be on the silhouette.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Group {
    /// A ball round their triangles, measured from [`BigTurns::middle`].
    centre: Point,
    radius: f64,
    /// The middle of their triangles' directions, and the cosine of the widest angle from it.
    axis: Point,
    spread: f64,
}

/// A turn while its group is made: its four vertex numbers and its triangles' directions.
type Found = ([u32; 4], [Point; 2]);

/// A big mesh's turns.
#[derive(Debug, PartialEq)]
pub struct BigTurns {
    /// What `points` are measured from, so they keep their precision far from the origin.
    pub(crate) middle: Point,
    /// The mesh's vertices.
    pub(crate) points: Vec<[f32; 3]>,
    /// For each turn, the vertex numbers of the shared line's two ends and of each triangle's
    /// far corner, group after group of [`GROUP`].
    pub(crate) turns: Vec<[u32; 4]>,
    groups: Vec<Group>,
}

/// A big mesh's turns as a view draws them.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedBigTurns {
    /// The turns, shared with the cache of what each object drew as.
    pub(crate) turns: Arc<BigTurns>,
    /// Where their middle is, measured from the scene's origin.
    pub(crate) offset: [f32; 3],
    /// The object's colour when not selected.
    pub(crate) colour: [f32; 3],
    /// The object's number in [`crate::SceneParts::objects`].
    pub(crate) object: u32,
}

impl BigTurns {
    /// The turns of `triangles` between `points`, from their `sides` sorted by vertex numbers
    /// ([`crate::turns::sorted_sides`]).
    pub(crate) fn of(
        points: &[Point],
        triangles: &[[u32; 3]],
        sides: &[(u64, u32, u8)],
    ) -> Option<Self> {
        let (low, high) = bounds(points.iter().copied())?;
        let middle = between(low, high);
        let normal = |t: u32| {
            let [a, b, c] = triangles[t as usize].map(|v| points[v as usize]);
            unit(cross(minus(b, a), minus(c, a)))
        };
        let corner = |t: u32, k: u8| triangles[t as usize][usize::from(k % 3)];
        // Each turn with both triangles' directions, the second as if wound like the first, so
        // they tell its facing whichever way the mesh's faces are wound.
        let mut found: Vec<Found> = sides
            .par_chunk_by(|a, b| a.0 == b.0)
            .filter_map(|run| {
                let [(_, one, k), (_, other, j)] = *run else {
                    return None;
                };
                let same_way = corner(one, k) == corner(other, j);
                let flip = if same_way { -1.0 } else { 1.0 };
                let normals = [normal(one), normal(other).map(|v| v * flip)];
                (dot(normals[0], normals[1]) < BENT).then(|| {
                    let (a, b) = (corner(one, k), corner(one, k + 1));
                    let turn = [a, b, corner(one, k + 2), corner(other, j + 2)];
                    (turn, normals)
                })
            })
            .collect();
        gather(&mut found, points);
        let groups = found
            .par_chunks(GROUP)
            .map(|turns| Group::of(turns, points, middle))
            .collect();
        Some(Self {
            middle,
            points: points
                .par_iter()
                .map(|p| crate::narrow_from(*p, middle))
                .collect(),
            turns: found.into_iter().map(|(turn, _)| turn).collect(),
            groups,
        })
    }

    /// The runs of turns that may be on the silhouette seen from `eye`, the viewer measured from
    /// the middle and 1, or for a parallel view the direction to it and 0.
    pub(crate) fn runs(&self, eye: [f64; 4]) -> Vec<std::ops::Range<u32>> {
        let mut runs: Vec<std::ops::Range<u32>> = Vec::new();
        for (index, group) in self.groups.iter().enumerate() {
            if !group.may_turn(eye) {
                continue;
            }
            let start = (index * GROUP) as u32;
            let end = ((index + 1) * GROUP).min(self.turns.len()) as u32;
            match runs.last_mut() {
                Some(last) if start - last.end <= (BRIDGED * GROUP) as u32 => last.end = end,
                _ => runs.push(start..end),
            }
        }
        runs
    }
}

impl Group {
    fn of(turns: &[Found], points: &[Point], middle: Point) -> Self {
        let corners = || {
            let all = turns.iter().flat_map(|(turn, _)| turn);
            all.map(|&v| minus(points[v as usize], middle))
        };
        let (low, high) = bounds(corners()).unwrap_or_default();
        let centre = between(low, high);
        let away = corners().map(|p| minus(p, centre));
        let normals = || turns.iter().flat_map(|(_, normals)| normals);
        let axis = unit(normals().fold([0.0; 3], |sum: Point, n| {
            std::array::from_fn(|k| sum[k] + n[k])
        }));
        Self {
            centre,
            radius: away.map(|p| dot(p, p).sqrt()).fold(0.0, f64::max),
            axis,
            spread: normals().map(|n| dot(axis, *n)).fold(1.0, f64::min),
        }
    }

    /// Whether some of its triangles may face `eye` ([`BigTurns::runs`]) and others not.
    fn may_turn(&self, [x, y, z, w]: [f64; 4]) -> bool {
        // Directions a right angle from their middle, or more, always may.
        if self.spread <= 0.0 {
            return true;
        }
        let to_eye = minus([x, y, z], self.centre.map(|v| v * w));
        let (along, length) = (dot(self.axis, to_eye).abs(), dot(to_eye, to_eye).sqrt());
        let across = (length * length - along * along).max(0.0).sqrt();
        let sine = (1.0 - self.spread * self.spread).max(0.0).sqrt();
        // The least any of its directions leans to the viewer, or away, from its centre; anywhere
        // else in the ball that changes by up to its radius. A little to spare for the graphics
        // card's rounding.
        along * self.spread - across * sine <= self.radius * w + 1e-4 * length
    }
}

/// The turns of every big mesh in `outlines`, numbered by `numbers` and measured from `origin`.
pub(crate) fn big_turns_of(
    outlines: &crate::Outlines,
    numbers: &std::collections::HashMap<u64, u32>,
    origin: Point,
) -> Vec<PlacedBigTurns> {
    let placed = |faces: &crate::outlines::Faces| {
        let turns = Arc::clone(faces.big_turns.as_ref()?);
        Some(PlacedBigTurns {
            offset: crate::narrow_from(turns.middle, origin),
            turns,
            colour: outlines.line_colour(faces),
            object: numbers.get(&faces.id).copied().unwrap_or(crate::NO_OBJECT),
        })
    };
    outlines.faces.iter().filter_map(placed).collect()
}

/// The lowest and highest coordinates of `points`.
fn bounds(mut points: impl Iterator<Item = Point>) -> Option<(Point, Point)> {
    let first = points.next()?;
    Some(points.fold((first, first), |(low, high), p| {
        (
            std::array::from_fn(|k| low[k].min(p[k])),
            std::array::from_fn(|k| high[k].max(p[k])),
        )
    }))
}

fn between(low: Point, high: Point) -> Point {
    std::array::from_fn(|k| f64::midpoint(low[k], high[k]))
}

/// Puts `turns` in an order where each [`GROUP`] of them lies close together: halved across the
/// longest side of the box round them, a whole number of groups each side, and again.
fn gather(turns: &mut [Found], points: &[Point]) {
    if turns.len() <= GROUP {
        return;
    }
    let place = |found: &Found| points[found.0[0] as usize];
    let Some((low, high)) = bounds(turns.iter().map(place)) else {
        return;
    };
    let size = minus(high, low);
    let axis = (0..3)
        .max_by(|&a, &b| size[a].total_cmp(&size[b]))
        .unwrap_or(0);
    let half = turns.len().div_ceil(GROUP) / 2 * GROUP;
    turns.select_nth_unstable_by(half, |a, b| place(a)[axis].total_cmp(&place(b)[axis]));
    let (before, after) = turns.split_at_mut(half);
    rayon::join(|| gather(before, points), || gather(after, points));
}

/// The viewer of the view `matrix` (its columns), measured as the matrix's points are: its place
/// and 1, or for a parallel view the direction to it, a unit long, and 0. It is the one point the
/// view puts nowhere on the screen: where the rows for across, up and perspective are all 0.
pub(crate) fn eye_of(matrix: &[[f32; 4]; 4]) -> [f64; 4] {
    let rows = [0, 1, 3].map(|r| [0, 1, 2, 3].map(|c: usize| f64::from(matrix[c][r])));
    let without = |c: usize| {
        let [a, b, d] = rows.map(|row| {
            let mut rest = (0..4).filter(|&k| k != c).map(|k| row[k]);
            std::array::from_fn(|_| rest.next().unwrap_or(0.0))
        });
        dot(a, cross(b, d))
    };
    let [x, y, z, w] = [without(0), -without(1), without(2), -without(3)];
    let length = dot([x, y, z], [x, y, z]).sqrt();
    if w.abs() > 1e-12 * length {
        [x / w, y / w, z / w, 1.0]
    } else {
        [x / length, y / length, z / length, 0.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ring of 210,000 triangles, big enough for these turns, and its turns.
    fn ring() -> BigTurns {
        let frame = curva_mesh::Frame::world();
        let mesh = curva_mesh::Mesh::mesh_torus(&frame, 10.0, 3.0, (300, 350));
        let drawn = crate::meshes::shared_body_mesh(&mesh).0;
        let (.., big) = crate::turns::mesh_silhouette(&mesh, &drawn.triangles);
        big.expect("a big mesh has big turns")
    }

    fn view(parallel: bool) -> [[f32; 4]; 4] {
        let mut camera = if parallel {
            crate::StandardView::Top.camera()
        } else {
            crate::StandardView::Perspective.camera()
        };
        camera.frame([-13.0, -13.0, -3.0], [13.0, 13.0, 3.0]);
        camera.matrix(1.0)
    }

    /// Whether the two triangles of `turn` face `eye` differently.
    fn turns_away(big: &BigTurns, turn: [u32; 4], [x, y, z, w]: [f64; 4]) -> bool {
        let [a, b, c, d] = turn.map(|v| big.points[v as usize].map(f64::from));
        let to_eye = minus([x, y, z], a.map(|v| v * w));
        let side = |far| dot(cross(minus(b, a), minus(far, a)), to_eye);
        side(c) * side(d) > 0.0
    }

    /// No turn on the silhouette is ever left out, in parallel and perspective views, and most
    /// of the rest are.
    #[test]
    fn every_turn_on_the_silhouette_is_in_a_run_and_most_others_are_not() {
        let big = ring();
        for parallel in [true, false] {
            let eye = eye_of(&view(parallel));
            assert_eq!(eye[3], f64::from(u8::from(!parallel)));
            let runs = big.runs(eye);
            let drawn: u32 = runs.iter().map(|run| run.end - run.start).sum();
            assert!(
                (drawn as usize) < big.turns.len() / 3,
                "{drawn} of {}",
                big.turns.len()
            );
            let mut on = 0;
            for (index, turn) in big.turns.iter().enumerate() {
                if turns_away(&big, *turn, eye) {
                    on += 1;
                    let index = index as u32;
                    assert!(runs.iter().any(|run| run.contains(&index)), "{index}");
                }
            }
            assert!(on > 500, "the ring has a silhouette: {on}");
        }
    }
}
