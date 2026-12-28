//! Corner cuts of beams (spec `docs/specs/columns-and-beams.md`): where two beams meet at a corner,
//! each beam is cut square to the other, so the mitre closes. A beam's cuts follow its neighbours,
//! so a change to one beam is found by its key and built again (see [`corner_changes`]).

use crate::convert;
use crate::members::{BEAM_TYPE, COLUMN_TYPE, PATH};
pub use curva_document::joints::{Joint, JointRecord, clear_joint, joints_of, set_joint};
use curva_kernel::Point;

#[cfg(test)]
const CUT_NAMES: [&str; 2] = ["start_cut", "end_cut"];
use serde_json::{Map, Value, json};

/// `end_cut` for end 1, with the normal of the plane, which points out of the beam.
pub fn set_cut(values: &mut Map<String, Value>, end: usize, normal: [f64; 3]) {
    let name = if end == 0 { "start_cut" } else { "end_cut" };
    values.insert(name.into(), json!("plane"));
    for (axis, component) in ["x", "y", "z"].into_iter().zip(normal) {
        values.insert(format!("{name}_n{axis}"), json!(component));
    }
}

/// Ends closer than this, in millimetres, meet at one joint.
const JOINT_MM: f64 = 10.0;

/// The side of a cell of the grid of beams, in millimetres.
const CELL_MM: f64 = 1000.0;

/// A corner that turns by less than this, in degrees, is straight: its ends stay square.
const CORNER_TURN: f64 = 20.0;

/// A beam that meets its partner at a flatter angle than this (the sine of the angle) is not stopped.
const STOP_LEAST_SINE: f64 = 0.25;

/// The beams of a document with their paths, in a grid of cells. A beam is listed in every cell
/// that its box, grown by the joint tolerance, covers. So the beams that could meet a point are
/// the ones listed in the point's own cell, and a joint looks at those alone.
pub struct BeamGrid {
    tol: f64,
    cell: f64,
    beams: Vec<(u64, [Point; 2])>,
    cells: std::collections::HashMap<[i64; 3], Vec<usize>>,
    /// Each beam's joint records, by its id, at its start and its end.
    joints: std::collections::HashMap<u64, [Option<JointRecord>; 2]>,
    /// The beams and columns a beam can stop at, with their paths and widths (model units).
    partners: Vec<Partner>,
}

/// A beam or column that another beam can stop at: its id, its path and its width.
#[derive(Clone, Copy)]
struct Partner {
    id: u64,
    path: [Point; 2],
    width: f64,
}

fn cell_of(p: Point, cell: f64) -> [i64; 3] {
    p.map(|x| (x / cell).floor() as i64)
}

impl BeamGrid {
    /// The beams of `doc`, all of them.
    #[must_use]
    pub fn of(doc: &curva_document::Document) -> Self {
        let unit = doc.state().unit.millimetres();
        let tol = JOINT_MM / unit;
        let cell = CELL_MM / unit;
        let beams: Vec<(u64, [Point; 2])> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| {
                let object = doc.opo_object(o.id)?;
                if object.opo_type != BEAM_TYPE {
                    return None;
                }
                // A stored path is in the model's unit, as the grid works; nothing converts it.
                let points = object.inputs.get(PATH)?;
                (points.len() == 2).then(|| (o.id, [points[0], points[1]]))
            })
            .collect();
        let mut cells: std::collections::HashMap<[i64; 3], Vec<usize>> =
            std::collections::HashMap::new();
        for (index, (_, [a, b])) in beams.iter().enumerate() {
            let lo: Point = std::array::from_fn(|k| a[k].min(b[k]) - tol);
            let hi: Point = std::array::from_fn(|k| a[k].max(b[k]) + tol);
            let (lo, hi) = (cell_of(lo, cell), cell_of(hi, cell));
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        cells.entry([x, y, z]).or_default().push(index);
                    }
                }
            }
        }
        let joints = beams
            .iter()
            .map(|(id, _)| {
                let at = doc
                    .opo_object(*id)
                    .map_or([None, None], |o| joints_of(&o.values));
                (*id, at)
            })
            .collect();
        // A beam stops at a beam or a column; the width is stored in metres, as lengths are.
        let partners = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| {
                let object = doc.opo_object(o.id)?;
                if object.opo_type != BEAM_TYPE && object.opo_type != COLUMN_TYPE {
                    return None;
                }
                let points = object.inputs.get(PATH)?;
                let metres = object
                    .values
                    .get("width")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let width = metres * convert::MM / unit;
                (points.len() == 2).then(|| Partner {
                    id: o.id,
                    path: [points[0], points[1]],
                    width,
                })
            })
            .collect();
        Self {
            tol,
            cell,
            beams,
            cells,
            joints,
            partners,
        }
    }

    /// How far each end of a beam with `path` is set back from its centreline by a stop: the end
    /// that stops at a partner's face is pulled in by half the partner's width, along the beam
    /// (more when the beam meets it at a slant). Zero where there is no stop.
    fn setbacks(&self, path: &[Point; 2], joints: &[Option<JointRecord>; 2]) -> [f64; 2] {
        let mut out = [0.0; 2];
        for (end, record) in joints.iter().enumerate() {
            let Some(record) = record else { continue };
            if record.kind != Joint::Stop {
                continue;
            }
            let Some(partner) = self.partners.iter().find(|p| p.id == record.with) else {
                continue;
            };
            if !runs_through(path[end], &partner.path, self.tol) {
                continue;
            }
            let (Some(axis), Some(across)) = (
                normalized(sub(path[1], path[0])),
                normalized(sub(partner.path[1], partner.path[0])),
            ) else {
                continue;
            };
            let sine = length(cross(axis, across));
            if sine < STOP_LEAST_SINE {
                continue;
            }
            out[end] = partner.width / 2.0 / sine;
        }
        out
    }

    /// The beams that could meet `at`, all but `skip`.
    fn near(&self, at: Point, skip: Option<u64>) -> Vec<(u64, [Point; 2])> {
        self.cells
            .get(&cell_of(at, self.cell))
            .into_iter()
            .flatten()
            .map(|&index| self.beams[index])
            .filter(|(id, _)| Some(*id) != skip)
            .collect()
    }
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length(v: Point) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// The direction in which a beam with `path` leaves its `end` (0 or 1), out of the beam.
fn outward(path: &[Point; 2], end: usize) -> Option<Point> {
    let (from, to) = if end == 0 {
        (path[1], path[0])
    } else {
        (path[0], path[1])
    };
    normalized(sub(to, from))
}

/// The unit vector along `v`, or `None` for a zero vector.
fn normalized(v: Point) -> Option<Point> {
    let len = length(v);
    (len > 1e-9).then(|| v.map(|x| x / len))
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The end of a beam with path `a` that lies on the middle of the beam `b`, if one does: the end
/// that stops at `b`'s face. `tol` is the joint tolerance, in model units.
#[must_use]
pub fn stop_end(a: &[Point; 2], b: &[Point; 2], tol: f64) -> Option<usize> {
    (0..2).find(|&end| runs_through(a[end], b, tol))
}

/// The beam's path with each end that stops at a partner's face pulled in to that face. The
/// stored path is not changed; the beam is built on this one. `path` is the beam's own path.
#[must_use]
pub fn stopped_path(grid: &BeamGrid, path: &[Point; 2], values: &Map<String, Value>) -> [Point; 2] {
    let setbacks = grid.setbacks(path, &joints_of(values));
    let mut out = *path;
    for (end, setback) in setbacks.into_iter().enumerate() {
        if let Some(direction) = outward(path, end).filter(|_| setback > 0.0) {
            // Pulled in: the end moves against its outward direction.
            out[end] = sub(path[end], direction.map(|x| x * setback));
        }
    }
    out
}

/// The normal of the mitre between two beams meeting at a corner, from each beam's outward
/// direction there, pointing out of each. A corner that turns by `CORNER_TURN` or less gives `None`.
/// The mitre plane contains the corner's outer line, so its normal is the difference of the two
/// directions (for a right angle, `a - b`), not their sum.
fn mitre(a: Point, b: Point) -> Option<Point> {
    let sum = [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
    if length(sum) < 2.0 * (CORNER_TURN.to_radians() / 2.0).sin() {
        return None;
    }
    let diff = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let len = length(diff);
    (len > 1e-9).then(|| diff.map(|x| x / len))
}

#[cfg(test)]
mod mitre_normal_tests {
    use super::mitre;

    #[test]
    fn a_right_angle_mitre_plane_passes_through_the_outer_corner() {
        // Beam A runs out along +x from the joint, beam B out along -y. The outer corner is at
        // (1, -1) from the joint, so the plane's normal is (1, 1) / √2, perpendicular to it.
        let n = mitre([1.0, 0.0, 0.0], [0.0, -1.0, 0.0]).expect("a right angle");
        let r = std::f64::consts::FRAC_1_SQRT_2;
        assert!((n[0] - r).abs() < 1e-9 && (n[1] - r).abs() < 1e-9, "{n:?}");
    }

    #[test]
    fn a_straight_joint_has_no_mitre() {
        assert!(mitre([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]).is_none());
    }
}

/// Whether `at` lies on the middle of the beam `q`, away from both its ends, within `tol`.
fn runs_through(at: Point, q: &[Point; 2], tol: f64) -> bool {
    let d = sub(q[1], q[0]);
    let len_sq = d.iter().map(|x| x * x).sum::<f64>();
    if len_sq <= 0.0 {
        return false;
    }
    let t = d.iter().zip(sub(at, q[0])).map(|(a, b)| a * b).sum::<f64>() / len_sq;
    if !(0.0..=1.0).contains(&t) {
        return false;
    }
    let foot = [q[0][0] + d[0] * t, q[0][1] + d[1] * t, q[0][2] + d[2] * t];
    length(sub(at, foot)) <= tol && length(sub(at, q[0])) > tol && length(sub(at, q[1])) > tol
}

/// The mitre normal at each end of a beam with `path`, from the beams of `grid` other than `skip`.
/// An end gets one where exactly one other beam's end meets it at a corner that turns by
/// `CORNER_TURN` or more, and no beam runs through the joint; a third end, or a beam through the
/// joint, leaves the end square. Each normal points out of the beam.
fn cuts_in(
    grid: &BeamGrid,
    skip: Option<u64>,
    path: &[Point; 2],
    joints: &[Option<JointRecord>; 2],
) -> [Option<Point>; 2] {
    let mut cuts: [Option<Point>; 2] = [None, None];
    for (end, &at) in path.iter().enumerate() {
        let near = grid.near(at, skip);
        // A joint the user made is a rule: its cut comes from the two beams as they are now.
        if let Some(record) = joints[end] {
            cuts[end] = joint_cut(path, end, &near, grid.tol, record);
            continue;
        }
        if near.iter().any(|(_, q)| runs_through(at, q, grid.tol)) {
            continue;
        }
        let mut meeting = Vec::new();
        for (_, q) in &near {
            for (k, &point) in q.iter().enumerate() {
                if length(sub(point, at)) <= grid.tol {
                    meeting.push((k, *q));
                }
            }
        }
        if meeting.len() != 1 {
            continue;
        }
        let (partner_end, theirs) = meeting[0];
        if let (Some(own), Some(other)) = (outward(path, end), outward(&theirs, partner_end)) {
            cuts[end] = mitre(own, other);
        }
    }
    cuts
}

/// The mitre normal at each end of a beam with `path`, from the other beams of `doc` (all but
/// `id`). See [`cuts_in`].
#[must_use]
pub fn corner_cuts(
    doc: &curva_document::Document,
    id: Option<u64>,
    path: &[Point; 2],
) -> [Option<Point>; 2] {
    let joints = id
        .and_then(|i| doc.opo_object(i))
        .map_or([None, None], |o| joints_of(&o.values));
    cuts_in(&BeamGrid::of(doc), id, path, &joints)
}

/// The values a beam is built with, given the grid of beams: its own values, and the mitre at each
/// end that has one and no cut of its own. A cut set on the beam stays as it is.
#[must_use]
pub fn with_cuts(
    grid: &BeamGrid,
    id: Option<u64>,
    path: &[Point; 2],
    values: &Map<String, Value>,
) -> Map<String, Value> {
    apply_cuts(values, cuts_in(grid, id, path, &joints_of(values)))
}

/// `values` with the mitre `cuts` written in at each end that has one and no cut of its own.
fn apply_cuts(values: &Map<String, Value>, cuts: [Option<Point>; 2]) -> Map<String, Value> {
    let mut values = values.clone();
    for (end, normal) in cuts.into_iter().enumerate() {
        let name = if end == 0 { "start_cut" } else { "end_cut" };
        if let (Some(normal), false) = (normal, values.contains_key(name)) {
            set_cut(&mut values, end, normal);
        }
    }
    values
}

/// The key and the values a beam is built with, from the grid of beams: the key names the mitre
/// it is built with (see [`cuts_key`]), and the values carry those mitres. Used by the rebuild, so
/// a beam built after its neighbours changed has the same key the check compares with.
pub(crate) fn built_corners(
    grid: &BeamGrid,
    id: u64,
    path: &[Point; 2],
    values: &Map<String, Value>,
) -> (String, Map<String, Value>) {
    let joints = joints_of(values);
    let cuts = cuts_in(grid, Some(id), path, &joints);
    let setbacks = grid.setbacks(path, &joints);
    (cuts_key(id, &cuts, &setbacks), apply_cuts(values, cuts))
}

/// The key of a beam's built copy: the beam's id, the mitre at each end that has one, rounded to
/// six digits, and each stop's setback. A copy built with the same cuts and stops has the same key,
/// so a beam whose cuts or stops changed is found by comparing keys. A beam without cuts has the
/// plain key `member {id}`.
fn cuts_key(id: u64, cuts: &[Option<Point>; 2], setbacks: &[f64; 2]) -> String {
    let mut key = format!("member {id}");
    for (end, cut) in cuts.iter().enumerate() {
        if let Some(normal) = cut {
            let name = if end == 0 { "s" } else { "e" };
            let [x, y, z] = normal.map(|c| (c * 1e6).round() / 1e6 + 0.0);
            key.push_str(&format!(" {name}:{x:.6},{y:.6},{z:.6}"));
        }
    }
    for (end, setback) in setbacks.iter().enumerate() {
        if *setback > 0.0 {
            let name = if end == 0 { "ss" } else { "se" };
            key.push_str(&format!(" {name}:{:.6}", (setback * 1e6).round() / 1e6));
        }
    }
    key
}

/// The key of the copy a beam is built as, as the document holds it now.
fn built_key(doc: &curva_document::Document, id: u64) -> Option<String> {
    let built = doc.opo_object(id)?.built?;
    doc.definitions()
        .iter()
        .find(|d| d.id == built)?
        .opo
        .clone()
}

/// The values a beam with `path` is built with, from the beams of `doc`. See [`with_cuts`].
#[must_use]
pub fn with_corner_cuts(
    doc: &curva_document::Document,
    id: Option<u64>,
    path: &[Point; 2],
    values: &Map<String, Value>,
) -> Map<String, Value> {
    with_cuts(&BeamGrid::of(doc), id, path, values)
}

/// The beams whose corner cuts differ from the ones in the key of their present copy, or that have
/// no copy yet: the ones to build again. Nothing is recorded outside the document, so an undo or a
/// redo that brings back a copy brings back its key with it.
pub(crate) fn corner_changes(doc: &curva_document::Document) -> Vec<u64> {
    let grid = BeamGrid::of(doc);
    grid.beams
        .iter()
        .filter(|(id, path)| {
            let joints = grid.joints.get(id).copied().unwrap_or([None, None]);
            let cuts = cuts_in(&grid, Some(*id), path, &joints);
            let key = cuts_key(*id, &cuts, &grid.setbacks(path, &joints));
            built_key(doc, *id).as_deref() != Some(key.as_str())
        })
        .map(|(id, _)| *id)
        .collect()
}

#[cfg(test)]
mod cut_tests {
    use super::*;
    use crate::members::rebuild_each;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

    /// Stores a beam from two points, which are in the model's unit (millimetres here), as they are.
    fn beam(doc: &mut Document, a: Point, b: Point) -> u64 {
        doc.add_opo(OpoObject::new(BEAM_TYPE).with_input(PATH, vec![a, b]))
    }

    fn cuts(doc: &Document, id: u64) -> [Option<Point>; 2] {
        let path = doc
            .opo_object(id)
            .and_then(|o| o.inputs.get(PATH))
            .expect("a beam");
        corner_cuts(doc, Some(id), &[path[0], path[1]])
    }

    fn move_to(doc: &mut Document, id: u64, a: Point, b: Point) {
        doc.edit_opo(id, |o| {
            o.inputs.insert(PATH.into(), vec![a, b]);
        });
    }

    /// A builder that builds nothing, so a test's built copies are the ones it makes itself.
    fn no_build(_doc: &Document, _ids: &[u64]) -> Vec<curva_document::opo::Rebuilt> {
        Vec::new()
    }

    /// Builds the copies of `ids` as the builder would, and keeps them in the document.
    fn build_all(doc: &mut Document, ids: &[u64]) {
        let unit = doc.state().unit.millimetres();
        let mut out = Vec::new();
        let mut failed = Vec::new();
        rebuild_each(doc, ids, unit, &mut out, &mut failed);
        assert!(failed.is_empty(), "{failed:?}");
        doc.keep_rebuilt(out);
    }

    /// The key of a beam's built copy.
    fn key_of(doc: &Document, id: u64) -> String {
        built_key(doc, id).expect("a built copy")
    }

    #[test]
    fn a_plane_cut_at_an_end_is_written_with_its_normal() {
        let mut values = Map::new();
        set_cut(&mut values, 1, [1.0, -1.0, 0.0]);
        assert_eq!(values["end_cut"], "plane");
        assert_eq!(values["end_cut_nx"].as_f64(), Some(1.0));
        assert_eq!(values["end_cut_ny"].as_f64(), Some(-1.0));
        assert!(!values.contains_key("start_cut"));
    }

    #[test]
    fn a_right_angle_mitres_both_beams_and_a_lone_beam_stays_square() {
        let mut doc = Document::default();
        let a = beam(&mut doc, [0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]);
        let b = beam(&mut doc, [6000.0, 0.0, 0.0], [6000.0, 6000.0, 0.0]);
        let lone = beam(&mut doc, [12000.0, 0.0, 0.0], [18000.0, 0.0, 0.0]);
        assert!(cuts(&doc, a)[1].is_some());
        assert!(cuts(&doc, b)[0].is_some());
        assert_eq!(cuts(&doc, lone), [None, None]);
    }

    #[test]
    fn moving_a_partner_away_releases_the_mitre_and_undo_restores_it() {
        let mut doc = Document::default();
        let a = beam(&mut doc, [0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]);
        let b = beam(&mut doc, [6000.0, 0.0, 0.0], [6000.0, 6000.0, 0.0]);
        move_to(&mut doc, b, [9000.0, 9000.0, 0.0], [9000.0, 15000.0, 0.0]);
        assert_eq!(cuts(&doc, a), [None, None]);
        assert!(doc.undo());
        assert!(cuts(&doc, a)[1].is_some());
        assert!(cuts(&doc, b)[0].is_some());
    }

    #[test]
    fn moving_a_partner_back_restores_the_mitre() {
        let mut doc = Document::default();
        let a = beam(&mut doc, [0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]);
        let b = beam(&mut doc, [6000.0, 0.0, 0.0], [6000.0, 6000.0, 0.0]);
        move_to(&mut doc, b, [9000.0, 9000.0, 0.0], [9000.0, 15000.0, 0.0]);
        move_to(&mut doc, b, [6000.0, 0.0, 0.0], [6000.0, 6000.0, 0.0]);
        assert!(cuts(&doc, a)[1].is_some());
        assert!(cuts(&doc, b)[0].is_some());
    }

    #[test]
    fn deleting_a_partner_leaves_the_other_end_square_and_undo_restores_it() {
        let mut doc = Document::default();
        let a = beam(&mut doc, [0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]);
        let b = beam(&mut doc, [6000.0, 0.0, 0.0], [6000.0, 6000.0, 0.0]);
        let before = doc.state().clone();
        doc.remove(&[b]);
        doc.record_change(before);
        assert_eq!(cuts(&doc, a), [None, None]);
        assert!(doc.undo());
        assert!(cuts(&doc, a)[1].is_some());
    }

    #[test]
    fn a_beam_through_a_joint_leaves_the_ends_meeting_it_square() {
        let mut doc = Document::default();
        let a = beam(&mut doc, [0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]);
        beam(&mut doc, [6000.0, 0.0, 0.0], [6000.0, 6000.0, 0.0]);
        beam(&mut doc, [6000.0, -3000.0, 0.0], [6000.0, 3000.0, 0.0]);
        assert_eq!(cuts(&doc, a), [None, None]);
    }

    #[test]
    fn a_change_of_cuts_reports_the_beams_to_build_again() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(no_build));
        let a = beam(&mut doc, [0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]);
        let b = beam(&mut doc, [6000.0, 0.0, 0.0], [6000.0, 6000.0, 0.0]);
        let mut first = corner_changes(&doc);
        first.sort_unstable();
        assert_eq!(first, vec![a, b]);
        build_all(&mut doc, &[a, b]);
        assert!(corner_changes(&doc).is_empty());
        assert!(key_of(&doc, a).contains(" e:"));
        assert!(key_of(&doc, b).contains(" s:"));
        move_to(&mut doc, b, [9000.0, 9000.0, 0.0], [9000.0, 15000.0, 0.0]);
        let mut moved = corner_changes(&doc);
        moved.sort_unstable();
        assert_eq!(moved, vec![a, b]);
    }

    #[test]
    fn a_cut_set_on_the_beam_stays_as_it_is() {
        let mut doc = Document::default();
        let a = beam(&mut doc, [0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]);
        beam(&mut doc, [6000.0, 0.0, 0.0], [6000.0, 6000.0, 0.0]);
        let mut own = Map::new();
        set_cut(&mut own, 1, [0.0, 0.0, 1.0]);
        let path = [[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]];
        let values = with_corner_cuts(&doc, Some(a), &path, &own);
        assert_eq!(values["end_cut_nz"].as_f64(), Some(1.0));
    }
}

/// How a beam's end is cut: square to its axis, vertical (its plane holds the vertical axis), or at
/// an angle from square, in degrees, leaning in the vertical plane through the beam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EndCut {
    /// Square to the beam's axis.
    Square,
    /// Vertical: its plane holds the vertical axis.
    Vertical,
    /// At this angle in degrees from square.
    Angle(f64),
}

/// The normal of a beam's end cut at `end`, pointing out of the beam. None for a beam with no
/// length, a vertical cut of a beam that runs straight up or down (it has no horizontal direction
/// to cut along), or an angle that is not strictly between -90 and 90 degrees.
#[must_use]
pub fn end_cut_normal(path: &[Point; 2], end: usize, cut: EndCut) -> Option<Point> {
    let axis = outward(path, end)?;
    let normal = match cut {
        EndCut::Square => axis,
        EndCut::Vertical => [axis[0], axis[1], 0.0],
        EndCut::Angle(degrees) => {
            if !(degrees > -90.0 && degrees < 90.0) {
                return None;
            }
            let t = degrees.to_radians();
            [
                axis[0] * t.cos(),
                axis[1] * t.cos(),
                axis[2] * t.cos() + t.sin(),
            ]
        }
    };
    let len = length(normal);
    (len > 1e-9).then(|| normal.map(|x| x / len))
}

/// Writes `cut` at `end` into a beam's values, as a plane cut with its normal. False, and nothing
/// written, when the cut has no normal for this beam (see [`end_cut_normal`]).
pub fn set_end_cut(
    values: &mut Map<String, Value>,
    path: &[Point; 2],
    end: usize,
    cut: EndCut,
) -> bool {
    match end_cut_normal(path, end, cut) {
        Some(normal) => {
            set_cut(values, end, normal);
            let name = if end == 0 { "start_cut" } else { "end_cut" };
            let word = match cut {
                EndCut::Square => "square",
                EndCut::Vertical => "vertical",
                EndCut::Angle(_) => "angle",
            };
            values.insert(format!("{name}_kind"), json!(word));
            if let EndCut::Angle(degrees) = cut {
                values.insert(format!("{name}_angle"), json!(degrees));
            }
            true
        }
        None => false,
    }
}

/// Takes the cut off a beam's `end`: its plane and normal values.
pub fn clear_end_cut(values: &mut Map<String, Value>, end: usize) {
    let name = if end == 0 { "start_cut" } else { "end_cut" };
    values.remove(name);
    values.remove(&format!("{name}_kind"));
    values.remove(&format!("{name}_angle"));
    for axis in ["x", "y", "z"] {
        values.remove(&format!("{name}_n{axis}"));
    }
}

#[cfg(test)]
mod end_cut_tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    #[test]
    fn a_square_cut_is_perpendicular_to_the_axis_at_each_end() {
        let path = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]];
        assert!(close(
            end_cut_normal(&path, 1, EndCut::Square).expect("a normal"),
            [1.0, 0.0, 0.0]
        ));
        assert!(close(
            end_cut_normal(&path, 0, EndCut::Square).expect("a normal"),
            [-1.0, 0.0, 0.0]
        ));
    }

    #[test]
    fn a_vertical_cut_of_a_sloped_beam_keeps_the_plane_vertical() {
        // The axis rises 45 degrees; its horizontal part is along x, so the cut's normal is along x.
        let path = [[0.0, 0.0, 0.0], [1000.0, 0.0, 1000.0]];
        assert!(close(
            end_cut_normal(&path, 1, EndCut::Vertical).expect("a normal"),
            [1.0, 0.0, 0.0]
        ));
    }

    #[test]
    fn a_vertical_cut_of_a_column_has_no_normal() {
        let column = [[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]];
        assert_eq!(end_cut_normal(&column, 1, EndCut::Vertical), None);
    }

    #[test]
    fn an_angle_cut_leans_the_square_normal_toward_the_vertical() {
        let path = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]];
        let h = std::f64::consts::FRAC_1_SQRT_2;
        assert!(close(
            end_cut_normal(&path, 1, EndCut::Angle(45.0)).expect("a normal"),
            [h, 0.0, h]
        ));
        assert_eq!(end_cut_normal(&path, 1, EndCut::Angle(90.0)), None);
    }

    #[test]
    fn a_cut_is_written_and_cleared_per_end() {
        let path = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]];
        let mut values = Map::new();
        assert!(set_end_cut(&mut values, &path, 1, EndCut::Square));
        assert_eq!(values["end_cut"], "plane");
        assert!(!values.contains_key("start_cut"));
        clear_end_cut(&mut values, 1);
        assert!(!values.contains_key("end_cut") && !values.contains_key("end_cut_nx"));
    }
}

/// The cut normals of a joint between end `end_a` of beam `a` and end `end_b` of beam `b`, as
/// `(a, b)`. A mitre gives both ends the mitre; a butt gives the butted beam (`butted`, 0 for `a` and
/// 1 for `b`) its square cut and leaves the beam that runs through uncut. None where the two ends do
/// not turn into a corner (a straight line has no mitre).
#[must_use]
pub fn joint_normals(
    a: &[Point; 2],
    end_a: usize,
    b: &[Point; 2],
    end_b: usize,
    joint: Joint,
    butted: usize,
) -> Option<[Option<Point>; 2]> {
    let (own_a, own_b) = (outward(a, end_a)?, outward(b, end_b)?);
    match joint {
        Joint::Mitre => Some([Some(mitre(own_a, own_b)?), Some(mitre(own_b, own_a)?)]),
        Joint::Butt if butted == 0 => Some([Some(own_a), None]),
        Joint::Butt => Some([None, Some(own_b)]),
        // A stop moves the beam's own path, so it has no cut of its own.
        Joint::Stop => None,
    }
}

#[cfg(test)]
mod joint_tests {
    use super::*;

    #[test]
    fn a_straight_mitre_has_no_normals() {
        let a = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]];
        let b = [[1000.0, 0.0, 0.0], [2000.0, 0.0, 0.0]];
        assert_eq!(joint_normals(&a, 1, &b, 0, Joint::Mitre, 0), None);
    }

    #[test]
    fn a_butt_cuts_only_the_butted_beam_square() {
        let a = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]];
        let b = [[1000.0, -1000.0, 0.0], [1000.0, 1000.0, 0.0]];
        let normals = joint_normals(&a, 1, &b, 0, Joint::Butt, 0).expect("a butt");
        assert_eq!(normals[0], Some([1.0, 0.0, 0.0]));
        assert_eq!(normals[1], None);
        let normals = joint_normals(&a, 1, &b, 0, Joint::Butt, 1).expect("a butt");
        assert_eq!(normals[0], None);
        assert!(normals[1].is_some());
    }

    #[test]
    fn a_right_angle_mitre_gives_each_beam_a_normal() {
        let a = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]];
        let b = [[1000.0, 0.0, 0.0], [1000.0, -1000.0, 0.0]];
        let normals = joint_normals(&a, 1, &b, 0, Joint::Mitre, 0).expect("a mitre");
        assert!(normals[0].is_some() && normals[1].is_some());
    }
}

/// The cut a joint makes at `path[end]`, from the partner beam as it is now (`near`, the beams
/// near the end). None when the partner is not there, or does not reach this end.
fn joint_cut(
    path: &[Point; 2],
    end: usize,
    near: &[(u64, [Point; 2])],
    tol: f64,
    record: JointRecord,
) -> Option<Point> {
    let (_, theirs) = near.iter().find(|(id, _)| *id == record.with)?;
    let at = path[end];
    let partner_end = theirs.iter().position(|p| length(sub(*p, at)) <= tol)?;
    let butted = if record.butted { 0 } else { 1 };
    joint_normals(path, end, theirs, partner_end, record.kind, butted)?[0]
}

#[cfg(test)]
mod joint_rule_tests {
    use super::*;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

    fn beam(doc: &mut Document, a: Point, b: Point) -> u64 {
        doc.add_opo(OpoObject::new(BEAM_TYPE).with_input(PATH, vec![a, b]))
    }

    /// Joins end `ea` of `a` to end `eb` of `b`, as JoinBeams does for a mitre.
    fn mitre_join(doc: &mut Document, a: u64, ea: usize, b: u64, eb: usize) {
        doc.edit_opo(a, |o| {
            set_joint(
                &mut o.values,
                ea,
                JointRecord {
                    with: b,
                    kind: Joint::Mitre,
                    butted: false,
                },
            )
        });
        doc.edit_opo(b, |o| {
            set_joint(
                &mut o.values,
                eb,
                JointRecord {
                    with: a,
                    kind: Joint::Mitre,
                    butted: false,
                },
            )
        });
    }

    fn cut_at(doc: &Document, id: u64, end: usize) -> Option<Point> {
        let object = doc.opo_object(id)?;
        let name = CUT_NAMES[end];
        if object.values.get(name)? != "plane" {
            return None;
        }
        let n = |axis: &str| {
            object
                .values
                .get(&format!("{name}_n{axis}"))
                .and_then(Value::as_f64)
        };
        Some([n("x")?, n("y")?, n("z")?])
    }

    #[test]
    fn a_joint_cuts_both_beams_and_follows_the_partner_when_it_moves() {
        let mut doc = Document::default();
        let a = beam(&mut doc, [0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]);
        let b = beam(&mut doc, [1000.0, 0.0, 0.0], [1000.0, -1000.0, 0.0]);
        mitre_join(&mut doc, a, 1, b, 0);
        let joint_end = |doc: &Document| {
            let path = doc
                .opo_object(a)
                .and_then(|o| o.inputs.get(PATH))
                .expect("a path");
            let joints = doc
                .opo_object(a)
                .map(|o| joints_of(&o.values))
                .expect("a beam");
            cuts_in(&BeamGrid::of(doc), Some(a), &[path[0], path[1]], &joints)[1]
        };
        let before = joint_end(&doc).expect("a mitre at a's end");
        // Move b's far end: its direction changes, so the mitre on a changes with it.
        doc.edit_opo(b, |o| {
            o.inputs.insert(
                PATH.into(),
                vec![[1000.0, 0.0, 0.0], [2000.0, -2000.0, 0.0]],
            );
        });
        let moved = joint_end(&doc);
        assert!(moved.is_some());
        assert_ne!(moved, Some(before), "the joint follows the moved partner");
    }

    #[test]
    fn a_cut_the_user_put_on_a_joined_end_comes_back_when_the_joint_is_taken_off() {
        let mut doc = Document::default();
        let a = beam(&mut doc, [0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]);
        let b = beam(&mut doc, [1000.0, 0.0, 0.0], [1000.0, -1000.0, 0.0]);
        doc.edit_opo(a, |o| {
            set_end_cut(
                &mut o.values,
                &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]],
                1,
                EndCut::Square,
            );
        });
        mitre_join(&mut doc, a, 1, b, 0);
        assert!(
            doc.opo_object(a)
                .expect("a")
                .values
                .contains_key("kept_end_cut")
        );
        doc.edit_opo(a, |o| clear_joint(&mut o.values, 1));
        assert!(doc.opo_object(a).expect("a").values.contains_key("end_cut"));
        assert!(
            !doc.opo_object(a)
                .expect("a")
                .values
                .contains_key("kept_end_cut")
        );
    }

    #[test]
    fn a_joint_with_a_partner_that_is_gone_makes_no_cut() {
        let mut doc = Document::default();
        let a = beam(&mut doc, [0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]);
        let b = beam(&mut doc, [1000.0, 0.0, 0.0], [1000.0, -1000.0, 0.0]);
        mitre_join(&mut doc, a, 1, b, 0);
        doc.remove(&[b]);
        assert_eq!(cut_at(&doc, a, 1), None);
    }
}

#[cfg(test)]
mod stop_tests {
    use super::*;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

    fn beam(doc: &mut Document, a: Point, b: Point) -> u64 {
        doc.add_opo(OpoObject::new(BEAM_TYPE).with_input(PATH, vec![a, b]))
    }

    #[test]
    fn a_beam_that_stops_at_another_is_pulled_in_to_the_partners_face() {
        let mut doc = Document::default();
        let partner = beam(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        doc.edit_opo(partner, |o| {
            o.values.insert("width".into(), json!(0.3));
        });
        let arriving = beam(&mut doc, [2000.0, 1000.0, 0.0], [2000.0, 0.0, 0.0]);
        doc.edit_opo(arriving, |o| {
            set_joint(
                &mut o.values,
                1,
                JointRecord {
                    with: partner,
                    kind: Joint::Stop,
                    butted: true,
                },
            );
        });
        let path = [[2000.0, 1000.0, 0.0], [2000.0, 0.0, 0.0]];
        let values = &doc.opo_object(arriving).expect("the beam").values;
        let stopped = stopped_path(&BeamGrid::of(&doc), &path, values);
        assert_eq!(stopped[0], path[0], "the start is not moved");
        assert!(
            (stopped[1][1] - 150.0).abs() < 1e-6,
            "half of the 300 mm partner: {stopped:?}"
        );
    }

    #[test]
    fn a_stop_on_a_partner_that_is_not_there_leaves_the_beam_as_drawn() {
        let mut doc = Document::default();
        let arriving = beam(&mut doc, [2000.0, 1000.0, 0.0], [2000.0, 0.0, 0.0]);
        doc.edit_opo(arriving, |o| {
            set_joint(
                &mut o.values,
                1,
                JointRecord {
                    with: 999,
                    kind: Joint::Stop,
                    butted: true,
                },
            );
        });
        let path = [[2000.0, 1000.0, 0.0], [2000.0, 0.0, 0.0]];
        let values = &doc.opo_object(arriving).expect("the beam").values;
        assert_eq!(stopped_path(&BeamGrid::of(&doc), &path, values), path);
    }
}
