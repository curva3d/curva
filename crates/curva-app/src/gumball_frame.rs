//! The gumball's frame, as `GumballAlignment` sets it. The construction plane is the default. An
//! object's own frame, when aligned to Object: a wall, beam, stair, railing or curtain wall takes
//! X along its path at the segment nearest the gumball, Z up; a door or window takes X along its
//! wall; a block takes its placement; a flat curve takes its plane with X along its longest
//! straight edge, and a line takes X along itself; any other path takes X along its longest side,
//! and anything else its turn. A single picked face takes its normal as Z. Several objects, and
//! anything without a frame of its own, take the construction plane. World takes the world axes.

use crate::*;
use curva_document::GumballAlignment;
use curva_document::annotation::Annotation;
use curva_kernel::Curve;

/// The world's axes, as the gumball draws them when aligned to World.
pub(crate) const WORLD: [Point; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
const UP: Point = [0.0, 0.0, 1.0];

fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: Point) -> Option<Point> {
    let length = dot(v, v).sqrt();
    (length > 1e-9).then(|| v.map(|c| c / length))
}

/// A frame whose X runs along `x`, with `z` on its Z side: Y is `z` crossed with X, and Z is X
/// crossed with Y. Exact when `x` lies across `z`, as a wall's path does across up.
pub(crate) fn frame_from(x: Point, z: Point) -> Option<[Point; 3]> {
    let x = unit(x)?;
    let y = unit(cross(z, x))?;
    Some([x, y, cross(x, y)])
}

/// The consecutive segments of a path; with `closed`, also the one back to its first point, when
/// the path does not already end there. A wall's path is open, a room's or slab's closed.
fn segments(path: &[Point], closed: bool) -> Vec<(Point, Point)> {
    let mut found: Vec<(Point, Point)> = path.windows(2).map(|pair| (pair[0], pair[1])).collect();
    if let (true, Some(&first), Some(&last)) = (
        closed && path.len() > 2 && path.first() != path.last(),
        path.first(),
        path.last(),
    ) {
        found.push((last, first));
    }
    found
}

/// The frame of the path segment nearest `near`: X along it, Z up.
pub(crate) fn nearest_segment_frame(path: &[Point], near: Point) -> Option<[Point; 3]> {
    let mut best: Option<(f64, Point)> = None;
    for (a, b) in segments(path, false) {
        let d = sub(b, a);
        let length_sq = dot(d, d);
        if length_sq < 1e-18 {
            continue;
        }
        let t = (dot(sub(near, a), d) / length_sq).clamp(0.0, 1.0);
        let at: Point = std::array::from_fn(|i| a[i] + d[i] * t);
        let gap = dot(sub(at, near), sub(at, near));
        if best.is_none_or(|(so_far, _)| gap < so_far) {
            best = Some((gap, d));
        }
    }
    frame_from(best?.1, UP)
}

/// The frame of the path's longest side: X along it, Z up.
pub(crate) fn longest_side_frame(path: &[Point]) -> Option<[Point; 3]> {
    let (_, along) = segments(path, true)
        .into_iter()
        .map(|(a, b)| (dot(sub(b, a), sub(b, a)), sub(b, a)))
        .max_by(|x, y| x.0.total_cmp(&y.0))?;
    frame_from(along, UP)
}

/// A turn: the placement's X, taken flat, with Z up.
pub(crate) fn turn_frame(placement: &[[f64; 4]; 4]) -> Option<[Point; 3]> {
    frame_from([placement[0][0], placement[0][1], 0.0], UP)
}

/// A block's own plane: the placement's X, with its Z.
pub(crate) fn placement_frame(placement: &[[f64; 4]; 4]) -> Option<[Point; 3]> {
    let x = [placement[0][0], placement[0][1], placement[0][2]];
    let z = [placement[2][0], placement[2][1], placement[2][2]];
    frame_from(x, z)
}

/// A flat set of points' plane, with X along its longest side. `None` when they are not flat.
pub(crate) fn flat_frame(points: &[Point]) -> Option<[Point; 3]> {
    let mut newell = [0.0; 3];
    let closed: Vec<(Point, Point)> = segments(points, true);
    for (a, b) in &closed {
        newell[0] += (a[1] - b[1]) * (a[2] + b[2]);
        newell[1] += (a[2] - b[2]) * (a[0] + b[0]);
        newell[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let normal = unit(newell)?;
    let origin = *points.first()?;
    let size = points
        .iter()
        .map(|p| dot(sub(*p, origin), sub(*p, origin)).sqrt())
        .fold(0.0, f64::max);
    let flat = points
        .iter()
        .all(|p| dot(sub(*p, origin), normal).abs() <= 1e-6 * (1.0 + size));
    if !flat {
        return None;
    }
    let (_, along) = closed
        .iter()
        .map(|(a, b)| (dot(sub(*b, *a), sub(*b, *a)), sub(*b, *a)))
        .max_by(|x, y| x.0.total_cmp(&y.0))?;
    frame_from(along, normal)
}

/// A line's frame: X along it, Z up. A curve whose sample points lie on its chord is a line.
fn line_frame(points: &[Point]) -> Option<[Point; 3]> {
    let (first, last) = (*points.first()?, *points.last()?);
    let chord = sub(last, first);
    let length = dot(chord, chord).sqrt();
    if length < 1e-9 {
        return None;
    }
    let straight = points.iter().all(|p| {
        let offset = sub(*p, first);
        let across = cross(offset, chord);
        dot(across, across).sqrt() / length <= 1e-6 * (1.0 + length)
    });
    straight.then(|| frame_from(chord, UP)).flatten()
}

/// A curve's frame: a line's, or else its plane's, with X along its longest straight edge.
pub(crate) fn curve_frame(curve: &Curve) -> Option<[Point; 3]> {
    let points = curve.divided(32).ok()?;
    line_frame(&points).or_else(|| flat_frame(&points))
}

/// The low and high offsets from `centre` along each of `axes`, of all `points`: the box the
/// scale squares sit on, in the frame. `None` for no points.
pub(crate) fn offsets(
    points: impl IntoIterator<Item = Point>,
    centre: Point,
    axes: &[Point; 3],
) -> Option<(Point, Point)> {
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    let mut any = false;
    for point in points {
        any = true;
        for (i, axis) in axes.iter().enumerate() {
            let offset = dot(sub(point, centre), *axis);
            low[i] = low[i].min(offset);
            high[i] = high[i].max(offset);
        }
    }
    any.then_some((low, high))
}

/// The eight corners of a world box, for its offsets in a frame.
pub(crate) fn box_corners(low: Point, high: Point) -> [Point; 8] {
    std::array::from_fn(|k| {
        std::array::from_fn(|i| if (k & (1 << i)) == 0 { low[i] } else { high[i] })
    })
}

/// Whether an OPO type is one whose frame runs along its path: walls (`IfcWall`), beams
/// (`IfcBeam`), curtain walls (`IfcCurtainWall`), stair flights and straight, L-shaped or walkline
/// stairs (`stair-…`), and railings (`railing…`).
fn runs_along_path(opo_type: &str) -> bool {
    matches!(opo_type, "IfcWall" | "IfcBeam" | "IfcCurtainWall")
        || opo_type.starts_with("stair")
        || opo_type.starts_with("railing")
}

/// A note's frame: its X and Y directions on its plane, its Z their cross product. `None` for the
/// other annotations, which the gumball leaves to the construction plane.
fn text_frame(annotation: &Annotation) -> Option<[Point; 3]> {
    let Annotation::Text(text) = annotation else {
        return None;
    };
    frame_from(text.x, cross(text.x, text.y))
}

impl Curva {
    /// The frame the gumball follows for `selection` (or its picked parts), centred at `centre`,
    /// as the document's alignment sets it.
    pub(crate) fn gumball_axes(&self, selection: &[u64], centre: Point) -> [Point; 3] {
        let plane = self.panes[self.active].plane;
        let plane_frame = || [plane.x, plane.y, cross(plane.x, plane.y)];
        match GumballAlignment::read(&self.doc) {
            GumballAlignment::World => WORLD,
            GumballAlignment::CPlane => plane_frame(),
            GumballAlignment::Object => self
                .object_frame(selection, centre)
                .unwrap_or_else(plane_frame),
        }
    }

    /// The object frame of the one object picked, or of the one face picked; `None` otherwise.
    fn object_frame(&self, selection: &[u64], centre: Point) -> Option<[Point; 3]> {
        if self.doc.has_picked_parts() {
            let faces = self.doc.face_selection();
            let [(id, face)] = faces.as_slice() else {
                return None;
            };
            let Shape::Body(body) = &self.doc.state().object(*id)?.shape else {
                return None;
            };
            let normal = body.face_normal_near(*face, centre).ok()?;
            // Any X across the normal: the face's own edges would do, but the normal is what
            // moves it, so X only has to be perpendicular to it.
            let x = unit(cross(WORLD[1], normal)).or_else(|| unit(cross(WORLD[0], normal)))?;
            return frame_from(x, normal);
        }
        let [id] = selection else {
            return None;
        };
        self.object_shape_frame(*id, centre)
    }

    fn object_shape_frame(&self, id: u64, centre: Point) -> Option<[Point; 3]> {
        let state = self.doc.state();
        let object = state.object(id)?;
        match &object.shape {
            Shape::Opo(opo) => {
                if let Some(host) = opo.host {
                    let Shape::Opo(wall) = &state.object(host.wall)?.shape else {
                        return None;
                    };
                    return nearest_segment_frame(
                        wall.inputs.get(curva_document::opo::PATH)?,
                        centre,
                    );
                }
                // A column (`IfcColumn`) stands on its own turn, whatever its outline.
                if opo.opo_type == "IfcColumn" {
                    return turn_frame(&opo.placement);
                }
                match opo.inputs.get(curva_document::opo::PATH) {
                    Some(path) if runs_along_path(&opo.opo_type) => {
                        nearest_segment_frame(path, centre)
                    }
                    Some(path) => longest_side_frame(path),
                    None => turn_frame(&opo.placement),
                }
            }
            Shape::Instance(instance) => placement_frame(&instance.placement),
            Shape::Curve(curve) => curve_frame(curve),
            Shape::Annotation(annotation) => text_frame(annotation),
            Shape::Body(_) | Shape::Mesh(_) | Shape::SubD(_) => None,
        }
    }

    /// The offsets from `centre` along `axes` of the selection's own box: measured from the points
    /// its objects are drawn with, so a turned wall's box is its own. A selection with no drawn
    /// points falls back to the corners of its world box.
    pub(crate) fn selection_box(
        &self,
        selection: &[u64],
        centre: Point,
        axes: &[Point; 3],
    ) -> Option<(Point, Point)> {
        let points: Vec<Point> = self
            .outlines
            .objects
            .iter()
            .filter(|(id, _)| selection.contains(id))
            .flat_map(|(_, points)| points.iter().copied())
            .collect();
        if !points.is_empty() {
            return offsets(points, centre, axes);
        }
        let (low, high) = self.outlines.bounds_of(selection)?;
        offsets(box_corners(low, high), centre, axes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_frame_runs_along_the_path_segment_nearest_the_gumball() {
        let path = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]];
        // Near the second segment, which runs along Y.
        let frame = nearest_segment_frame(&path, [10.0, 5.0, 0.0]).unwrap();
        assert!(
            dot(frame[0], [0.0, 1.0, 0.0]).abs() > 1.0 - 1e-9,
            "{frame:?}"
        );
        assert!(dot(frame[2], UP) > 1.0 - 1e-9, "Z is up");
    }

    #[test]
    fn a_block_takes_its_placement_and_a_turn_takes_its_angle() {
        let quarter = [
            [0.0, 1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let frame = turn_frame(&quarter).unwrap();
        assert!(dot(frame[0], [0.0, 1.0, 0.0]) > 1.0 - 1e-9, "{frame:?}");
        let block = placement_frame(&quarter).unwrap();
        assert!(dot(block[0], [0.0, 1.0, 0.0]) > 1.0 - 1e-9, "{block:?}");
    }

    #[test]
    fn a_flat_square_takes_its_plane_with_x_on_a_side_and_z_its_normal() {
        let square = [[0.0; 3], [4.0, 0.0, 0.0], [4.0, 3.0, 0.0], [0.0, 3.0, 0.0]];
        let frame = flat_frame(&square).unwrap();
        assert!(dot(frame[2], UP) > 1.0 - 1e-9, "{frame:?}");
        // The longest side is 4 long, along X.
        assert!(
            dot(frame[0], [1.0, 0.0, 0.0]).abs() > 1.0 - 1e-9,
            "{frame:?}"
        );
        let bent = [[0.0; 3], [4.0, 0.0, 0.0], [4.0, 3.0, 2.0]];
        assert!(flat_frame(&bent).is_some(), "three points are always flat");
        let warped = [[0.0; 3], [4.0, 0.0, 0.0], [4.0, 3.0, 0.0], [0.0, 3.0, 2.0]];
        assert!(flat_frame(&warped).is_none(), "a warped quad is not flat");
    }

    #[test]
    fn the_type_names_of_walls_stairs_railings_and_beams_run_along_their_path() {
        for name in [
            "IfcWall",
            "IfcBeam",
            "IfcCurtainWall",
            "stair-straight",
            "stair-flight",
            "railing-guard",
        ] {
            assert!(runs_along_path(name), "{name}");
        }
        for name in ["IfcSlab", "IfcRoof", "IfcColumn", "door-single-swing"] {
            assert!(!runs_along_path(name), "{name}");
        }
    }

    #[test]
    fn offsets_are_measured_in_the_frame() {
        let axes = [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], UP];
        let box_points = box_corners([0.0, 0.0, 0.0], [10.0, 4.0, 2.0]);
        let (low, high) = offsets(box_points, [5.0, 2.0, 1.0], &axes).unwrap();
        assert_eq!(low, [-2.0, -5.0, -1.0]);
        assert_eq!(high, [2.0, 5.0, 1.0]);
    }
}
