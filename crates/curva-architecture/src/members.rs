//! Columns and beams (spec `docs/specs/columns-and-beams.md`, step 1): OPO's `IfcColumn` and
//! `IfcBeam` class templates, the `linear` archetype, a profile swept along a path of two 3D
//! points. Built into Curva as the wall and the slab are; Curva does not change OPO.
//!
//! The path is the member's axis: a beam runs from its first point to its second, a column
//! stands on its first point and reaches up to its second. Lengths in the values are metres in
//! OPO, as elsewhere; here they come in the model's unit and are converted.

use crate::convert::{self, MM, Report};
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_document::plan::{Level, PlanCurve, PlanData, PlanRole};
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

/// The newest library beam and column, bundled beside the earlier ones. A member made now carries
/// `object_version`, so it uses the newest object; a saved member has none and keeps the earlier one.
const BEAM_OBJECT_NEWEST: &[u8] = include_bytes!("../assets/structure-beam-0.1.0/object.ifcx");
const COLUMN_OBJECT_NEWEST: &[u8] = include_bytes!("../assets/structure-column-0.2.0/object.ifcx");

/// The version of the newest beam (`structure-beam`) that a new beam is given.
pub const BEAM_VERSION: &str = "0.1.0";
/// The version of the newest column (`structure-column`) that a new column is given.
pub const COLUMN_VERSION: &str = "0.2.0";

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
    /// Whether the profile is turned over about its own centre line (OPO's `mirror`, columns only).
    pub mirror: bool,
    /// Whether the member is load bearing. OPO's default is yes.
    pub load_bearing: bool,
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
        if self.mirror {
            values.insert("mirror".into(), json!(true));
        }
        values.insert("roll".into(), json!(self.roll));
        if !self.load_bearing {
            values.insert("load_bearing".into(), json!(false));
        }
        values
    }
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

/// The newest built-in beam type, loaded once.
pub(crate) fn beam_type_newest() -> Result<&'static (Library, Object), WallError> {
    static BEAM: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&BEAM, || built_in(BEAM_TYPE, BEAM_OBJECT_NEWEST))
}

/// The newest built-in column type, loaded once.
pub(crate) fn column_type_newest() -> Result<&'static (Library, Object), WallError> {
    static COLUMN: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&COLUMN, || built_in(COLUMN_TYPE, COLUMN_OBJECT_NEWEST))
}

/// The values that make a new member use the newest object: its version. A saved member has none.
#[must_use]
pub fn newest_values(kind: Kind) -> Map<String, Value> {
    let version = match kind {
        Kind::Column => COLUMN_VERSION,
        Kind::Beam => BEAM_VERSION,
    };
    let mut values = Map::new();
    values.insert(crate::library_versions::VERSION_KEY.into(), json!(version));
    values
}

/// A beam's start and end cut, as the newest beam reads them: `square`, `vertical` or `horizontal`.
/// Plane cuts need the normal, which the command does not offer yet.
#[must_use]
pub fn cut_values(start: &str, end: &str) -> Map<String, Value> {
    let mut values = Map::new();
    values.insert("start_cut".into(), json!(start));
    values.insert("end_cut".into(), json!(end));
    values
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
    let newest = values.contains_key(crate::library_versions::VERSION_KEY);
    let (library, object) = match (kind, newest) {
        (Kind::Column, false) => column_type()?,
        (Kind::Column, true) => column_type_newest()?,
        (Kind::Beam, false) => beam_type()?,
        (Kind::Beam, true) => beam_type_newest()?,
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
    let grid = crate::member_cuts::BeamGrid::of(doc);
    for &id in ids {
        let made = doc
            .opo_object(id)
            .map(|object| rebuild(id, object, unit, &grid));
        match made {
            Some(Ok(made)) => out.push(made),
            Some(Err(error)) => failed.push((vec![id], error.to_string())),
            None => {}
        }
    }
}

/// A column's or beam's copy, as the document keeps it.
fn rebuild(
    id: u64,
    object: &curva_document::opo::OpoObject,
    unit: f64,
    grid: &crate::member_cuts::BeamGrid,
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
    // The path is stored in metres, as OPO takes it; `solids` takes the model's unit, so turn it back.
    let path = [path[0], path[1]].map(|p| p.map(|v| v * MM / unit));
    // A beam is built with the mitres its neighbours give it, and keyed by them.
    let (key, values) = if kind == Kind::Beam {
        crate::member_cuts::built_corners(grid, id, &[path[0], path[1]], &object.values)
    } else {
        (format!("member {id}"), object.values.clone())
    };
    let shapes: Vec<curva_document::Shape> = solids(kind, [path[0], path[1]], &values, unit)?
        .into_iter()
        .map(curva_document::Shape::Body)
        .collect();
    let plan = if kind == Kind::Beam {
        Some(beam_plan(&shapes))
    } else {
        column_plan(&shapes, path[0], &values, unit)
    };
    Ok(curva_document::opo::Rebuilt {
        object: id,
        key,
        shapes: Some(shapes),
        placement: Some(curva_document::blocks::PLACED_AS_IS),
        opo_type: None,
        plan,
    })
}

/// A beam's plan lines: the outline of its built solids seen from above, the convex hull of their
/// corners in plan. For a straight beam with a rectangular profile that is its outline; a curved
/// beam gets the outline of its corners, and its centre line is not drawn yet.
// A beam cut by the plan's cut plane has its outline on the same lines as its cut fill, so the
// lines do not show twice. A sloped beam cut halfway keeps the rest of itself in plan, which is why
// these lines are not dropped where the beam is cut.
fn beam_plan(shapes: &[curva_document::Shape]) -> PlanData {
    let mut corners = Vec::new();
    for shape in shapes {
        if let curva_document::Shape::Body(body) = shape
            && let Ok(mesh) = body.mesh()
        {
            corners.extend(mesh.positions.iter().map(|p| [p[0], p[1]]));
        }
    }
    let hull = hull(corners);
    let n = hull.len();
    let curves = (0..n)
        .filter_map(|i| {
            let (a, b) = (hull[i], hull[(i + 1) % n]);
            curva_kernel::Curve::line([a[0], a[1], 0.0], [b[0], b[1], 0.0]).ok()
        })
        .map(|curve| PlanCurve {
            curve,
            role: PlanRole::Projected,
            category: "beam".to_owned(),
            level: Level::Medium,
            hatch: None,
        })
        .collect();
    PlanData {
        curves,
        ..PlanData::default()
    }
}

/// A column's plan when it has an insert mark: its outline in plan, as a beam's, and the mark at its
/// insert point. A column with no mark has no plan of its own. The sections are stored in metres,
/// and the mark reaches three quarters of the larger side out, in the model's unit.
fn column_plan(
    shapes: &[curva_document::Shape],
    at: Point,
    values: &Map<String, Value>,
    unit: f64,
) -> Option<PlanData> {
    let mark = values.get("insert_mark")?.as_str()?;
    let width = values.get("width").and_then(Value::as_f64).unwrap_or(0.0);
    let depth = values.get("depth").and_then(Value::as_f64).unwrap_or(0.0);
    let reach = 0.75 * width.max(depth) * 1000.0 / unit;
    let (x, y) = (at[0], at[1]);
    let p = |dx: f64, dy: f64| [x + dx, y + dy, 0.0];
    let lines = |pairs: [(Point, Point); 2]| -> Vec<curva_kernel::Curve> {
        pairs
            .into_iter()
            .filter_map(|(a, b)| curva_kernel::Curve::line(a, b).ok())
            .collect()
    };
    let marks = match mark {
        "axes" => lines([
            (p(-reach, 0.0), p(reach, 0.0)),
            (p(0.0, -reach), p(0.0, reach)),
        ]),
        "cross" => lines([
            (p(-reach, -reach), p(reach, reach)),
            (p(-reach, reach), p(reach, -reach)),
        ]),
        "circle" => curva_kernel::Curve::circle([x, y, 0.0], reach)
            .ok()
            .into_iter()
            .collect(),
        _ => Vec::new(),
    };
    let mut plan = beam_plan(shapes);
    plan.curves.extend(marks.into_iter().map(|curve| PlanCurve {
        curve,
        role: PlanRole::Projected,
        category: "column".to_owned(),
        level: Level::Medium,
        hatch: None,
    }));
    Some(plan)
}

/// The convex hull of plan points, counter-clockwise, each corner once.
fn hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower: Vec<[f64; 2]> = Vec::new();
    for &p in &points {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<[f64; 2]> = Vec::new();
    for &p in points.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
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
        };
        assert_eq!(section(true).values().get("mirror"), Some(&json!(true)));
        assert!(!section(false).values().contains_key("mirror"));
    }

    /// A column crossing the cut at 1500 mm, cut from above: the plane's section is its outline.
    fn column_cut(values: &Map<String, Value>) -> Vec<curva_kernel::Curve> {
        let solids = solids(
            Kind::Column,
            [[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]],
            values,
            1.0,
        )
        .expect("builds");
        solids
            .iter()
            .flat_map(|b| {
                b.section([0.0, 0.0, 1500.0], [0.0, 0.0, 1.0])
                    .expect("cuts")
            })
            .collect()
    }

    #[test]
    fn a_rectangular_column_crossing_the_cut_is_one_loop_with_four_sides() {
        let mut values = Map::new();
        values.insert("width".into(), json!(0.3));
        values.insert("depth".into(), json!(0.3));
        let cut = column_cut(&values);
        assert_eq!(cut.len(), 1, "one closed loop");
        let perimeter = cut[0].length().expect("a length");
        assert!(near(perimeter, 4.0 * 300.0, 1e-3), "{perimeter}");
    }

    #[test]
    fn a_steel_i_column_crossing_the_cut_is_one_loop_of_its_profile() {
        // 200 by 300 mm, flanges 20 mm, web 10 mm: outline 4w + 2d - 2t = 1380 mm.
        let mut values = Map::new();
        values.insert("profile_kind".into(), json!("i_section"));
        values.insert("width".into(), json!(0.2));
        values.insert("depth".into(), json!(0.3));
        values.insert("flange_thickness".into(), json!(0.02));
        values.insert("web_thickness".into(), json!(0.01));
        let cut = column_cut(&values);
        assert_eq!(cut.len(), 1, "one closed loop");
        let perimeter = cut[0].length().expect("a length");
        assert!(near(perimeter, 1380.0, 1e-3), "{perimeter}");
    }

    /// A beam's plan lines, from its built solids (`solids` for a beam from `a` to `b`).
    fn beam_plan_lines(a: Point, b: Point, values: &Map<String, Value>, unit: f64) -> Vec<f64> {
        let shapes: Vec<curva_document::Shape> = solids(Kind::Beam, [a, b], values, unit)
            .expect("builds")
            .into_iter()
            .map(curva_document::Shape::Body)
            .collect();
        beam_plan(&shapes)
            .curves
            .iter()
            .map(|line| line.curve.length().expect("a length"))
            .collect()
    }

    fn beam_values() -> Map<String, Value> {
        let mut values = Map::new();
        values.insert("width".into(), json!(0.2));
        values.insert("depth".into(), json!(0.3));
        values
    }

    #[test]
    fn a_straight_beam_above_the_cut_gives_its_outline_in_plan() {
        // 200 wide, 3000 long, all of it 2800 mm high: the outline is 2 x 3000 + 2 x 200.
        let lines = beam_plan_lines(
            [0.0, 0.0, 2800.0],
            [3000.0, 0.0, 2800.0],
            &beam_values(),
            1.0,
        );
        assert_eq!(lines.len(), 4, "{lines:?}");
        let perimeter: f64 = lines.iter().sum();
        assert!(near(perimeter, 6400.0, 1e-3), "{perimeter}");
    }

    #[test]
    fn a_sloped_beam_gives_its_projected_length_in_plan() {
        // Rising 3000 over 3000, with its section square to the beam: its depth leans with the beam,
        // so the plan outline runs the 3000 mm projection plus the depth's share, 300 x sin 45 degrees.
        let lines = beam_plan_lines([0.0, 0.0, 0.0], [3000.0, 0.0, 3000.0], &beam_values(), 1.0);
        let longest = lines.iter().copied().fold(0.0, f64::max);
        assert!(
            near(
                longest,
                3000.0 + 300.0 * std::f64::consts::FRAC_1_SQRT_2,
                1.0
            ),
            "{lines:?}"
        );
    }

    #[test]
    fn a_metre_model_gives_its_beam_outline_in_metres() {
        let lines = beam_plan_lines([0.0, 0.0, 2.8], [3.0, 0.0, 2.8], &beam_values(), 1000.0);
        let perimeter: f64 = lines.iter().sum();
        assert!(near(perimeter, 6.4, 1e-3), "{perimeter}");
    }

    #[test]
    fn a_hull_of_a_square_with_a_point_inside_is_its_four_corners() {
        let square = vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0], [1.0, 1.0]];
        assert_eq!(hull(square).len(), 4);
    }
}

#[cfg(test)]
mod column_plan_tests {
    use super::column_plan;
    use serde_json::{Map, Value, json};

    fn values(mark: &str) -> Map<String, Value> {
        let mut values = Map::new();
        values.insert("width".into(), json!(0.3));
        values.insert("depth".into(), json!(0.3));
        values.insert("insert_mark".into(), json!(mark));
        values
    }

    #[test]
    fn a_column_without_a_mark_has_no_plan_of_its_own() {
        let mut values = values("axes");
        values.remove("insert_mark");
        assert!(column_plan(&[], [0.0; 3], &values, 1.0).is_none());
    }

    #[test]
    fn an_axes_mark_is_two_lines_through_the_insert_point() {
        let plan = column_plan(&[], [1000.0, 2000.0, 0.0], &values("axes"), 1.0).expect("a plan");
        assert_eq!(plan.curves.len(), 2);
    }

    #[test]
    fn a_cross_mark_is_two_diagonals_and_a_circle_mark_is_one_circle() {
        let cross = column_plan(&[], [0.0; 3], &values("cross"), 1.0).expect("a plan");
        assert_eq!(cross.curves.len(), 2);
        let circle = column_plan(&[], [0.0; 3], &values("circle"), 1.0).expect("a plan");
        assert_eq!(circle.curves.len(), 1);
    }
}

#[cfg(test)]
mod unit_round_trip_tests {
    use super::*;

    /// A path is stored in metres, as OPO takes it, and turned back into the model's unit when it
    /// is built again: the same points come back in a millimetre model and in a metre model.
    #[test]
    fn a_stored_path_turns_back_to_the_points_it_was_drawn_with_in_both_units() {
        let drawn: [Point; 2] = [[2000.0, 1000.0, 0.0], [2000.0, 1000.0, 2700.0]];
        for unit in [1.0, 1000.0] {
            let stored = drawn.map(|p| p.map(|v| v * unit / MM));
            let back = stored.map(|p| p.map(|v| v * MM / unit));
            for (a, b) in back.iter().zip(drawn.iter()) {
                for (x, y) in a.iter().zip(b.iter()) {
                    assert!((x - y).abs() < 1e-9, "unit {unit}: {back:?}");
                }
            }
        }
    }
}

#[cfg(test)]
mod newest_beam_tests {
    use super::*;

    fn beam_volume(unit: f64, points: [Point; 2]) -> f64 {
        let section = Section {
            profile: "rectangle",
            width: 200.0,
            depth: 400.0,
            justification_h: "centre",
            justification_v: "centre",
            roll: 0.0,
            mirror: false,
            load_bearing: true,
        };
        let mut values = section.values();
        values.extend(newest_values(Kind::Beam));
        let solids = solids(Kind::Beam, points, &values, unit).expect("a beam");
        solids.iter().map(|b| b.volume().expect("a solid")).sum()
    }

    #[test]
    fn a_new_beam_of_200_by_400_mm_four_metres_long_is_0_32_cubic_metres_in_a_millimetre_model() {
        let volume = beam_volume(1.0, [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
        assert!((volume - 3.2e8).abs() < 3.2e8 * 1e-6, "{volume}");
    }

    #[test]
    fn a_new_beam_of_200_by_400_mm_four_metres_long_is_0_32_cubic_metres_in_a_metre_model() {
        let volume = beam_volume(1000.0, [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]);
        assert!((volume - 0.32).abs() < 0.32 * 1e-6, "{volume}");
    }
}
