//! Stairs (spec `docs/specs/stairs.md`): OPO's straight, L-shaped and walkline stair templates,
//! built into Curva as the slab is.
//!
//! A stair object keeps the points it was drawn through as the input [`PATH`], in the model's
//! unit. A straight or L-shaped stair is built in its own frame (origin at the first point,
//! x along the first flight, y across it, the stair centred on y) and turned and moved to where
//! it stands; a walkline stair takes its whole path, relative to the first point.

use crate::convert::{self, MM, Report};
use crate::walls::{Detail, WallError, cached, failed, put_in_place};
use curva_document::Shape;
use curva_document::annotation::{Text, TextAlign};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{OpoObject, Rebuilt};
use curva_document::plan::{Level, PlanCurve, PlanData, PlanRole, PlanText};
use curva_kernel::{Body, Curve, Point};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;

pub use curva_document::opo::PATH;

/// The notice for a stair made without its plan, which OPO could not give.
const PLAN_NOT_MADE: &str = "ui.stair_plan_not_made";

/// The type key of the straight stair.
pub const STRAIGHT: &str = "stair-straight";
/// The type key of the L-shaped stair, two flights at right angles round a quarter landing.
pub const L_SHAPED: &str = "stair-l-shaped";
/// The type key of the stair along a walkline of any number of segments.
pub const WALKLINE: &str = "stair-walkline";
/// The type key of the spiral stair. It waits for the engine: its `cut_height` needs a newer opo-rs.
pub const SPIRAL: &str = "stair-spiral";
/// The type key of the curved stair, along a walkline of lines and arcs.
pub const CURVED: &str = "stair-curved";
/// The type key of the U-shaped stair: two flights and a landing turned round, along a straight run.
pub const U_SHAPED: &str = "stair-u-shaped";

/// Whether `opo_type` is one of the stairs.
#[must_use]
pub fn is_stair(opo_type: &str) -> bool {
    matches!(
        opo_type,
        STRAIGHT | L_SHAPED | WALKLINE | SPIRAL | CURVED | U_SHAPED
    )
}

/// The OPO library's stairs and the railing they nest (CC0-1.0; see `assets/README.md`).
const OBJECTS: [(&str, &[u8]); 7] = [
    (
        "railing-guard",
        include_bytes!("../assets/stairs/library/objects/railing-guard/object.ifcx"),
    ),
    (
        STRAIGHT,
        include_bytes!("../assets/stairs/library/objects/stair-straight/object.ifcx"),
    ),
    (
        L_SHAPED,
        include_bytes!("../assets/stairs/library/objects/stair-l-shaped/object.ifcx"),
    ),
    (
        WALKLINE,
        include_bytes!("../assets/stairs/library/objects/stair-walkline/object.ifcx"),
    ),
    (
        U_SHAPED,
        include_bytes!("../assets/stairs/library/objects/stair-u-shaped/object.ifcx"),
    ),
    (
        CURVED,
        include_bytes!("../assets/stairs/library/objects/stair-curved/object.ifcx"),
    ),
    (
        SPIRAL,
        include_bytes!("../assets/stairs/library/objects/stair-spiral/object.ifcx"),
    ),
];

struct Stairs {
    library: Library,
    objects: Vec<(&'static str, Object)>,
}

/// The built-in stairs, loaded once. They share one library folder, since a stair nests the
/// railing object by its place in the library.
fn stairs() -> Result<&'static Stairs, WallError> {
    static STAIRS: OnceLock<Stairs> = OnceLock::new();
    cached(&STAIRS, || {
        let fingerprint = OBJECTS.iter().fold(0u64, |h, (name, bytes)| {
            h.rotate_left(7)
                ^ crate::walls::fingerprint(bytes)
                ^ crate::walls::fingerprint(name.as_bytes())
        });
        let root: PathBuf = std::env::temp_dir()
            .join(format!("curva-opo-stairs-{}", env!("CARGO_PKG_VERSION")))
            .join(format!("{fingerprint:016x}"));
        for (name, bytes) in OBJECTS {
            let folder = root.join("library").join("objects").join(name);
            std::fs::create_dir_all(&folder).map_err(failed)?;
            put_in_place(&folder, &folder.join("object.ifcx"), bytes)?;
        }
        let library = Library::new(&root);
        let mut objects = Vec::new();
        for (name, _) in OBJECTS.iter().filter(|(name, _)| is_stair(name)) {
            let folder = root.join("library").join("objects").join(name);
            let mut attempt = 0;
            let object = loop {
                match library.load(&folder) {
                    Ok(object) => break object,
                    Err(_) if attempt < 4 => {
                        attempt += 1;
                        std::thread::sleep(std::time::Duration::from_millis(20 * attempt));
                    }
                    Err(error) => return Err(failed(error)),
                }
            };
            objects.push((*name, object));
        }
        Ok(Stairs { library, objects })
    })
}

/// The built-in stair type, with the library its railings come from.
pub(crate) fn stair_type(opo_type: &str) -> Result<(&'static Library, &'static Object), WallError> {
    let stairs = stairs()?;
    stairs
        .objects
        .iter()
        .find(|(name, _)| *name == opo_type)
        .map(|(_, object)| (&stairs.library, object))
        .ok_or_else(|| WallError(format!("{opo_type} is not a stair")))
}

/// A stair's own settings.
pub type Values = Map<String, Value>;

/// The railing switches OPO reads, on the left, right, outer or inner side of a stair.
const RAILING_SWITCHES: [&str; 4] = [
    "railing_left",
    "railing_right",
    "railing_outer",
    "railing_inner",
];

/// The values of a stair with its railings left out: the preview, which is built on each move,
/// leaves them out, and the finished stair keeps them. Railings take most of the time to build.
#[must_use]
pub fn without_railings(values: &Values) -> Values {
    let mut plain = values.clone();
    for key in RAILING_SWITCHES {
        plain.insert(key.to_owned(), json!(false));
    }
    plain
}

/// The size a stair is drawn at, for the settings it keeps: its rise, and its going when the
/// drawn run does not set it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    /// The total rise from the floor below to the floor above, in millimetres.
    pub rise: f64,
    /// The width, in millimetres.
    pub width: f64,
    /// The going of each tread, in millimetres, or `None` to share the drawn run between the
    /// treads.
    pub going: Option<f64>,
}

/// The largest riser the stairs are built with, in millimetres: OPO's own default.
pub const MAX_RISER: f64 = 180.0;

/// How the corners of a stair that turns are made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// A landing where the stair turns.
    Default,
    /// Winders: treads fanned round the corner, with one at its centre.
    Balanced,
}

/// The settings of a stair of this size, in OPO's names (lengths in metres): only what differs
/// from the type's own, and always the rise, since a stair is drawn between heights.
#[must_use]
pub fn values(size: Size, style: Style, turn_left: Option<bool>) -> Values {
    let mut values = Map::new();
    values.insert("rise_mode".to_owned(), json!("value"));
    values.insert("rise_value".to_owned(), json!(size.rise / MM));
    // A stair along a walkline takes its width as the two sides of the line.
    values.insert("width".to_owned(), json!(size.width / MM));
    values.insert("left_width".to_owned(), json!(size.width / MM / 2.0));
    values.insert("right_width".to_owned(), json!(size.width / MM / 2.0));
    if let Some(going) = size.going {
        values.insert("going_mode".to_owned(), json!("fixed"));
        values.insert("going".to_owned(), json!(going / MM));
    }
    if style == Style::Balanced {
        values.insert("corner".to_owned(), json!("winders"));
        values.insert("corners".to_owned(), json!("winders"));
    } else {
        values.insert("corner".to_owned(), json!("landing"));
        values.insert("corners".to_owned(), json!("landings"));
    }
    if let Some(left) = turn_left {
        values.insert(
            "turn".to_owned(),
            json!(if left { "left" } else { "right" }),
        );
    }
    values
}

/// The settings that belong to `opo_type`: a template ignores none it does not have, so the ones
/// of another are taken out.
fn own_values(opo_type: &str, values: &Values) -> Values {
    let stairs = stairs();
    let known: Vec<String> = stairs
        .ok()
        .and_then(|s| s.objects.iter().find(|(name, _)| *name == opo_type))
        .map(|(_, object)| object.parameters().into_iter().map(|p| p.name).collect())
        .unwrap_or_default();
    values
        .iter()
        .filter(|(name, _)| known.contains(name))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

/// The frame a stair is built in: where its first point is, and the angle of its first flight.
fn frame(path: &[Point]) -> Result<(Point, f64), WallError> {
    let [a, b] = [path.first(), path.get(1)]
        .map(|p| p.ok_or_else(|| WallError("a stair needs two points".into())));
    let (a, b) = (a?, b?);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    if dx.hypot(dy) < 1e-9 {
        return Err(WallError("a stair needs two different points".into()));
    }
    Ok((*a, dy.atan2(dx)))
}

/// OPO's stair for this path and these settings; `unit` is the model's unit in millimetres.
fn evaluate(
    opo_type: &str,
    path: &[Point],
    values: &Values,
    unit: f64,
) -> Result<Evaluated<'static>, WallError> {
    let (library, object) = stair_type(opo_type)?;
    let (origin, _) = frame(path)?;
    let mut inputs = Map::new();
    if opo_type == WALKLINE {
        // The walkline as drawn, from its first point, in metres.
        let points: Vec<Value> = path
            .iter()
            .map(|p| {
                json!([
                    (p[0] - origin[0]) * unit / MM,
                    (p[1] - origin[1]) * unit / MM
                ])
            })
            .collect();
        inputs.insert("walkline".to_owned(), Value::Array(points));
    }
    let mut own = own_values(opo_type, values);
    if opo_type == STRAIGHT && !own.contains_key("going") {
        // Typed going: none, so the run is the path, shared between the treads. OPO would
        // otherwise take its step rule (2R + G), which overshoots the path.
        let rise = own.get("rise_value").and_then(Value::as_f64).unwrap_or(0.0);
        let flush = own
            .get("last_tread_flush")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let risers = (rise / (MAX_RISER / MM)).ceil().max(2.0);
        let treads = if flush { risers - 1.0 } else { risers };
        let [a, b] = [path.first(), path.last()];
        if let (Some(a), Some(b)) = (a, b) {
            let length = (b[0] - a[0]).hypot(b[1] - a[1]) * unit / MM;
            own.insert("going_mode".to_owned(), json!("fixed"));
            own.insert("going".to_owned(), json!(length / treads));
        }
    }
    object
        .evaluate(library, &own, &inputs, None)
        .map_err(failed)
}

/// One value OPO derives for the stair, such as `risers`, `riser`, `tread_going` or `step_rule`
/// (lengths in metres).
///
/// # Errors
///
/// When the stair cannot be evaluated or has no such value.
pub fn value(
    opo_type: &str,
    path: &[Point],
    values: &Values,
    unit: f64,
    name: &str,
) -> Result<Value, WallError> {
    evaluate(opo_type, path, values, unit)?
        .value(name)
        .map_err(failed)
}

/// Where a stair stands: its first point, raised by its `base_offset`, and the angle of its first
/// flight (zero for a walkline stair, which is built in the drawing's own directions).
pub(crate) fn frame_of(
    opo_type: &str,
    path: &[Point],
    values: &Values,
    unit: f64,
) -> Result<(Point, f64), WallError> {
    let (mut origin, angle) = frame(path)?;
    // A stair set above or below its floor (its `base_offset`, in metres, as a wall's).
    origin[2] += values
        .get("base_offset")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        * MM
        / unit;
    Ok((origin, if opo_type == WALKLINE { 0.0 } else { angle }))
}

/// The solids of a stair, in the model's unit, where they stand: the first point of `path` is its
/// first riser, its height the stair's bottom. `values` are the stair's own settings.
///
/// # Errors
///
/// When the path is not one OPO accepts, or a solid cannot be made.
pub fn solids(
    opo_type: &str,
    path: &[Point],
    values: &Values,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    let evaluated = evaluate(opo_type, path, values, unit)?;
    let (origin, angle) = frame_of(opo_type, path, values, unit)?;
    let to_model = model_map(origin, angle, unit);
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        if let Some(body) = convert::body(&part.body, &mut report).map_err(failed)? {
            solids.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(solids)
}

/// The map from OPO's stair frame, in millimetres, to the model's frame, in its unit. Rows are the
/// images of x, y and z, then the move, as for [`Body::transformed`].
fn model_map(origin: Point, angle: f64, unit: f64) -> [[f64; 4]; 4] {
    let (sin, cos) = angle.sin_cos();
    let k = 1.0 / unit;
    [
        [cos * k, sin * k, 0.0, 0.0],
        [-sin * k, cos * k, 0.0, 0.0],
        [0.0, 0.0, k, 0.0],
        [origin[0], origin[1], origin[2], 1.0],
    ]
}

/// A point under a map from [`model_map`]: a row times the map.
fn apply_map(map: [[f64; 4]; 4], p: Point) -> Point {
    let mut out = [0.0; 3];
    for (j, value) in out.iter_mut().enumerate() {
        *value = p[0] * map[0][j] + p[1] * map[1][j] + p[2] * map[2][j] + map[3][j];
    }
    out
}

/// What a plan symbol of OPO's is, from its class. The dashed overhead treads are `hidden`.
fn role_of(class: Option<&str>) -> PlanRole {
    match class {
        Some("cut") => PlanRole::Cut,
        Some("hidden") => PlanRole::Hidden,
        Some("projected") => PlanRole::Projected,
        _ => PlanRole::Symbol,
    }
}

/// The plan of a stair in the model's frame: OPO's own plan symbols at medium detail (the cut
/// treads, the break line, the walkline with its arrow), as the object gives them. Text the object
/// draws (the arrow's UP or DN) is not in OPO's plan symbols yet, so it is not here.
pub fn plan_curves(
    opo_type: &str,
    path: &[Point],
    values: &Values,
    unit: f64,
) -> Result<Vec<PlanCurve>, WallError> {
    let evaluated = evaluate(opo_type, path, values, unit)?;
    let (origin, angle) = frame_of(opo_type, path, values, unit)?;
    let to_model = model_map(origin, angle, unit);
    let mut plan = Vec::new();
    for item in evaluated
        .plan_symbols(Detail::Medium.lod())
        .map_err(failed)?
    {
        let role = role_of(item.class.as_deref());
        let category = item.role.clone().unwrap_or_else(|| "symbol".to_owned());
        for nurbs in &item.curves {
            let curve = convert::curve(nurbs).map_err(failed)?;
            let points: Vec<Point> = curve
                .sample()
                .map_err(failed)?
                .into_iter()
                .map(|p| apply_map(to_model, p))
                .collect();
            let curve = Curve::polyline(points, false).map_err(failed)?;
            plan.push(PlanCurve {
                curve,
                role,
                category: category.clone(),
                level: Level::Medium,
                hatch: None,
            });
        }
    }
    Ok(plan)
}

/// The height on paper of a stair's plan text, in millimetres.
const PLAN_TEXT_PAPER_MM: f64 = 2.5;

/// The text a stair's plan draws: its UP, at the start of the walkline and 150 mm to its left,
/// reading along the stair. Curva places it until OPO gives its label, which the plan symbols do
/// not carry yet (opo-format/opo-rs#200).
#[must_use]
pub fn plan_texts(path: &[Point], unit: f64) -> Vec<PlanText> {
    let Some((a, (x, y))) = path.first().zip(run_axes(path)) else {
        return Vec::new();
    };
    // 150 mm in the model's units: a model unit is `unit` millimetres.
    let side = 150.0 / unit;
    let origin = [a[0] + y[0] * side, a[1] + y[1] * side, a[2]];
    vec![PlanText {
        text: Text {
            content: "UP".to_owned(),
            origin,
            x,
            y,
            height: PLAN_TEXT_PAPER_MM,
            font: None,
            align: TextAlign::default(),
            style: 0,
        },
        role: PlanRole::Symbol,
        category: "symbol".to_owned(),
        level: Level::Medium,
    }]
}

/// The plan setting that numbers the treads, and the number the first one gets. They are not OPO's
/// inputs: OPO's own values are filtered before it sees them.
pub const PLAN_NUMBERS: &str = "plan_numbers";
/// The plan setting for the number of the first tread.
pub const PLAN_FIRST_NUMBER: &str = "plan_first_number";

/// Sets a stair's values to number its treads, the first one `first`.
pub fn set_plan_numbers(values: &mut Values, first: f64) {
    values.insert(PLAN_NUMBERS.to_owned(), json!(true));
    values.insert(PLAN_FIRST_NUMBER.to_owned(), json!(first));
}

/// The unit direction along a stair's first run, and the direction to its left, or `None` for a
/// run with no length.
fn run_axes(path: &[Point]) -> Option<(Point, Point)> {
    let (a, b) = (path.first()?, path.get(1)?);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length < 1e-9 {
        return None;
    }
    let x = [dx / length, dy / length, 0.0];
    Some((x, [-x[1], x[0], 0.0]))
}

/// The number of each tread of a stair, as plan text: at the middle of the tread on its centre
/// line, counting on from the first number. Only a straight stair's treads are numbered: a turned
/// stair's flights are not built as flights yet.
pub fn plan_numbers(
    opo_type: &str,
    path: &[Point],
    values: &Values,
    unit: f64,
) -> Result<Vec<PlanText>, WallError> {
    let on = values
        .get(PLAN_NUMBERS)
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let Some((x, y)) = run_axes(path) else {
        return Ok(Vec::new());
    };
    if !on || opo_type != STRAIGHT {
        return Ok(Vec::new());
    }
    let first = values
        .get(PLAN_FIRST_NUMBER)
        .and_then(Value::as_f64)
        .unwrap_or(1.0);
    let evaluated = evaluate(opo_type, path, values, unit)?;
    let (origin, angle) = frame_of(opo_type, path, values, unit)?;
    let to_model = model_map(origin, angle, unit);
    let starts = evaluated.value("tread_x").map_err(failed)?;
    let goings = evaluated.value("tread_d").map_err(failed)?;
    let (Some(starts), Some(goings)) = (starts.as_array(), goings.as_array()) else {
        return Ok(Vec::new());
    };
    let mut texts = Vec::new();
    for (index, (start, going)) in starts.iter().zip(goings).enumerate() {
        let (Some(start), Some(going)) = (start.as_f64(), going.as_f64()) else {
            continue;
        };
        // OPO's expressions are in metres and its plan in millimetres: the tread's middle, on its
        // centre line, in the model's units.
        let middle = apply_map(to_model, [(start + going / 2.0) * 1000.0, 0.0, 0.0]);
        texts.push(PlanText {
            text: Text {
                content: format!("{:.0}", first + index as f64),
                origin: middle,
                x,
                y,
                height: PLAN_TEXT_PAPER_MM,
                font: None,
                align: TextAlign::Centre,
                style: 0,
            },
            role: PlanRole::Symbol,
            category: "symbol".to_owned(),
            level: Level::Medium,
        });
    }
    Ok(texts)
}

/// Rebuilds each stair of `ids`, adding its copy to `out`, or its id and the reason to `failed`.
pub(crate) fn rebuild_each(
    doc: &curva_document::Document,
    ids: &[u64],
    unit: f64,
    out: &mut Vec<Rebuilt>,
    failed: &mut Vec<(Vec<u64>, String)>,
) {
    for &id in ids {
        let made = doc.opo_object(id).map(|object| rebuild(id, object, unit));
        match made {
            Some(Ok(made)) => out.push(made),
            Some(Err(error)) => failed.push((vec![id], error.to_string())),
            None => {}
        }
    }
}

/// A stair object's copy, as the document keeps it.
fn rebuild(id: u64, object: &OpoObject, unit: f64) -> Result<Rebuilt, WallError> {
    let path = object
        .inputs
        .get(PATH)
        .filter(|path| path.len() >= 2)
        .ok_or_else(|| WallError(format!("stair {id} has no path")))?;
    let shapes = solids(&object.opo_type, path, &object.values, unit)?
        .into_iter()
        .map(Shape::Body)
        .collect();
    // The plan is extra: if OPO cannot give it, the stair is still made, without its plan, and
    // the log says why.
    let plan = match plan_of(&object.opo_type, path, &object.values, unit) {
        Ok(plan) => Some(plan),
        Err(error) => {
            let log = format!("stair {id}: its plan was not made: {error}");
            curva_document::log_file::say(PLAN_NOT_MADE, Vec::new(), &log);
            None
        }
    };
    Ok(Rebuilt {
        object: id,
        key: format!("stair {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan,
    })
}

/// A stair's plan: its curves from OPO's plan symbols, and its texts (the UP, and the tread
/// numbers when they are on).
fn plan_of(
    opo_type: &str,
    path: &[Point],
    values: &Values,
    unit: f64,
) -> Result<PlanData, WallError> {
    let curves = plan_curves(opo_type, path, values, unit)?;
    let mut texts = plan_texts(path, unit);
    texts.extend(plan_numbers(opo_type, path, values, unit)?);
    Ok(PlanData {
        curves,
        texts,
        ..PlanData::default()
    })
}

#[cfg(test)]
#[path = "stairs_tests.rs"]
mod tests;

/// The settings of a spiral stair, in OPO's names (lengths in metres): its rise, its outer and
/// column diameters, and its turn, counter-clockwise or clockwise. `outer_mm` is the whole
/// diameter, so the radius is half of it.
#[must_use]
pub fn spiral_values(
    rise_mm: f64,
    outer_mm: f64,
    column_mm: Option<f64>,
    counter_clockwise: bool,
) -> Values {
    let mut values = Map::new();
    values.insert("rise_mode".to_owned(), json!("value"));
    values.insert("rise_value".to_owned(), json!(rise_mm / MM));
    values.insert("outer_diameter".to_owned(), json!(outer_mm / MM));
    if let Some(column) = column_mm {
        values.insert("column_diameter".to_owned(), json!(column / MM));
    }
    values.insert(
        "direction".to_owned(),
        json!(if counter_clockwise { "ccw" } else { "cw" }),
    );
    values
}

#[cfg(test)]
mod spiral_tests {
    use super::{SPIRAL, is_stair, spiral_values};

    #[test]
    fn a_spiral_takes_its_diameters_in_metres_and_its_turn() {
        let values = spiral_values(3000.0, 1800.0, Some(200.0), false);
        assert_eq!(values["rise_value"], 3.0);
        assert_eq!(values["outer_diameter"], 1.8);
        assert_eq!(values["column_diameter"], 0.2);
        assert_eq!(values["direction"], "cw");
    }

    #[test]
    fn the_spiral_is_one_of_the_stairs() {
        assert!(is_stair(SPIRAL));
    }
}

/// The outer diameter of a spiral stair set by its centre and its edge pick, in millimetres: the
/// typed diameter when one is given, otherwise twice the distance from the centre to the edge.
#[must_use]
pub fn spiral_diameter(centre: Point, edge: Point, typed_mm: Option<f64>, unit: f64) -> f64 {
    typed_mm.unwrap_or_else(|| 2.0 * (edge[0] - centre[0]).hypot(edge[1] - centre[1]) * unit)
}

#[cfg(test)]
mod spiral_diameter_tests {
    use super::spiral_diameter;

    #[test]
    fn the_edge_pick_gives_twice_its_distance_from_the_centre() {
        assert!(
            (spiral_diameter([0.0, 0.0, 0.0], [0.9, 0.0, 0.0], None, 1000.0) - 1800.0).abs() < 1e-9
        );
    }

    #[test]
    fn a_typed_diameter_wins_over_the_edge_pick() {
        assert_eq!(
            spiral_diameter([0.0, 0.0, 0.0], [0.9, 0.0, 0.0], Some(1500.0), 1000.0),
            1500.0
        );
    }
}

/// A piece of a walkline: its start, a point on it and its end. Three points make a true arc
/// through them, or a straight line when they lie in line.
pub type Piece = [Point; 3];

/// The points a walkline is stored as, for pieces that follow one another: the first start, then
/// each piece's middle and end. `None` when there is no piece.
#[must_use]
pub fn pieces_to_points(pieces: &[Piece]) -> Option<Vec<Point>> {
    let first = pieces.first()?;
    let mut points = vec![first[0]];
    for [_, middle, end] in pieces {
        points.push(*middle);
        points.push(*end);
    }
    Some(points)
}

/// The pieces of a walkline stored as points, as [`pieces_to_points`] writes them. The points are
/// an odd number, at least three; anything else is `None`.
#[must_use]
pub fn points_to_pieces(points: &[Point]) -> Option<Vec<Piece>> {
    if points.len() < 3 || points.len() % 2 == 0 {
        return None;
    }
    Some(
        points
            .windows(3)
            .step_by(2)
            .map(|w| [w[0], w[1], w[2]])
            .collect(),
    )
}

#[cfg(test)]
mod walkline_tests {
    use super::{Piece, pieces_to_points, points_to_pieces};

    /// The centre and radius of the circle through three points in plan.
    fn circle_of(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> ([f64; 2], f64) {
        let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
        let sq = |p: [f64; 3]| p[0] * p[0] + p[1] * p[1];
        let ux = (sq(a) * (b[1] - c[1]) + sq(b) * (c[1] - a[1]) + sq(c) * (a[1] - b[1])) / d;
        let uy = (sq(a) * (c[0] - b[0]) + sq(b) * (a[0] - c[0]) + sq(c) * (b[0] - a[0])) / d;
        ([ux, uy], (a[0] - ux).hypot(a[1] - uy))
    }

    #[test]
    fn an_arc_stored_as_points_comes_back_with_its_centre_and_radius() {
        let arc: Piece = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let points = pieces_to_points(&[arc]).expect("one piece");
        assert_eq!(points.len(), 3);
        let back = points_to_pieces(&points).expect("an odd number of points");
        let ([cx, cy], r) = circle_of(back[0][0], back[0][1], back[0][2]);
        assert!(cx.abs() < 1e-9 && cy.abs() < 1e-9, "centre at the origin");
        assert!((r - 1.0).abs() < 1e-9, "radius 1");
    }

    #[test]
    fn two_pieces_share_their_join_point() {
        let a: Piece = [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [2.0, 0.0, 0.0]];
        let b: Piece = [[2.0, 0.0, 0.0], [3.0, -1.0, 0.0], [4.0, 0.0, 0.0]];
        let points = pieces_to_points(&[a, b]).expect("two pieces");
        assert_eq!(points.len(), 5);
        let back = points_to_pieces(&points).expect("five points");
        assert_eq!(back[1][0], back[0][2]);
    }

    #[test]
    fn an_even_number_of_points_or_fewer_than_three_is_refused() {
        assert!(points_to_pieces(&[[0.0; 3], [1.0; 3]]).is_none());
        assert!(points_to_pieces(&[[0.0; 3], [1.0; 3], [2.0; 3], [3.0; 3]]).is_none());
        assert!(pieces_to_points(&[]).is_none());
    }
}

/// The pieces of a picked curve for a curved stair's walkline: each line or arc of it, as its start,
/// its middle and its end, in order. A curve of anything but lines and arcs is refused in plain
/// words, and so is one whose pieces do not join.
///
/// # Errors
///
/// When the curve is not made of lines and arcs, or its pieces do not join.
pub fn curve_pieces(curve: &Curve) -> Result<Vec<Piece>, &'static str> {
    let parts = curve.exploded().unwrap_or_else(|| vec![curve.clone()]);
    let mut pieces: Vec<Piece> = Vec::new();
    for part in &parts {
        if !matches!(part, Curve::Line { .. } | Curve::Arc { .. }) {
            return Err(
                "a curved stair follows lines and arcs only, and this curve has another kind",
            );
        }
        let three = part
            .divided(2)
            .map_err(|_| "this curve could not be read as lines and arcs")?;
        let [start, middle, end] = three[..] else {
            return Err("this curve could not be read as lines and arcs");
        };
        if let Some(previous) = pieces.last() {
            let gap = (previous[2][0] - start[0]).hypot(previous[2][1] - start[1]);
            if gap > 1e-6 {
                return Err("the pieces of this curve do not join");
            }
        }
        pieces.push([start, middle, end]);
    }
    if pieces.is_empty() {
        return Err("this curve has no lines or arcs");
    }
    Ok(pieces)
}

#[cfg(test)]
mod curve_piece_tests {
    use super::curve_pieces;
    use curva_kernel::Curve;

    #[test]
    fn a_line_is_one_piece_with_its_middle() {
        let line = Curve::line([0.0, 0.0, 0.0], [2.0, 0.0, 0.0]).expect("a line");
        let pieces = curve_pieces(&line).expect("a line is allowed");
        assert_eq!(pieces.len(), 1);
        assert!((pieces[0][1][0] - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_circle_is_refused_in_plain_words() {
        let circle = Curve::circle([0.0, 0.0, 0.0], 1.0).expect("a circle");
        assert!(curve_pieces(&circle).is_err());
    }
}
