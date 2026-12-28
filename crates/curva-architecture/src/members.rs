//! Columns and beams (spec `docs/specs/columns-and-beams.md`, step 1): OPO's `IfcColumn` and
//! `IfcBeam` class templates, the `linear` archetype, a profile swept along a path of two 3D
//! points. Built into Curva as the wall and the slab are; Curva does not change OPO.
//!
//! The path is the member's axis: a beam runs from its first point to its second, a column
//! stands on its first point and reaches up to its second. The stored path is in the model's
//! unit, as every other stored point is (`PATH`); only `path` below turns it into OPO's metres.

use crate::convert::{self, MM, Report};
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_document::plan::{Level, PlanCurve, PlanData, PlanRole};
use curva_kernel::{Body, Curve, Point};
use geo::{Area, BooleanOps, Coord, LineString, MultiPolygon, Polygon};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};

/// The type key of the built-in beam.
pub const BEAM_TYPE: &str = "IfcBeam";
/// The type key of the built-in column.
pub use curva_document::opo::COLUMN_TYPE;

/// The name of the input that holds the member's path: its two points in the model's unit, as
/// the commands write them, `member_of` and the IFC export read them, and `rebuild` builds from
/// them. Saved files hold them so (a `.curva` record and a `.3dm` record are the object's JSON).
pub const PATH: &str = "path";

/// The library profiles a column or beam may take, as the commands and Properties name them, with
/// OPO's own name for each (`profile_kind`).
pub const PROFILES: [(&str, &str); 5] = [
    ("Rectangle", "rectangle"),
    ("Circle", "circle"),
    ("IBeam", "i_section"),
    ("RectangularHollow", "rect_hollow"),
    ("CircularHollow", "circ_hollow"),
];

/// The OPO library's beam (class template `IfcBeam`, CC0-1.0).
const BEAM_OBJECT: &[u8] = include_bytes!("../assets/IfcBeam/object.ifcx");

/// The I-section thicknesses of the IfcBeam type, in metres: the solid is built with them (the
/// type's defaults in its asset), and the IFC export falls back to them. The test below checks the
/// asset still holds these values.
pub const I_WEB_M: f64 = 0.008;
/// See [`I_WEB_M`].
pub const I_FLANGE_M: f64 = 0.012;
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
    let grid = crate::member_cuts::BeamGrid::of(doc);
    for &id in ids {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        let own = match object.own_profile {
            None => None,
            Some(profile) => match doc.own_profile(profile) {
                Some(found) => Some(found),
                None => {
                    let reason = format!("member {id}'s profile is no longer in the document");
                    failed.push((vec![id], reason));
                    continue;
                }
            },
        };
        // A column that follows an object takes its height from the object's underside under its
        // foot; a beam takes each end's height the same way. The rest of the rebuild is the same.
        let followed;
        let object = match object.follows {
            Some(target) if object.opo_type == COLUMN_TYPE => {
                match crate::column_follow::column_follow_height(doc.state(), target, object, unit)
                {
                    Some(top) => {
                        let mut copy = object.clone();
                        copy.values.insert("height".into(), json!(top / MM));
                        followed = copy;
                        &followed
                    }
                    None => object,
                }
            }
            Some(target) if object.opo_type == BEAM_TYPE => {
                match crate::column_follow::beam_follow_path(doc.state(), target, object, unit) {
                    Some(path) => {
                        let mut copy = object.clone();
                        copy.inputs.insert(PATH.to_owned(), path);
                        followed = copy;
                        &followed
                    }
                    None => object,
                }
            }
            _ => object,
        };
        match rebuild(id, object, unit, &grid, own) {
            Ok(made) => out.push(made),
            Err(error) => failed.push((vec![id], error.to_string())),
        }
    }
}

/// The solids of a member: its own profile's extrusion when it names one, else OPO's.
fn member_solids(
    kind: Kind,
    own: Option<&curva_document::OwnProfile>,
    points: [Point; 2],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    match own {
        Some(profile) => crate::own_body::solids_with(profile, points, unit, values),
        None => solids(kind, points, values, unit),
    }
}

/// A column's or beam's copy, as the document keeps it. `own` is the profile it names, if any.
fn rebuild(
    id: u64,
    object: &curva_document::opo::OpoObject,
    unit: f64,
    grid: &crate::member_cuts::BeamGrid,
    own: Option<&curva_document::OwnProfile>,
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
    // A beam is built with the mitres its neighbours give it, and keyed by them.
    let (key, values) = if kind == Kind::Beam {
        crate::member_cuts::built_corners(grid, id, &[path[0], path[1]], &object.values)
    } else {
        (format!("member {id}"), object.values.clone())
    };
    // A curved beam is built as a run of straight pieces along its sampled arc; its path, and so
    // its cuts and joints, stay the chord between its ends.
    let pieces: Vec<[Point; 2]> = match arc_path(object).filter(|_| kind == Kind::Beam) {
        Some(points) => points.windows(2).map(|w| [w[0], w[1]]).collect(),
        None => vec![[path[0], path[1]]],
    };
    let mut shapes: Vec<curva_document::Shape> = Vec::new();
    for piece in pieces {
        shapes.extend(
            member_solids(kind, own, piece, &values, unit)?
                .into_iter()
                .map(curva_document::Shape::Body),
        );
    }
    // A member switched off for plan has no plan data, so it is not drawn in plan; it stays in the
    // model and in every other view. A member with no such value is shown.
    let shown_in_plan = show_in_plan(&values);
    let plan = if !shown_in_plan {
        None
    } else if kind == Kind::Beam {
        Some(beam_plan(&shapes))
    } else {
        column_plan(&shapes, path[0], &values, unit, own.is_some())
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

/// The plan outline of built solids, as curves at plan height: the same outline a placed member
/// is drawn with, so a preview shows the real section, its notch and its holes.
#[must_use]
pub fn outline_curves(shapes: &[curva_document::Shape]) -> Vec<Curve> {
    beam_plan(shapes)
        .curves
        .into_iter()
        .map(|c| c.curve)
        .collect()
}

/// A beam's or column's plan lines: the outline of its built solids seen from above, the union of
/// the projections of their triangles, so an L-shaped or hollow section keeps its real outline and
/// its holes. A column with no mark has no plan of its own.
// A beam cut by the plan's cut plane has its outline on the same lines as its cut fill, so the
// lines do not show twice. A sloped beam cut halfway keeps the rest of itself in plan, which is why
// these lines are not dropped where the beam is cut.
fn beam_plan(shapes: &[curva_document::Shape]) -> PlanData {
    let mut footprint = MultiPolygon::new(Vec::new());
    for shape in shapes {
        if let curva_document::Shape::Body(body) = shape
            && let Ok(mesh) = body.mesh()
        {
            footprint = footprint.union(&projected(&mesh.positions, &mesh.triangles));
        }
    }
    let curves = footprint
        .0
        .iter()
        .flat_map(|polygon| std::iter::once(polygon.exterior()).chain(polygon.interiors()))
        .flat_map(|ring| ring.0.windows(2).map(|pair| (pair[0], pair[1])))
        .filter_map(|(a, b)| curva_kernel::Curve::line([a.x, a.y, 0.0], [b.x, b.y, 0.0]).ok())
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

/// The union of the triangles' projections on the plan: the shape's silhouette from above, holes
/// included. A triangle with no area in plan, such as a vertical face, adds nothing.
fn projected(positions: &[Point], triangles: &[[u32; 3]]) -> MultiPolygon<f64> {
    let mut all = MultiPolygon::new(Vec::new());
    for tri in triangles {
        let mut ring: Vec<Coord<f64>> = tri
            .iter()
            .map(|&i| {
                let p = positions[i as usize];
                Coord { x: p[0], y: p[1] }
            })
            .collect();
        ring.push(ring[0]);
        let polygon = Polygon::new(LineString::from(ring), Vec::new());
        if polygon.unsigned_area() > 1e-9 {
            all = all.union(&MultiPolygon::new(vec![polygon]));
        }
    }
    all
}

/// A column's plan lines: its insert mark, drawn at the insert point of the column's path. A column
/// with no mark has no plan of its own. The sections are stored in metres,
/// and the mark reaches three quarters of the larger side out, in the model's unit.
fn column_plan(
    shapes: &[curva_document::Shape],
    at: Point,
    values: &Map<String, Value>,
    unit: f64,
    own: bool,
) -> Option<PlanData> {
    let mark = values.get("insert_mark")?.as_str()?;
    let width = values.get("width").and_then(Value::as_f64).unwrap_or(0.0);
    let depth = values.get("depth").and_then(Value::as_f64).unwrap_or(0.0);
    // An own profile is as wide as its drawn outline, not the section values the command kept.
    let reach = if own {
        0.75 * plan_extent(shapes)
    } else {
        0.75 * width.max(depth) * 1000.0 / unit
    };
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

#[cfg(test)]
mod tests {
    /// The `default` of the parameter called `name` anywhere in the asset's JSON.
    fn asset_default(value: &Value, name: &str) -> Option<f64> {
        match value {
            Value::Object(map) => {
                if map.get("name").and_then(Value::as_str) == Some(name)
                    && let Some(default) = map.get("default").and_then(Value::as_f64)
                {
                    return Some(default);
                }
                map.values().find_map(|v| asset_default(v, name))
            }
            Value::Array(items) => items.iter().find_map(|v| asset_default(v, name)),
            _ => None,
        }
    }

    #[test]
    fn the_i_section_thicknesses_the_ifc_falls_back_to_are_the_beam_types_defaults() {
        let asset: Value = serde_json::from_slice(super::BEAM_OBJECT).expect("the asset is JSON");
        assert_eq!(asset_default(&asset, "web_thickness"), Some(super::I_WEB_M));
        assert_eq!(
            asset_default(&asset, "flange_thickness"),
            Some(super::I_FLANGE_M)
        );
    }

    /// A column edited after it was placed is rebuilt at its true height, in a millimetre model and in a
    /// metre model. Its path is stored in the model's unit: 3 m is 3000 in mm and 3 in metres, and
    /// 6 m is 6000 and 6. The rebuild runs through `rebuild_each`, the same path the commands take.
    #[test]
    fn an_edited_column_is_rebuilt_at_its_true_height_in_mm_and_metres() {
        use curva_document::opo::OpoObject;
        use curva_document::{Document, Unit};
        for (unit, scale) in [(Unit::Millimetres, 1000.0), (Unit::Metres, 1.0)] {
            let mut doc = Document::default();
            doc.set_unit(unit, false);
            let model_unit = doc.state().unit.millimetres();
            let id = doc.add_opo(
                OpoObject::new(COLUMN_TYPE)
                    .with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3.0 * scale]])
                    .with_value("profile_kind", json!("rectangle"))
                    .with_value("width", json!(0.3))
                    .with_value("depth", json!(0.2))
                    .with_value("material", json!("Steel")),
            );
            doc.edit_opo(id, |o| {
                o.inputs
                    .insert(PATH.into(), vec![[0.0, 0.0, 0.0], [0.0, 0.0, 6.0 * scale]]);
            });
            let mut out = Vec::new();
            let mut failed = Vec::new();
            rebuild_each(&doc, &[id], model_unit, &mut out, &mut failed);
            assert!(failed.is_empty(), "{failed:?}");
            let shapes = out[0].shapes.as_ref().expect("a rebuilt copy");
            let Shape::Body(body) = &shapes[0] else {
                panic!("a column is a body");
            };
            let (lo, hi) = body.bounds().expect("bounds");
            let height = hi[2] - lo[2];
            let expected = 6.0 * scale;
            assert!(
                (height - expected).abs() < 1e-6 * expected,
                "unit {unit:?}: height {height}, expected {expected}"
            );
        }
    }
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
    fn an_l_section_keeps_its_notch_in_plan() {
        // Two bars: 300 × 50 mm along the bottom and 50 × 250 mm up the left side, 27 500 mm² together.
        // Their union keeps the L and leaves the corner open.
        let positions = vec![
            [0.0, 0.0, 0.0],
            [300.0, 0.0, 0.0],
            [300.0, 50.0, 0.0],
            [0.0, 50.0, 0.0],
            [0.0, 50.0, 0.0],
            [50.0, 50.0, 0.0],
            [50.0, 300.0, 0.0],
            [0.0, 300.0, 0.0],
        ];
        let triangles = vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]];
        let plan = projected(&positions, &triangles);
        assert_eq!(plan.0.len(), 1);
        assert!(plan.0[0].interiors().is_empty());
        assert!(
            (plan.unsigned_area() - 27500.0).abs() < 1e-6,
            "{}",
            plan.unsigned_area()
        );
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
        assert!(column_plan(&[], [0.0; 3], &values, 1.0, false).is_none());
    }

    #[test]
    fn an_axes_mark_is_two_lines_through_the_insert_point() {
        let plan =
            column_plan(&[], [1000.0, 2000.0, 0.0], &values("axes"), 1.0, false).expect("a plan");
        assert_eq!(plan.curves.len(), 2);
    }

    #[test]
    fn a_cross_mark_is_two_diagonals_and_a_circle_mark_is_one_circle() {
        let cross = column_plan(&[], [0.0; 3], &values("cross"), 1.0, false).expect("a plan");
        assert_eq!(cross.curves.len(), 2);
        let circle = column_plan(&[], [0.0; 3], &values("circle"), 1.0, false).expect("a plan");
        assert_eq!(circle.curves.len(), 1);
    }
}

#[cfg(test)]
mod unit_round_trip_tests {
    use super::*;
    use curva_document::opo::OpoObject;
    use curva_document::{Document, Shape, Unit};

    /// The extent of object `id`'s built copy along `axis`, in the model's unit.
    fn extent_of(out: &[curva_document::opo::Rebuilt], id: u64, axis: usize) -> f64 {
        let rebuilt = out.iter().find(|r| r.object == id).expect("a rebuilt copy");
        let shapes = rebuilt.shapes.as_ref().expect("built shapes");
        let Shape::Body(body) = &shapes[0] else {
            panic!("a member is a body");
        };
        let (lo, hi) = body.bounds().expect("bounds");
        hi[axis] - lo[axis]
    }

    /// A 3 m column and a 5 m beam, with their paths stored in the model's unit, keep their length
    /// through a rebuild and through a save and reopen. In a millimetre model the column's path is
    /// 0 to 3000 and the beam's is 0 to 5000, so the column is 3000 high and the beam runs 5000 in
    /// x. In a metre model they are 0 to 3 and 0 to 5, and come back 3 and 5 long.
    #[test]
    fn a_3_m_column_and_a_5_m_beam_keep_their_length_in_mm_and_metres() {
        for (unit, scale) in [(Unit::Millimetres, 1000.0), (Unit::Metres, 1.0)] {
            let mut doc = Document::default();
            doc.set_unit(unit, false);
            let model_unit = doc.state().unit.millimetres();
            let column = doc.add_opo(
                OpoObject::new(COLUMN_TYPE)
                    .with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3.0 * scale]])
                    .with_value("profile_kind", json!("rectangle"))
                    .with_value("width", json!(0.3))
                    .with_value("depth", json!(0.3))
                    .with_value("material", json!("Steel")),
            );
            let beam = doc.add_opo(
                OpoObject::new(BEAM_TYPE)
                    .with_input(PATH, vec![[0.0, 0.0, 0.0], [5.0 * scale, 0.0, 0.0]])
                    .with_value("profile_kind", json!("rectangle"))
                    .with_value("width", json!(0.3))
                    .with_value("depth", json!(0.3))
                    .with_value("material", json!("Steel")),
            );
            // Saved and reopened: the record holds the path as drawn, in the model's unit.
            let saved = doc.opo_object(column).expect("the column");
            let text = serde_json::to_string(saved).expect("the record");
            let reopened: OpoObject = serde_json::from_str(&text).expect("reopened");
            assert_eq!(reopened.inputs[PATH][1], [0.0, 0.0, 3.0 * scale]);
            let mut out = Vec::new();
            let mut failed = Vec::new();
            rebuild_each(&doc, &[column, beam], model_unit, &mut out, &mut failed);
            assert!(failed.is_empty(), "{failed:?}");
            let height = extent_of(&out, column, 2);
            let run = extent_of(&out, beam, 0);
            assert!(
                (height - 3.0 * scale).abs() < 1e-6 * scale,
                "unit {unit:?}: column height {height}, expected {}",
                3.0 * scale
            );
            assert!(
                (run - 5.0 * scale).abs() < 1e-6 * scale,
                "unit {unit:?}: beam run {run}, expected {}",
                5.0 * scale
            );
        }
    }
}

/// The larger of the two sides of the box the shapes' corners fill in plan, in the model's unit.
fn plan_extent(shapes: &[curva_document::Shape]) -> f64 {
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for shape in shapes {
        if let curva_document::Shape::Body(body) = shape
            && let Ok(mesh) = body.mesh()
        {
            for p in &mesh.positions {
                for axis in 0..2 {
                    low[axis] = low[axis].min(p[axis]);
                    high[axis] = high[axis].max(p[axis]);
                }
            }
        }
    }
    (high[0] - low[0]).max(high[1] - low[1]).max(0.0)
}

/// Whether a member is drawn in plan: its `show_in_plan` value, which is true when it is not set.
#[must_use]
pub fn show_in_plan(values: &serde_json::Map<String, serde_json::Value>) -> bool {
    values
        .get("show_in_plan")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true)
}

#[cfg(test)]
mod show_in_plan_tests {
    use super::show_in_plan;
    use serde_json::{Map, Value, json};

    #[test]
    fn a_member_is_in_plan_unless_it_is_switched_off() {
        let mut values: Map<String, Value> = Map::new();
        assert!(show_in_plan(&values), "unset means shown");
        values.insert("show_in_plan".into(), json!(false));
        assert!(!show_in_plan(&values));
        values.insert("show_in_plan".into(), json!(true));
        assert!(show_in_plan(&values));
    }
}

/// How many straight pieces an arc beam is built as: each piece is one straight member, so the arc
/// is drawn as a run of short beams that meet at their ends.
pub const ARC_PIECES: usize = 16;

/// The points of a curved beam's path, sampled from its stored arc, where the object keeps one: the
/// arc goes from the first end of `PATH` to the last, through its middle. An arc that no longer
/// meets the ends (the ends were moved without it) is not used, and the straight path is kept.
#[must_use]
pub fn arc_path(object: &curva_document::opo::OpoObject) -> Option<Vec<Point>> {
    let path = object.inputs.get(PATH)?;
    let [start, end] = [*path.first()?, *path.get(1)?];
    let [curve] = object.curves.get(PATH)?.as_slice() else {
        return None;
    };
    let curva_document::loops::StoredEdge::Arc {
        start: a,
        through,
        end: c,
    } = curve
    else {
        return None;
    };
    let near = |p: &Point, q: &Point| (0..3).all(|i| (p[i] - q[i]).abs() < 1e-3);
    if !near(a, &start) || !near(c, &end) {
        return None;
    }
    sample_arc(*a, *through, *c, ARC_PIECES)
}

/// Points along the circle through three points, from `a` to `c` through `b`, `pieces` pieces long.
/// None where the three points are on one line.
#[must_use]
pub fn sample_arc(a: Point, b: Point, c: Point, pieces: usize) -> Option<Vec<Point>> {
    let sub = |p: Point, q: Point| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let dot = |p: Point, q: Point| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let cross = |p: Point, q: Point| {
        [
            p[1] * q[2] - p[2] * q[1],
            p[2] * q[0] - p[0] * q[2],
            p[0] * q[1] - p[1] * q[0],
        ]
    };
    let scale = |p: Point, k: f64| [p[0] * k, p[1] * k, p[2] * k];
    let ab = sub(b, a);
    let ac = sub(c, a);
    let n = cross(ab, ac);
    let nn = dot(n, n);
    if nn < 1e-12 {
        return None;
    }
    let v = sub(scale(ac, dot(ab, ab)), scale(ab, dot(ac, ac)));
    let centre_offset = scale(cross(v, n), 1.0 / (2.0 * nn));
    let centre = [
        a[0] + centre_offset[0],
        a[1] + centre_offset[1],
        a[2] + centre_offset[2],
    ];
    let radius = dot(centre_offset, centre_offset).sqrt();
    if radius < 1e-9 {
        return None;
    }
    let u = scale(sub(a, centre), 1.0 / radius);
    let nh = scale(n, 1.0 / nn.sqrt());
    let w = cross(nh, u);
    let angle = |p: Point| {
        let d = sub(p, centre);
        dot(d, w).atan2(dot(d, u)).rem_euclid(std::f64::consts::TAU)
    };
    let (ta, tb, tc) = (0.0, angle(b), angle(c));
    let sweep = if tb < tc {
        tc - ta
    } else {
        tc - std::f64::consts::TAU
    };
    let pieces = pieces.max(1);
    let mut out = Vec::with_capacity(pieces + 1);
    for k in 0..=pieces {
        if k == 0 {
            out.push(a);
            continue;
        }
        if k == pieces {
            out.push(c);
            continue;
        }
        let t = sweep * k as f64 / pieces as f64;
        let (s, co) = t.sin_cos();
        out.push([
            centre[0] + radius * (co * u[0] + s * w[0]),
            centre[1] + radius * (co * u[1] + s * w[1]),
            centre[2] + radius * (co * u[2] + s * w[2]),
        ]);
    }
    Some(out)
}

#[cfg(test)]
mod arc_tests {
    use super::*;

    #[test]
    fn a_quarter_arc_samples_on_its_circle_between_its_ends() {
        let points = sample_arc(
            [1000.0, 0.0, 0.0],
            [707.106781, 707.106781, 0.0],
            [0.0, 1000.0, 0.0],
            4,
        )
        .expect("an arc");
        assert_eq!(points.len(), 5);
        assert_eq!(points[0], [1000.0, 0.0, 0.0]);
        assert_eq!(points[4], [0.0, 1000.0, 0.0]);
        for p in &points {
            let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
            assert!((r - 1000.0).abs() < 0.01, "{p:?} is not on the circle");
        }
    }

    #[test]
    fn three_points_on_a_line_give_no_arc() {
        assert!(sample_arc([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], 4).is_none());
    }
}
