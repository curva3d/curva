//! Columns and beams (spec `docs/specs/columns-and-beams.md`, step 1): OPO's `IfcColumn` and
//! `IfcBeam` class templates, the `linear` archetype, a profile swept along a path of two 3D
//! points. Built into Curva as the wall and the slab are; Curva does not change OPO.
//!
//! The path is the member's axis: a beam runs from its first point to its second, a column
//! stands on its first point and reaches up to its second. Lengths in the values are metres in
//! OPO, as elsewhere; here they come in the model's unit and are converted.

use crate::convert::{self, MM, Report};
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_kernel::{Body, Point};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};

/// The type key of the built-in beam.
pub const BEAM_TYPE: &str = "IfcBeam";
/// The type key of the built-in column.
pub const COLUMN_TYPE: &str = "IfcColumn";

/// The name of the input that holds the member's path.
pub const PATH: &str = "path";

/// The OPO library's beam (class template `IfcBeam`, CC0-1.0).
const BEAM_OBJECT: &[u8] = include_bytes!("../assets/IfcBeam/object.ifcx");
/// The OPO library's column (class template `IfcColumn`, CC0-1.0).
const COLUMN_OBJECT: &[u8] = include_bytes!("../assets/IfcColumn/object.ifcx");

/// Which of the two members.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A column, standing on its first point.
    Column,
    /// A beam, from its first point to its second.
    Beam,
}

impl Kind {
    /// The type key of this member's OPO object.
    #[must_use]
    pub fn type_key(self) -> &'static str {
        match self {
            Kind::Column => COLUMN_TYPE,
            Kind::Beam => BEAM_TYPE,
        }
    }
}

/// A member's section and placement, as its command's options set them. Sizes are in
/// millimetres; `justification` is OPO's pair (horizontal, vertical) and `roll` in degrees.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// OPO's profile name: `rectangle`, `circle`, `i_section`, `rect_hollow` or `circ_hollow`.
    pub profile: &'static str,
    /// Width, or diameter for a circle, in millimetres.
    pub width: f64,
    /// Depth in millimetres (ignored for a circle).
    pub depth: f64,
    /// Horizontal justification: `left`, `centre` or `right`.
    pub justification_h: &'static str,
    /// Vertical justification: `top`, `centre` or `bottom`.
    pub justification_v: &'static str,
    /// Rotation about the member's axis, in degrees.
    pub roll: f64,
    /// Whether the member is load bearing. OPO's default is yes.
    pub load_bearing: bool,
    /// Whether the profile is turned over about its own centre line (OPO's `mirror`, columns only).
    pub mirror: bool,
    /// The values taken from its style and named size; see [`taken_from_style`].
    pub taken: Map<String, Value>,
}

impl Section {
    /// The values OPO takes for this section.
    #[must_use]
    pub fn values(&self) -> Map<String, Value> {
        let mut values = Map::new();
        values.insert("profile_kind".into(), json!(self.profile));
        values.insert("width".into(), json!(self.width / MM));
        values.insert("depth".into(), json!(self.depth / MM));
        values.insert("justification_h".into(), json!(self.justification_h));
        values.insert("justification_v".into(), json!(self.justification_v));
        values.insert("roll".into(), json!(self.roll));
        if !self.load_bearing {
            values.insert("load_bearing".into(), json!(false));
        }
        if self.mirror {
            values.insert("mirror".into(), json!(true));
        }
        for (key, value) in &self.taken {
            values.insert(key.clone(), value.clone());
        }
        values
    }
}

/// The keys a member takes from its style: the style's profile and material, and the sizes' own
/// thicknesses. Its own height, side and mount are never taken from a style.
const TAKEN_FROM_STYLE: [&str; 5] = [
    "profile_kind",
    "material",
    "web_thickness",
    "flange_thickness",
    "wall_thickness",
];

/// The values a member takes from its style and the named size it takes (`None` for `Other`): the
/// keys of [`TAKEN_FROM_STYLE`] from the style, then from the size, which wins.
#[must_use]
pub fn taken_from_style(
    style: &curva_document::ObjectStyle,
    size: Option<&curva_document::ObjectSize>,
) -> Map<String, Value> {
    let mut taken = Map::new();
    let from = style
        .values
        .iter()
        .chain(size.into_iter().flat_map(|s| s.values.iter()));
    for (key, value) in from {
        if TAKEN_FROM_STYLE.contains(&key.as_str()) {
            taken.insert(key.clone(), value.clone());
        }
    }
    taken
}

/// The built-in beam type, loaded once.
pub(crate) fn beam_type() -> Result<&'static (Library, Object), WallError> {
    static BEAM: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&BEAM, || built_in(BEAM_TYPE, BEAM_OBJECT))
}

/// The built-in column type, loaded once.
pub(crate) fn column_type() -> Result<&'static (Library, Object), WallError> {
    static COLUMN: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&COLUMN, || built_in(COLUMN_TYPE, COLUMN_OBJECT))
}

/// A member's path as OPO takes it: its two points in metres, in the model's unit converted.
fn path(points: [Point; 2], unit: f64) -> Value {
    let metres = |v: f64| v * unit / MM;
    Value::Array(
        points
            .iter()
            .map(|p| json!([metres(p[0]), metres(p[1]), metres(p[2])]))
            .collect(),
    )
}

/// OPO's evaluation of a member along `points` with its own `values`.
fn evaluate(
    kind: Kind,
    points: [Point; 2],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Evaluated<'static>, WallError> {
    let (library, object) = match kind {
        Kind::Column => column_type()?,
        Kind::Beam => beam_type()?,
    };
    let mut inputs = Map::new();
    inputs.insert(PATH.to_owned(), path(points, unit));
    object
        .evaluate(library, values, &inputs, None)
        .map_err(failed)
}

/// The solids of a member along `points`, in the model's unit, where they stand. `values` are
/// the member's own settings (its profile, sizes, justification, roll and extensions) and `unit`
/// the model's unit in millimetres.
///
/// # Errors
///
/// When the path is not one OPO accepts (two distinct points), or a solid cannot be made.
pub fn solids(
    kind: Kind,
    points: [Point; 2],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    let evaluated = evaluate(kind, points, values, unit)?;
    // OPO's solids come in millimetres, in the model's frame: scale them to the model's unit.
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate().take(3) {
        row[i] = 1.0 / unit;
    }
    to_model[3] = [0.0, 0.0, 0.0, 1.0];
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        let body = convert::body(&part.body, &mut report).map_err(failed)?;
        if let Some(body) = body {
            solids.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(solids)
}

/// Rebuilds each column or beam of `ids`, adding its copy to `out`, or its id and the reason to
/// `failed`.
pub(crate) fn rebuild_each(
    doc: &curva_document::Document,
    ids: &[u64],
    unit: f64,
    out: &mut Vec<curva_document::opo::Rebuilt>,
    failed: &mut Vec<(Vec<u64>, String)>,
) {
    let grid = BeamGrid::of(doc);
    for &id in ids {
        let made = doc
            .opo_object(id)
            .map(|object| rebuild(&grid, id, object, unit));
        match made {
            Some(Ok(made)) => out.push(made),
            Some(Err(error)) => failed.push((vec![id], error.to_string())),
            None => {}
        }
    }
}

/// A column's or beam's copy, as the document keeps it.
fn rebuild(
    grid: &BeamGrid,
    id: u64,
    object: &curva_document::opo::OpoObject,
    unit: f64,
) -> Result<curva_document::opo::Rebuilt, WallError> {
    let kind = if object.opo_type == COLUMN_TYPE {
        Kind::Column
    } else {
        Kind::Beam
    };
    let path = object
        .inputs
        .get(PATH)
        .filter(|path| path.len() == 2)
        .ok_or_else(|| WallError(format!("member {id} has no path")))?;
    let ends = [path[0], path[1]];
    let (values, cuts) = if object.opo_type == BEAM_TYPE {
        let cuts = cuts_in(grid, Some(id), &ends);
        (apply_cuts(&object.values, cuts), cuts)
    } else {
        (object.values.clone(), [None, None])
    };
    let shapes = solids(kind, ends, &values, unit)?
        .into_iter()
        .map(curva_document::Shape::Body)
        .collect();
    Ok(curva_document::opo::Rebuilt {
        object: id,
        key: cuts_key(id, &cuts),
        shapes: Some(shapes),
        placement: Some(curva_document::blocks::PLACED_AS_IS),
        opo_type: None,
        plan: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Shape;

    fn measured(solids: &[Body]) -> (f64, [f64; 3], [f64; 3]) {
        let volume: f64 = solids.iter().map(|b| b.volume().expect("a solid")).sum();
        let bounds: Vec<_> = solids
            .iter()
            .filter_map(|b| Shape::Body(b.clone()).bounds())
            .collect();
        let mut low = [f64::MAX; 3];
        let mut high = [f64::MIN; 3];
        for (l, h) in &bounds {
            for i in 0..3 {
                low[i] = low[i].min(l[i]);
                high[i] = high[i].max(h[i]);
            }
        }
        (volume, low, high)
    }

    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    /// Only a mirrored section says so to OPO; an unmirrored one leaves `mirror` to its default.
    #[test]
    fn a_mirrored_section_says_so_to_opo_and_an_unmirrored_one_leaves_it_out() {
        let section = |mirror| Section {
            profile: "rectangle",
            width: 300.0,
            depth: 300.0,
            justification_h: "centre",
            justification_v: "centre",
            roll: 0.0,
            load_bearing: true,
            mirror,
            taken: Map::new(),
        };
        assert_eq!(section(true).values().get("mirror"), Some(&json!(true)));
        assert!(!section(false).values().contains_key("mirror"));
    }

    #[test]
    fn a_default_column_is_300_square_and_3_m_high_on_its_base() {
        let mut values = Map::new();
        values.insert("width".into(), json!(0.3));
        values.insert("depth".into(), json!(0.3));
        let solids = solids(
            Kind::Column,
            [[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]],
            &values,
            1.0,
        )
        .expect("builds");
        let (volume, low, high) = measured(&solids);
        assert!(near(volume, 300.0 * 300.0 * 3000.0, 1e3), "{volume}");
        assert!(
            near(low[2], 0.0, 1e-3) && near(high[2], 3000.0, 1e-3),
            "{low:?} {high:?}"
        );
    }

    #[test]
    fn a_beam_runs_from_its_first_point_to_its_second() {
        let mut values = Map::new();
        values.insert("width".into(), json!(0.3));
        values.insert("depth".into(), json!(0.3));
        let solids = solids(
            Kind::Beam,
            [[0.0, 0.0, 3000.0], [6000.0, 0.0, 3000.0]],
            &values,
            1.0,
        )
        .expect("builds");
        let (volume, low, high) = measured(&solids);
        assert!(near(volume, 300.0 * 300.0 * 6000.0, 1e3), "{volume}");
        assert!(
            near(low[0], 0.0, 1e-3) && near(high[0], 6000.0, 1e-3),
            "{low:?} {high:?}"
        );
        // By default the section hangs under its line: its top is on the axis, so it runs
        // from 2700 to 3000 mm, and it is centred across the line in plan.
        assert!(
            near(low[2], 2700.0, 1.0) && near(high[2], 3000.0, 1.0),
            "{low:?} {high:?}"
        );
        assert!(
            near(low[1], -150.0, 1.0) && near(high[1], 150.0, 1.0),
            "{low:?} {high:?}"
        );
    }

    #[test]
    fn a_circular_column_is_a_cylinder() {
        let mut values = Map::new();
        values.insert("profile_kind".into(), json!("circle"));
        values.insert("width".into(), json!(0.3));
        let solids = solids(
            Kind::Column,
            [[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]],
            &values,
            1.0,
        )
        .expect("builds");
        let (volume, _, _) = measured(&solids);
        let expected = std::f64::consts::PI * 150.0 * 150.0 * 3000.0;
        assert!(
            near(volume, expected, expected * 0.02),
            "{volume} vs {expected}"
        );
    }

    #[test]
    fn a_path_of_one_point_is_refused() {
        let values = Map::new();
        assert!(solids(Kind::Beam, [[0.0, 0.0, 0.0], [0.0, 0.0, 0.0]], &values, 1.0).is_err());
    }
}

/// Writes a plane cut at one end of a beam into its values, as OPO reads it: `start_cut` for end 0,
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

/// The beams of a document with their paths, in a grid of cells. A beam is listed in every cell
/// that its box, grown by the joint tolerance, covers. So the beams that could meet a point are
/// the ones listed in the point's own cell, and a joint looks at those alone.
pub struct BeamGrid {
    tol: f64,
    cell: f64,
    beams: Vec<(u64, [Point; 2])>,
    cells: std::collections::HashMap<[i64; 3], Vec<usize>>,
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
        Self {
            tol,
            cell,
            beams,
            cells,
        }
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
    let d = sub(to, from);
    let len = length(d);
    (len > 1e-9).then(|| d.map(|x| x / len))
}

/// The normal of the mitre between two beams meeting at a corner, from each beam's outward
/// direction there, pointing out of each. A corner that turns by `CORNER_TURN` or less gives `None`.
fn mitre(a: Point, b: Point) -> Option<Point> {
    let sum = [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
    let len = length(sum);
    (len >= 2.0 * (CORNER_TURN.to_radians() / 2.0).sin()).then(|| sum.map(|x| x / len))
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
fn cuts_in(grid: &BeamGrid, skip: Option<u64>, path: &[Point; 2]) -> [Option<Point>; 2] {
    let mut cuts: [Option<Point>; 2] = [None, None];
    for (end, &at) in path.iter().enumerate() {
        let near = grid.near(at, skip);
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
    cuts_in(&BeamGrid::of(doc), id, path)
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
    apply_cuts(values, cuts_in(grid, id, path))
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

/// The key of a beam's built copy: the beam's id, and the mitre at each end that has one, rounded
/// to six digits. A copy built with the same cuts has the same key, so a beam whose cuts changed
/// is found by comparing keys. A beam without cuts has the plain key `member {id}`.
fn cuts_key(id: u64, cuts: &[Option<Point>; 2]) -> String {
    let mut key = format!("member {id}");
    for (end, cut) in cuts.iter().enumerate() {
        if let Some(normal) = cut {
            let name = if end == 0 { "s" } else { "e" };
            let [x, y, z] = normal.map(|c| (c * 1e6).round() / 1e6 + 0.0);
            key.push_str(&format!(" {name}:{x:.6},{y:.6},{z:.6}"));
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
            let key = cuts_key(*id, &cuts_in(&grid, Some(*id), path));
            built_key(doc, *id).as_deref() != Some(key.as_str())
        })
        .map(|(id, _)| *id)
        .collect()
}

#[cfg(test)]
mod cut_tests {
    use super::*;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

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
