//! Curtain walls: OPO's stick curtain wall, built in (spec `docs/specs/curtain-walls.md`, step 1).
//!
//! The stick curtain wall refers to its mullion and panel objects by id, so the three objects are
//! written together under one cache folder, in the layout the references resolve in
//! (`library/objects/<name>/object.ifcx`), and the stick is loaded from there.

use crate::convert::{self, MM, Report};
use crate::walls::{Detail, WallError, cached, failed, fingerprint};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{OpoObject, PATH, Rebuilt};
use curva_document::plan::{Level, PlanCurve, PlanData, PlanRole};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Curve, Point};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The stick curtain wall's object id, as its folder is named.
pub const STICK: &str = "curtain-wall-stick";

/// The type a curtain wall has in the document: the stick, built from its line and settings.
pub const CURTAIN_TYPE: &str = "IfcCurtainWall";

/// The setting that keeps the wall's height, in millimetres. OPO ignores it, as it ignores the
/// other keys Curva keeps with an object.
pub const HEIGHT: &str = "height";

/// The height a curtain wall had before it was extended up to an object, kept so unextend restores
/// it.
pub const HEIGHT_BEFORE: &str = "height_before_extend";

/// A curtain wall height in millimetres as the value it is stored with.
#[must_use]
pub fn height_value(height_mm: f64) -> Value {
    json!(height_mm)
}

/// The setting that keeps the wall's alignment on the drawn line: `Left`, `Centre` or `Right`.
pub const ALIGNMENT: &str = "alignment";

/// The setting that keeps the wall's lean, in degrees, positive towards the front. It is the
/// surface's `lean` input, so it is not a value OPO reads.
pub const LEAN: &str = "lean";

/// The height a new curtain wall gets, in millimetres: the library's storey default of 2700.
pub const DEFAULT_HEIGHT: f64 = 2700.0;

/// The spacing of the mullions along the line, in millimetres, a new curtain wall gets.
pub const DEFAULT_ACROSS: f64 = 1500.0;

/// The height of each row between transoms, in millimetres, a new curtain wall gets.
pub const DEFAULT_UP: f64 = 1200.0;

/// The library's mullion depth, mullion width and module, in metres, used when the values do not
/// give them: the plan is drawn from these.
const MULLION_DEPTH: f64 = 0.15;

/// The glass thickness the stick's default takes, in metres, for placing the frame behind it.
const GLASS_THICKNESS: f64 = 0.032;
const MULLION_WIDTH: f64 = 0.05;

/// The height the plan cuts the wall at, in millimetres above its base. A leaning wall is in a
/// different place there than at its base, so the plan follows its lean at this height.
const PLAN_CUT_MM: f64 = 1350.0;

/// The three objects, by folder name, with their built bytes.
const OBJECTS: [(&str, &[u8]); 3] = [
    (
        "curtain-wall-stick",
        include_bytes!("../assets/curtain-wall/library/objects/curtain-wall-stick/object.ifcx"),
    ),
    (
        "curtain-wall-mullion",
        include_bytes!("../assets/curtain-wall/library/objects/curtain-wall-mullion/object.ifcx"),
    ),
    (
        "curtain-wall-panel",
        include_bytes!("../assets/curtain-wall/library/objects/curtain-wall-panel/object.ifcx"),
    ),
];

/// The built-in stick curtain wall, with the library it refers to, loaded once.
pub fn stick() -> Result<&'static (Library, Object), WallError> {
    static STICK_OBJECT: OnceLock<(Library, Object)> = OnceLock::new();
    cached(&STICK_OBJECT, || load(&std::env::temp_dir(), STICK))
}

/// Writes the three objects under `base` and loads `name` from them.
fn load(base: &Path, name: &str) -> Result<(Library, Object), WallError> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let bytes: Vec<u8> = OBJECTS
        .iter()
        .flat_map(|(_, b)| b.iter().copied())
        .collect();
    let root: PathBuf = base
        .join(format!("curva-opo-{}", env!("CARGO_PKG_VERSION")))
        .join(format!("{:016x}-curtain", fingerprint(&bytes)));
    for (object, data) in OBJECTS {
        let folder = root.join("library").join("objects").join(object);
        let file = folder.join("object.ifcx");
        if std::fs::read(&file).ok().as_deref() != Some(data) {
            std::fs::create_dir_all(&folder).map_err(failed)?;
            std::fs::write(&file, data).map_err(failed)?;
        }
    }
    let library = Library::new(&root);
    let object = library
        .load(&root.join("library").join("objects").join(name))
        .map_err(failed)?;
    Ok((library, object))
}

/// OPO's stick curtain wall on the straight line from `start` to `end`, `height` high from the
/// ground, with `values` as its own settings. Points and height are in the model's unit, and
/// `unit` is that unit in millimetres.
///
/// # Errors
///
/// When the built-in stick cannot be loaded, or OPO refuses the line (for example a run too short
/// for its end members).
pub fn line(
    start: Point,
    end: Point,
    height: f64,
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Evaluated<'static>, WallError> {
    let (library, stick) = stick()?;
    let metres = |v: f64| v * unit / MM;
    let baseline = Value::Array(vec![
        json!([metres(start[0]), metres(start[1])]),
        json!([metres(end[0]), metres(end[1])]),
    ]);
    let mut surface = json!({"baseline": baseline, "base": 0.0, "top": metres(height)});
    let lean = values.get(LEAN).and_then(Value::as_f64).unwrap_or(0.0);
    if lean != 0.0 {
        surface["lean"] = json!(lean);
    }
    let mut inputs = Map::new();
    inputs.insert("surface".to_owned(), surface);
    stick
        .evaluate(library, values, &inputs, None)
        .map_err(failed)
}

/// The settings of a curtain wall: the glass plane and its offset as OPO gives them, the height and
/// alignment Curva keeps, and the spacing of the mullions across (`across_mm`, the module the bays
/// divide into) and up (`up_mm`, the row height between transoms). The wall lies on the drawn line
/// as `alignment` says: `Left` puts the drawn line on the outer face, `Right` on the inner face,
/// `Centre` in the middle. `offset_mm` moves the glass from the drawn line.
pub fn settings(
    alignment: &str,
    offset_mm: f64,
    height_mm: f64,
    across_mm: f64,
    up_mm: f64,
) -> Map<String, Value> {
    let plane = match alignment {
        "Left" => "outer",
        "Right" => "inner",
        _ => "centre",
    };
    let mut values = Map::new();
    values.insert("glass_plane".to_owned(), json!(plane));
    values.insert("glass_plane_offset".to_owned(), json!(offset_mm / MM));
    values.insert("columns_mode".to_owned(), json!("module"));
    values.insert("module".to_owned(), json!(across_mm / MM));
    values.insert("rows_mode".to_owned(), json!("size"));
    values.insert("row_size".to_owned(), json!(up_mm / MM));
    values.insert(HEIGHT.to_owned(), json!(height_mm));
    values.insert(ALIGNMENT.to_owned(), json!(alignment));
    values
}

/// The grid, panel and lean settings added to [`settings`]. A fixed count of columns or rows
/// replaces the spacing for that direction. `anchor` says where the rows and columns start
/// (`Start`, `Centre` or `End`), `panel` where the panels sit in the frame (`Front`, `Inside`,
/// `Centre` or `Outside`), and `lean_deg` leans the wall about its base, in degrees.
pub fn grid(
    values: &mut Map<String, Value>,
    columns: Option<f64>,
    rows: Option<f64>,
    anchor: &str,
    panel: &str,
    lean_deg: f64,
) {
    if let Some(count) = columns {
        values.insert("columns_mode".to_owned(), json!("count"));
        values.insert("columns_count".to_owned(), json!(count.round()));
    }
    if let Some(count) = rows {
        values.insert("rows_mode".to_owned(), json!("count"));
        values.insert("rows_count".to_owned(), json!(count.round()));
    }
    let anchor = match anchor {
        "Centre" => "center",
        "End" => "end",
        _ => "start",
    };
    values.insert("columns_anchor".to_owned(), json!(anchor));
    values.insert("rows_anchor".to_owned(), json!(anchor));
    values.insert("panel_place".to_owned(), json!(panel.to_ascii_lowercase()));
    values.insert(LEAN.to_owned(), json!(lean_deg));
}

/// The plan lines of the curtain wall on the line from `start` to `end`, in the document's units:
/// a frame at each mullion and the glass in each bay between them. The frame lies behind the glass
/// on the inside, and `alignment` sets where the glass lies: `Left` puts the drawn
/// line on the outer face, so the glass and frame lie on the left of the line as it runs from
/// `start` to `end`; `Right` puts it on the inner face, and `Centre` in the middle of the glass.
/// The mullions divide the line into bays of about the module, as OPO divides a run.
///
/// # Errors
///
/// When a line cannot be made.
pub fn plan_lines(
    start: Point,
    end: Point,
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<PlanCurve>, WallError> {
    let number =
        |key: &str, default: f64| values.get(key).and_then(Value::as_f64).unwrap_or(default);
    // The values are in metres; the plan is in the document's units.
    let to_doc = |metres: f64| metres * MM / unit;
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    if length <= 0.0 {
        return Ok(Vec::new());
    }
    let dir = [(end[0] - start[0]) / length, (end[1] - start[1]) / length];
    let normal = [-dir[1], dir[0]];
    let at = |along: f64, across: f64| {
        [
            start[0] + dir[0] * along + normal[0] * across,
            start[1] + dir[1] * along + normal[1] * across,
            start[2],
        ]
    };
    let depth = to_doc(number("mullion_depth", MULLION_DEPTH));
    let width = to_doc(number("mullion_width", MULLION_WIDTH));
    let module = to_doc(number("module", DEFAULT_ACROSS / MM)).max(f64::EPSILON);
    // A leaning wall moves at the cut height: its base is fixed, and the top leans towards the front,
    // which is the side opposite the left normal of the line, so the lean moves the plan that way.
    let lean = -to_doc(PLAN_CUT_MM / MM) * number(LEAN, 0.0).to_radians().tan();
    // OPO's stick puts the glass centre at its shift from the drawn line, `outer` half a glass
    // thickness to the outside, `inner` half to the inside, and `glass_plane_offset` further out,
    // where the outside is the side opposite the left normal. The mullion frame lies behind the
    // glass, on the inside, whatever the alignment; so the same rule places the plan and the solids.
    let half_glass = to_doc(GLASS_THICKNESS / 2.0);
    let shift = match values.get(ALIGNMENT).and_then(Value::as_str) {
        Some("Left") => half_glass,
        Some("Right") => -half_glass,
        _ => 0.0,
    };
    let glass = shift - to_doc(number("glass_plane_offset", 0.0)) + lean;
    let (back, front) = (glass + half_glass, glass + half_glass + depth);
    let counted = values.get("columns_mode").and_then(Value::as_str) == Some("count");
    let bays = if counted {
        number("columns_count", 1.0).max(1.0)
    } else {
        (length / module).round().max(1.0)
    };
    let bay = length / bays;
    let mut curves = Vec::new();
    for i in 0..=bays as usize {
        let station = i as f64 * bay;
        let (a, b) = (station - width / 2.0, station + width / 2.0);
        let outline = vec![at(a, back), at(b, back), at(b, front), at(a, front)];
        curves.push(plan_curve(
            Curve::polyline(outline, true).map_err(failed)?,
            "frame",
        ));
    }
    for i in 0..bays as usize {
        let a = i as f64 * bay + width / 2.0;
        let b = (i + 1) as f64 * bay - width / 2.0;
        if b > a {
            let glass_line = Curve::line(at(a, glass), at(b, glass)).map_err(failed)?;
            curves.push(plan_curve(glass_line, "glass"));
        }
    }
    Ok(curves)
}

/// A plan line of a curtain wall: cut, at the medium level of detail.
fn plan_curve(curve: Curve, category: &str) -> PlanCurve {
    PlanCurve {
        curve,
        role: PlanRole::Cut,
        category: category.to_owned(),
        level: Level::Medium,
        hatch: None,
    }
}

/// The solids of the curtain wall on the line from `start` to `end`, at `start`'s height, in the
/// model's frame. `unit` is the model's unit in millimetres, and the height comes from `values`.
///
/// # Errors
///
/// As [`line`], and when a solid cannot be made.
pub fn solids(
    start: Point,
    end: Point,
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    let height_mm = values
        .get(HEIGHT)
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_HEIGHT);
    let evaluated = line(start, end, height_mm / unit, values, unit)?;
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate().take(3) {
        row[i] = 1.0 / unit;
    }
    to_model[3] = [0.0, 0.0, start[2], 1.0];
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        if let Some(body) = convert::body(&part.body, &mut report).map_err(failed)? {
            solids.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(solids)
}

/// The height a curtain wall reaches on its level when it reaches the level above, worked out as a
/// wall's is (see [`crate::levels::values_on_level`]), in mm above its base. None when it does not
/// reach above, or there is no level above.
#[must_use]
pub fn on_level_height(doc: &Document, object: &OpoObject, unit: f64) -> Option<f64> {
    let base = object.inputs.get(PATH)?.first()?[2] * unit;
    let values = crate::levels::values_on_level(
        &doc.state().levels,
        unit,
        object.level,
        &object.values,
        base,
    );
    let metres = values.get("unconnected_height").and_then(Value::as_f64)?;
    Some(metres * MM)
}

/// Rebuilds each curtain wall of `ids`, adding its copy to `out`, or its id and the reason to
/// `failed`.
pub(crate) fn rebuild_each(
    doc: &Document,
    ids: &[u64],
    unit: f64,
    out: &mut Vec<Rebuilt>,
    failed: &mut Vec<(Vec<u64>, String)>,
) {
    for &id in ids {
        let Some(stored) = doc.opo_object(id) else {
            continue;
        };
        // On a level with one above, a curtain wall reaches it as a wall does. A curtain wall that
        // follows an object takes the flat underside it has now instead, or else the height it
        // keeps from before, when that object is gone.
        let mut object = stored.clone();
        if let Some(height) = on_level_height(doc, &object, unit) {
            object.values.insert(HEIGHT.to_owned(), json!(height));
        }
        if let Some(height) = crate::follow::curtain_height(doc, id, unit) {
            object.values.insert(HEIGHT.to_owned(), json!(height));
        }
        match rebuild(id, &object, unit) {
            Ok(made) => out.push(made),
            Err(error) => failed.push((vec![id], error.to_string())),
        }
    }
}

/// The values a curtain wall is built from: the wall's own values, as they are stored.
#[must_use]
pub fn built_values(object: &OpoObject) -> Map<String, Value> {
    object.values.clone()
}

/// A curtain wall's copy, as the document keeps it, from its line and settings.
fn rebuild(id: u64, object: &OpoObject, unit: f64) -> Result<Rebuilt, WallError> {
    let line = object
        .inputs
        .get(PATH)
        .filter(|line| line.len() == 2)
        .ok_or_else(|| WallError(format!("curtain wall {id} has no line")))?;
    let values = built_values(object);
    let shapes = solids(line[0], line[1], &values, unit)?
        .into_iter()
        .map(Shape::Body)
        .collect();
    let plan = PlanData {
        curves: plan_lines(line[0], line[1], &values, unit)?,
        ..PlanData::default()
    };
    Ok(Rebuilt {
        object: id,
        key: format!("curtain wall {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: Some(plan),
        top_line: None,
    })
}

/// The curtain wall turned inside and outside round, in place. Reversing its baseline already moves
/// what is outside to the other side, so the glass plane and the panels keep their words: swapping
/// them too would cancel the turn. `Left` and `Right` swap (`Centre` stays) so the wall keeps its
/// place, and the columns anchor at the other end. Flipping twice gives back the same wall.
#[must_use]
pub fn flipped(object: &OpoObject) -> OpoObject {
    let mut turned = object.clone();
    if let Some(path) = turned.inputs.get_mut(PATH) {
        path.reverse();
    }
    swap_text(&mut turned.values, ALIGNMENT, "Left", "Right");
    swap_text(&mut turned.values, "columns_anchor", "start", "end");
    turned
}

/// Swaps one of two words in a text setting; any other word stays as it is.
fn swap_text(values: &mut Map<String, Value>, key: &str, first: &str, second: &str) {
    let Some(text) = values.get(key).and_then(Value::as_str) else {
        return;
    };
    let swapped = match text {
        t if t == first => second,
        t if t == second => first,
        _ => return,
    };
    values.insert(key.to_owned(), json!(swapped));
}

#[cfg(test)]
mod tests {
    use super::*;
    use opo_model::Lod;

    #[test]
    fn a_curtain_wall_on_a_level_reaches_the_level_above() {
        use curva_document::levels::OnLevel;
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        doc.add_level("First", 3000.0).expect("a level above");
        let mut object = OpoObject::new(CURTAIN_TYPE)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        object.level = Some(OnLevel {
            id: ground,
            reaches_above: true,
        });
        let height = on_level_height(&doc, &object, 1.0).expect("reaches the level above");
        assert!((height - 3000.0).abs() < 0.01, "{height}");
        object.level = Some(OnLevel {
            id: ground,
            reaches_above: false,
        });
        assert_eq!(on_level_height(&doc, &object, 1.0), None);
    }

    #[test]
    fn the_stick_curtain_wall_builds_at_its_defaults() {
        let (library, object) = stick().expect("the stick curtain wall loads");
        let evaluated = object
            .evaluate(library, &Map::new(), &Map::new(), None)
            .expect("the stick evaluates at its defaults");
        let parts = evaluated.model(Lod::Medium).expect("the medium model");
        assert!(!parts.is_empty(), "the defaults give geometry");
    }

    #[test]
    fn a_straight_line_gives_a_stick_curtain_wall_with_geometry() {
        let evaluated = line(
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            2700.0,
            &Map::new(),
            1.0,
        )
        .expect("a 6 m line builds");
        let parts = evaluated.model(Lod::Medium).expect("the medium model");
        assert!(!parts.is_empty(), "a 6 m wall gives geometry");
    }

    #[test]
    fn a_6_m_line_at_1500_across_is_four_bays_of_frame_and_glass() {
        let values = settings("Centre", 0.0, 2700.0, 1500.0, 1200.0);
        let plan =
            plan_lines([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0], &values, 1.0).expect("the plan lines");
        // Five frames (four bays and two ends, each mullion once) and four glass lines.
        assert_eq!(plan.len(), 9);
        assert_eq!(plan.iter().filter(|c| c.category == "glass").count(), 4);
    }

    /// The lowest and highest `y` of the points of `curves`, sampled along each.
    fn y_span<'a>(curves: impl Iterator<Item = &'a Curve>) -> (f64, f64) {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for curve in curves {
            for p in curve.divided(16).expect("points along the curve") {
                lo = lo.min(p[1]);
                hi = hi.max(p[1]);
            }
        }
        (lo, hi)
    }

    #[test]
    fn the_plan_lines_sit_where_the_solids_are_at_the_cut_height() {
        // A 6 m wall along x, in millimetres; the plan's frame and glass are in the same units.
        let (start, end) = ([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]);
        let tolerance = MULLION_DEPTH * MM / 2.0;
        for (alignment, offset, lean) in [
            ("Left", 0.0, 0.0),
            ("Right", 0.0, 0.0),
            ("Centre", 0.0, 0.0),
            ("Centre", 50.0, 0.0),
            ("Left", 40.0, 0.0),
            ("Right", -30.0, 0.0),
            ("Centre", 0.0, 10.0),
        ] {
            let mut values = settings(alignment, offset, 2700.0, 1500.0, 1200.0);
            grid(&mut values, None, None, "Start", "Front", lean);
            let solids = solids(start, end, &values, 1.0).expect("the solids");
            let plan = plan_lines(start, end, &values, 1.0).expect("the plan lines");
            // The solids cut at mid height, in the same plane the plan is drawn in.
            let at = [0.0, 0.0, 1350.0];
            let normal = [0.0, 0.0, 1.0];
            let cut: Vec<Curve> = solids
                .iter()
                .flat_map(|body| body.section(at, normal).expect("the section"))
                .collect();
            let (solid_lo, solid_hi) = y_span(cut.iter());
            let (frame_lo, frame_hi) = y_span(
                plan.iter()
                    .filter(|c| c.category == "frame")
                    .map(|c| &c.curve),
            );
            assert!(
                (solid_lo - frame_lo).abs() <= tolerance
                    && (solid_hi - frame_hi).abs() <= tolerance,
                "{alignment} at {offset}: the solids span {solid_lo}..{solid_hi} but the plan's frame {frame_lo}..{frame_hi}"
            );
            // The glass line lies within the solids, at the glass plane.
            assert!(
                solid_lo - tolerance <= offset && offset <= solid_hi + tolerance,
                "{alignment} at {offset}: the glass at {offset} is outside the solids {solid_lo}..{solid_hi}"
            );
        }
    }

    #[test]
    fn spacing_across_sets_the_bays_of_the_plan() {
        let values = settings("Left", 0.0, 2700.0, 3000.0, 1200.0);
        let plan =
            plan_lines([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0], &values, 1.0).expect("the plan lines");
        // Two bays: three frames and two glass lines.
        assert_eq!(plan.len(), 5);
    }

    #[test]
    fn a_fixed_count_of_columns_sets_the_bays_of_the_plan() {
        let mut values = settings("Left", 0.0, 2700.0, 3000.0, 1200.0);
        grid(&mut values, Some(4.0), None, "Start", "Front", 0.0);
        let plan =
            plan_lines([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0], &values, 1.0).expect("the plan lines");
        // Four bays, whatever the spacing across says: five frames and four glass lines.
        assert_eq!(plan.len(), 9);
    }

    #[test]
    fn a_lean_and_the_grid_settings_still_build_the_wall() {
        let mut values = settings("Centre", 0.0, 2700.0, 1500.0, 1200.0);
        grid(&mut values, None, Some(2.0), "Centre", "Outside", 10.0);
        assert_eq!(values.get("panel_place"), Some(&json!("outside")));
        assert_eq!(values.get("rows_anchor"), Some(&json!("center")));
        let parts = solids([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0], &values, 1.0).expect("the solids");
        assert!(!parts.is_empty(), "a leaning wall gives geometry");
    }
}

#[cfg(test)]
mod flip_tests {
    use super::*;

    fn wall(path: Vec<Point>, alignment: &str) -> OpoObject {
        let mut object = OpoObject::new(CURTAIN_TYPE).with_input(PATH, path);
        object.values.insert(ALIGNMENT.to_owned(), json!(alignment));
        object
            .values
            .insert("glass_plane".to_owned(), json!("outer"));
        object
            .values
            .insert("panel_place".to_owned(), json!("inside"));
        object
            .values
            .insert("columns_anchor".to_owned(), json!("start"));
        object
    }

    /// Flipping a 6 m wall turns it round in place: its baseline runs the other way, Left becomes
    /// Right, the glass and panels keep their words, and the columns anchor at the other end. Flipping again gives back the same wall.
    #[test]
    fn a_curtain_wall_flips_in_place_and_twice_gives_back_the_same_wall() {
        let metres = wall(vec![[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]], "Left");
        let once = flipped(&metres);
        assert_eq!(
            once.inputs.get(PATH),
            Some(&vec![[6.0, 0.0, 0.0], [0.0, 0.0, 0.0]])
        );
        assert_eq!(once.values.get(ALIGNMENT), Some(&json!("Right")));
        assert_eq!(once.values.get("glass_plane"), Some(&json!("outer")));
        assert_eq!(once.values.get("panel_place"), Some(&json!("inside")));
        assert_eq!(once.values.get("columns_anchor"), Some(&json!("end")));
        let twice = flipped(&once);
        assert_eq!(twice.inputs, metres.inputs);
        assert_eq!(twice.values, metres.values);
    }

    /// The same flip in a millimetre model: the path is in millimetres, the words are the same.
    #[test]
    fn a_curtain_wall_flips_the_same_in_a_millimetre_model() {
        let mm = wall(vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]], "Right");
        let once = flipped(&mm);
        assert_eq!(
            once.inputs.get(PATH),
            Some(&vec![[6000.0, 0.0, 0.0], [0.0, 0.0, 0.0]])
        );
        assert_eq!(once.values.get(ALIGNMENT), Some(&json!("Left")));
        assert_eq!(flipped(&once).values, mm.values);
    }

    /// A centred wall keeps its centre; only the words that turn round change.
    #[test]
    fn a_centred_wall_keeps_its_centre() {
        let centred = wall(vec![[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]], "Centre");
        assert_eq!(
            flipped(&centred).values.get(ALIGNMENT),
            Some(&json!("Centre"))
        );
    }
}
#[cfg(test)]
mod outside_tests {
    use super::*;

    /// The side a wall's outside lies on, as the plan's left normal of its baseline (the outside is
    /// the side opposite the left normal, as the plan lines are drawn).
    fn left_normal(path: &[Point]) -> [f64; 2] {
        let (dx, dy) = (path[1][0] - path[0][0], path[1][1] - path[0][1]);
        let len = dx.hypot(dy).max(1e-12);
        [-dy / len, dx / len]
    }

    /// What the user sees: with panels on the outside, their centre lies on one side of the wall's
    /// middle; after one flip it lies on the other side. Flipping twice brings it back.
    #[test]
    fn the_outside_panels_move_to_the_other_side_after_one_flip() {
        let path = vec![[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]];
        let mut object = OpoObject::new(CURTAIN_TYPE).with_input(PATH, path.clone());
        object.values.insert(ALIGNMENT.to_owned(), json!("Left"));
        object
            .values
            .insert("panel_place".to_owned(), json!("outside"));
        let before = left_normal(&path);
        let once = flipped(&object);
        let flipped_path = once.inputs.get(PATH).cloned().unwrap_or_default();
        let after = left_normal(&flipped_path);
        assert!(
            before[1] * after[1] < 0.0,
            "the outside must lie on the other side"
        );
        let twice = flipped(&once);
        assert_eq!(
            left_normal(twice.inputs.get(PATH).map_or(&[], Vec::as_slice)),
            before
        );
    }

    /// The glass plane and the panels keep their words: the flip only reverses the baseline and
    /// swaps Left and Right, so the outside is not turned twice.
    #[test]
    fn the_glass_plane_and_panels_keep_their_words() {
        let mut object =
            OpoObject::new(CURTAIN_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]]);
        object
            .values
            .insert("glass_plane".to_owned(), json!("outer"));
        object
            .values
            .insert("panel_place".to_owned(), json!("inside"));
        let once = flipped(&object);
        assert_eq!(once.values.get("glass_plane"), Some(&json!("outer")));
        assert_eq!(once.values.get("panel_place"), Some(&json!("inside")));
    }
}
