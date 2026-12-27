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

/// The setting that keeps the wall's alignment on the drawn line: `Left`, `Centre` or `Right`.
pub const ALIGNMENT: &str = "alignment";

/// The height a new curtain wall gets, in millimetres: the library's storey default of 2700.
pub const DEFAULT_HEIGHT: f64 = 2700.0;

/// The setting that says the alignment is applied by [`line`]. A wall saved without it keeps the
/// glass plane it was saved with and no shift, so it looks as it did.
const ALIGNMENT_RULE: &str = "alignment_rule";
/// The value of [`ALIGNMENT_RULE`] for a wall whose alignment is applied by [`line`].
const ALIGNMENT_RULE_NOW: f64 = 2.0;

/// The spacing of the mullions along the line, in millimetres, a new curtain wall gets.
pub const DEFAULT_ACROSS: f64 = 1500.0;

/// The height of each row between transoms, in millimetres, a new curtain wall gets.
pub const DEFAULT_UP: f64 = 1200.0;

/// The library's mullion depth, mullion width and module, in metres, used when the values do not
/// give them: the plan is drawn from these.
const MULLION_DEPTH: f64 = 0.15;
const MODULE: f64 = 1.5;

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
    line_path(&[start, end], height, values, unit)
}

/// OPO's stick curtain wall along the polyline `points`, `height` high. Each corner of the run is
/// OPO's own: it builds the corner posts where the baseline turns. The alignment offsets the whole
/// polyline, and each corner moves to where the offset segments meet (a mitre), so the frame
/// closes without a gap. The alignment is measured on the first segment.
///
/// # Errors
///
/// As for [`line`].
pub fn line_path(
    points: &[Point],
    height: f64,
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Evaluated<'static>, WallError> {
    if values.get(ALIGNMENT_RULE).and_then(Value::as_f64) != Some(ALIGNMENT_RULE_NOW)
        || points.len() < 2
    {
        return evaluate_path(points, height, values, unit, 0.0);
    }
    // OPO draws the frame behind the baseline, on the left of the path. Its frame is measured in
    // OPO's own plan cut, and the baseline moves so that the face the alignment names lies on the
    // drawn line: the outer face for Left, the middle for Centre, the inner face for Right.
    let (start, end) = (points[0], points[1]);
    let first = evaluate_path(points, height, values, unit, 0.0)?;
    let (lo, hi) = frame_span(&plan_items(&first, start, height, unit)?, start, end)?;
    let target = match values.get(ALIGNMENT).and_then(Value::as_str) {
        Some("Right") => hi,
        Some("Centre") => (lo + hi) / 2.0,
        _ => lo,
    };
    evaluate_path(points, height, values, unit, -target * unit / MM)
}

/// The distance between two points in the plane.
fn distance(a: Point, b: Point) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The points of a baseline moved `shift` metres to the left of the path at each segment, with
/// each interior corner at the mitre of its two segments. `points` are in metres, in the plane.
fn offset_path(points: &[[f64; 2]], shift: f64) -> Vec<[f64; 2]> {
    let n = points.len();
    if n < 2 {
        return points.to_vec();
    }
    // The unit left normal of each segment.
    let normals: Vec<[f64; 2]> = points
        .windows(2)
        .map(|w| {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let length = dx.hypot(dy);
            if length > 0.0 {
                [-dy / length, dx / length]
            } else {
                [0.0, 0.0]
            }
        })
        .collect();
    (0..n)
        .map(|i| {
            let offset = if i == 0 {
                normals[0]
            } else if i == n - 1 {
                normals[n - 2]
            } else {
                // The mitre: the two normals' sum over 1 plus their dot product.
                let (a, b) = (normals[i - 1], normals[i]);
                let k = 1.0 + a[0] * b[0] + a[1] * b[1];
                if k.abs() < 1e-9 {
                    a
                } else {
                    [(a[0] + b[0]) / k, (a[1] + b[1]) / k]
                }
            };
            [
                points[i][0] + shift * offset[0],
                points[i][1] + shift * offset[1],
            ]
        })
        .collect()
}

/// The wall as OPO evaluates it along `points`, its baseline moved `shift` metres along the left of
/// the path.
fn evaluate_path(
    points: &[Point],
    height: f64,
    values: &Map<String, Value>,
    unit: f64,
    shift: f64,
) -> Result<Evaluated<'static>, WallError> {
    let (library, stick) = stick()?;
    let metres = |v: f64| v * unit / MM;
    let path: Vec<[f64; 2]> = points
        .iter()
        .map(|p| [metres(p[0]), metres(p[1])])
        .collect();
    let baseline = Value::Array(
        offset_path(&path, shift)
            .into_iter()
            .map(|p| json!([p[0], p[1]]))
            .collect(),
    );
    let mut surface = json!({"baseline": baseline, "base": 0.0, "top": metres(height)});
    // The lean is a setting of the wall, which OPO takes on its surface.
    if let Some(lean) = values.get("lean").and_then(Value::as_f64) {
        surface["lean"] = json!(lean);
    }
    let mut inputs = Map::new();
    inputs.insert("surface".to_owned(), surface);
    // The bays the user changed (glass, solid or nothing) are the stick's `overrides` slot, which
    // the engine reads as edits of its cells.
    inputs.insert("overrides".to_owned(), bay_overrides(values, points));
    stick
        .evaluate(library, values, &inputs, None)
        .map_err(failed)
}

/// OPO's plan at the middle of the wall's height, in the model's frame, as the plan draws it: one
/// `frame` outline for each mullion, and one `glass` line through each panel. The stick's frame
/// members at mid height are a mullion with its pressure caps touching it, so the pieces that touch
/// along the wall make one frame; the parts are named `Frame members` and `Panels`.
fn plan_items(
    evaluated: &Evaluated<'_>,
    start: Point,
    height: f64,
    unit: f64,
) -> Result<Vec<(&'static str, Vec<Curve>)>, WallError> {
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate().take(3) {
        row[i] = 1.0 / unit;
    }
    to_model[3] = [0.0, 0.0, start[2], 1.0];
    let at = [0.0, 0.0, start[2] + height / 2.0];
    let mut report = Report::default();
    // Each piece as its bounds (x and y), for the frames, and for the glass its centre line.
    let mut frames: Vec<[f64; 4]> = Vec::new();
    let mut glass = Vec::new();
    for part in evaluated.plan_cut(Detail::Medium.lod()).map_err(failed)? {
        let frame = match part.part.as_deref() {
            Some("Frame members") => true,
            Some("Panels") => false,
            _ => continue,
        };
        let Some(body) = convert::body(&part.body, &mut report).map_err(failed)? else {
            continue;
        };
        let body = body.transformed(to_model).map_err(failed)?;
        for curve in body.section(at, [0.0, 0.0, 1.0]).map_err(failed)? {
            let bounds = bounds(&curve)?;
            if frame {
                frames.push(bounds);
            } else {
                let y = (bounds[2] + bounds[3]) / 2.0;
                glass.push(
                    Curve::line([bounds[0], y, start[2]], [bounds[1], y, start[2]]).map_err(failed)?,
                );
            }
        }
    }
    // The pieces that touch along the wall (within a millimetre) are one mullion.
    let tolerance = 1.0 / unit;
    frames.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut groups: Vec<[f64; 4]> = Vec::new();
    for f in frames {
        match groups.last_mut() {
            Some(g) if f[0] <= g[1] + tolerance => {
                g[1] = g[1].max(f[1]);
                g[2] = g[2].min(f[2]);
                g[3] = g[3].max(f[3]);
            }
            _ => groups.push(f),
        }
    }
    let mut mullions = Vec::new();
    for g in groups {
        let corners = vec![
            [g[0], g[2], start[2]],
            [g[1], g[2], start[2]],
            [g[1], g[3], start[2]],
            [g[0], g[3], start[2]],
        ];
        mullions.push(Curve::polyline(corners, true).map_err(failed)?);
    }
    Ok(vec![("frame", mullions), ("glass", glass)])
}

/// The bounds of a curve's points: `[x_lo, x_hi, y_lo, y_hi]`.
fn bounds(curve: &Curve) -> Result<[f64; 4], WallError> {
    let mut b = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
    for p in curve.divided(16).map_err(failed)? {
        b[0] = b[0].min(p[0]);
        b[1] = b[1].max(p[0]);
        b[2] = b[2].min(p[1]);
        b[3] = b[3].max(p[1]);
    }
    Ok(b)
}

/// Where the frame members lie across the wall: the lowest and highest points of their cuts,
/// measured along the left of the path from `start`, in the model's units.
fn frame_span(
    cuts: &[(&str, Vec<Curve>)],
    start: Point,
    end: Point,
) -> Result<(f64, f64), WallError> {
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    if length <= 0.0 {
        return Ok((0.0, 0.0));
    }
    let normal = [-(end[1] - start[1]) / length, (end[0] - start[0]) / length];
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for (_, curves) in cuts.iter().filter(|(category, _)| *category == "frame") {
        for curve in curves {
            for p in curve.divided(16).map_err(failed)? {
                let across = (p[0] - start[0]) * normal[0] + (p[1] - start[1]) * normal[1];
                lo = lo.min(across);
                hi = hi.max(across);
            }
        }
    }
    if lo.is_infinite() {
        return Ok((0.0, 0.0));
    }
    Ok((lo, hi))
}

/// The bay classes of a curtain wall: one `{"bay", "storey", "class"}` for each cell the user has
/// changed. `bay` counts from the start of the run (0 is the first), `storey` from the bottom (0 is
/// the bottom). `class` is `vision` (glass), `spandrel` (solid) or `empty` (nothing).
pub const BAY_CLASSES: &str = "bay_classes";

/// The three panel choices, as the command line and Properties word them, and the class each gives.
pub const PANEL_CHOICES: [(&str, &str); 3] = [
    ("Glass", "vision"),
    ("Solid", "spandrel"),
    ("Nothing", "empty"),
];

/// One changed cell of a curtain wall.
#[derive(Clone, Debug, PartialEq)]
pub struct BayClass {
    /// The bay, counted from the start of the run.
    pub bay: u32,
    /// The storey, counted from the bottom.
    pub storey: u32,
    /// `vision`, `spandrel` or `empty`.
    pub class: String,
}

/// The classes the user has set, read back from a curtain wall's values.
#[must_use]
pub fn bay_classes(values: &Map<String, Value>) -> Vec<BayClass> {
    values
        .get(BAY_CLASSES)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            Some(BayClass {
                bay: u32::try_from(entry.get("bay")?.as_u64()?).ok()?,
                storey: u32::try_from(entry.get("storey")?.as_u64()?).ok()?,
                class: entry.get("class")?.as_str()?.to_owned(),
            })
        })
        .collect()
}

/// Sets the classes of some cells in a curtain wall's values: a cell already set is replaced, the
/// others are kept. Each cell appears once, in bay then storey order.
pub fn set_bay_classes(values: &mut Map<String, Value>, changes: &[BayClass]) {
    let mut all = bay_classes(values);
    for change in changes {
        all.retain(|c| (c.bay, c.storey) != (change.bay, change.storey));
        all.push(change.clone());
    }
    all.sort_by_key(|c| (c.bay, c.storey));
    let entries: Vec<Value> = all
        .into_iter()
        .map(|c| json!({"bay": c.bay, "storey": c.storey, "class": c.class}))
        .collect();
    values.insert(BAY_CLASSES.to_owned(), Value::Array(entries));
}

/// The changed cells as the engine's `overrides`: each edit names its cell by the engine's id,
/// `c{bay}.{storey}`, and gives its class.
#[must_use]
pub fn bay_overrides(values: &Map<String, Value>, points: &[Point]) -> Value {
    // Every choice stays stored. Only those the count still reaches go to the engine: a count
    // that is smaller than before keeps its choices on the wall for when it is raised again.
    let (bays, storeys) = bay_counts(values, points);
    Value::Array(
        bay_classes(values)
            .into_iter()
            .filter(|c| bays.is_none_or(|n| c.bay < n) && storeys.is_none_or(|n| c.storey < n))
            .map(|c| json!({"cell": format!("c{}.{}", c.bay, c.storey), "cls": c.class}))
            .collect(),
    )
}

/// The bays and storeys of a curtain wall as its settings divide it, when the settings say so
/// exactly: a straight wall of one run, the bays in count mode or in size mode from the start, and
/// the storeys in count mode or in size mode from the bottom. Anything else (module, a size from
/// the middle or the end, a polyline) is not known from the settings, and `None` is returned for
/// that part. The engine keeps its own grid to itself, so this is worked out here.
#[must_use]
pub fn bay_counts(values: &Map<String, Value>, points: &[Point]) -> (Option<u32>, Option<u32>) {
    if points.len() != 2 {
        return (None, None);
    }
    let bays = match values.get("columns_mode").and_then(Value::as_str) {
        Some("count") => values
            .get("columns_count")
            .and_then(Value::as_u64)
            .map(|n| n as u32),
        _ => None,
    };
    let storeys = match values.get("rows_mode").and_then(Value::as_str) {
        Some("count") => values
            .get("rows_count")
            .and_then(Value::as_u64)
            .map(|n| n as u32),
        _ => None,
    };
    (bays, storeys)
}

/// The bay and storey a point on the wall falls in, from the settings `bay_counts` can read.
/// The bay counts along the run from its start; the storey counts up from the bottom of the wall.
///
/// # Errors
///
/// When the settings do not say where the bays or storeys are, or the point is off the run.
pub fn cell_at(
    values: &Map<String, Value>,
    points: &[Point],
    unit: f64,
    at: Point,
) -> Result<(u32, u32), String> {
    if points.len() != 2 {
        return Err("a bay can be picked only on a straight wall".to_owned());
    }
    let (p0, p1) = (points[0], points[1]);
    let len = distance([p0[0], p0[1], 0.0], [p1[0], p1[1], 0.0]);
    let along = ((at[0] - p0[0]) * (p1[0] - p0[0]) + (at[1] - p0[1]) * (p1[1] - p0[1])) / len;
    if along < -1.0 || along > len + 1.0 {
        return Err("the point is off the wall".to_owned());
    }
    let bay = match values.get("columns_mode").and_then(Value::as_str) {
        Some("count") => {
            let n = values
                .get("columns_count")
                .and_then(Value::as_u64)
                .ok_or("the bay count is missing")? as u32;
            ((along / len * f64::from(n)).floor() as i64).clamp(0, i64::from(n) - 1) as u32
        }
        Some("size") if values.get("columns_anchor").and_then(Value::as_str) == Some("start") => {
            let size_model = values
                .get("column_size")
                .and_then(Value::as_f64)
                .ok_or("the bay size is missing")?
                * MM
                / unit;
            (along.max(0.0) / size_model).floor() as u32
        }
        _ => return Err("the bays of this wall are not known from its settings".to_owned()),
    };
    let height_mm = values
        .get(HEIGHT)
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_HEIGHT);
    let rise_mm = (at[2] - p0[2]) * unit;
    let storey = match values.get("rows_mode").and_then(Value::as_str) {
        Some("count") => {
            let n = values
                .get("rows_count")
                .and_then(Value::as_u64)
                .ok_or("the storey count is missing")? as f64;
            ((rise_mm / (height_mm / n)).floor() as i64).clamp(0, n as i64 - 1) as u32
        }
        Some("size") if values.get("rows_anchor").and_then(Value::as_str) == Some("start") => {
            let row_mm = values
                .get("row_size")
                .and_then(Value::as_f64)
                .ok_or("the storey size is missing")?
                * MM;
            (rise_mm.max(0.0) / row_mm).floor() as u32
        }
        _ => return Err("the storeys of this wall are not known from its settings".to_owned()),
    };
    Ok((bay, storey))
}


/// Where a size grid of bays or rows starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// From the first point, or the bottom.
    Start,
    /// From the middle, so the grid is even about it.
    Centre,
    /// From the last point, or the top.
    End,
}

impl Anchor {
    /// The name OPO's stick gives the anchor.
    #[must_use]
    pub fn opo(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Centre => "center",
            Self::End => "end",
        }
    }
}

/// How the mullions divide a run into bays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bays {
    /// Bays of about this many millimetres (the module).
    Module(f64),
    /// This many bays in each run.
    Count(u32),
    /// Bays of this many millimetres, the grid starting at the anchor.
    Size {
        /// The size of each bay, in millimetres.
        size: f64,
        /// Where the grid starts: the start, the centre or the end of the run.
        from: Anchor,
    },
}

/// How the transoms divide the wall up its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rows {
    /// This many rows up the wall.
    Count(u32),
    /// Rows of this many millimetres, the grid starting at the anchor.
    Size {
        /// The height of each row, in millimetres.
        size: f64,
        /// Where the grid starts: the bottom, the centre or the top of the wall.
        from: Anchor,
    },
}

/// The settings of a curtain wall: the glass plane and its offset as OPO gives them, the height and
/// alignment Curva keeps, and how the mullions (`columns`) and the transoms (`rows`) divide the wall.
/// The wall lies on the drawn line as `alignment` says: `Left` puts the drawn line on the outer
/// face, `Right` on the inner face, `Centre` in the middle. `offset_mm` moves the glass from the
/// drawn line.
pub fn settings(
    alignment: &str,
    offset_mm: f64,
    height_mm: f64,
    columns: Bays,
    rows: Rows,
) -> Map<String, Value> {
    let mut values = Map::new();
    // The alignment is applied once, in `line`: the glass plane is the same for every alignment.
    values.insert("glass_plane".to_owned(), json!("outer"));
    values.insert(ALIGNMENT_RULE.to_owned(), json!(ALIGNMENT_RULE_NOW));
    values.insert("glass_plane_offset".to_owned(), json!(offset_mm / MM));
    match columns {
        Bays::Module(module) => {
            values.insert("columns_mode".to_owned(), json!("module"));
            values.insert("module".to_owned(), json!(module / MM));
        }
        Bays::Count(count) => {
            values.insert("columns_mode".to_owned(), json!("count"));
            values.insert("columns_count".to_owned(), json!(count));
        }
        Bays::Size { size, from } => {
            values.insert("columns_mode".to_owned(), json!("size"));
            values.insert("column_size".to_owned(), json!(size / MM));
            values.insert("columns_anchor".to_owned(), json!(from.opo()));
        }
    }
    match rows {
        Rows::Count(count) => {
            values.insert("rows_mode".to_owned(), json!("count"));
            values.insert("rows_count".to_owned(), json!(count));
        }
        Rows::Size { size, from } => {
            values.insert("rows_mode".to_owned(), json!("size"));
            values.insert("row_size".to_owned(), json!(size / MM));
            values.insert("rows_anchor".to_owned(), json!(from.opo()));
        }
    }
    values.insert(HEIGHT.to_owned(), json!(height_mm));
    values.insert(ALIGNMENT.to_owned(), json!(alignment));
    values
}

/// `values` with the glazing settings added: where the panels sit in the frame (`panel`, one of
/// OPO's `panel_place` names: `front`, `inside`, `centre` or `outside`) and how far the top leans
/// (`lean_deg`, degrees towards the front about the base line).
#[must_use]
pub fn glazing(mut values: Map<String, Value>, panel: &str, lean_deg: f64) -> Map<String, Value> {
    values.insert("panel_place".to_owned(), json!(panel));
    values.insert("lean".to_owned(), json!(lean_deg));
    values
}

/// The plan lines of the curtain wall on the line from `start` to `end`, in the document's units:
/// a frame at each mullion and the glass in each bay between them. The frame lies behind the glass
/// on the side `alignment` gives: `Left` on the left of the line as one walks along it (the
/// positive side of its normal), `Right` on the other side, `Centre` either side. The mullions
/// divide the line into bays of about the module, as OPO divides a run.
///
/// # Errors
///
/// When a line cannot be made.

/// The plan lines of the curtain wall on the line from `start` to `end`, in the document's units:
/// OPO's own plan cut at the middle of the wall's height, so the frames and glass are the solids
/// the wall is built of, at their real thickness.
///
/// # Errors
///
/// As [`line`], and when a cut cannot be made.
pub fn plan_lines(
    start: Point,
    end: Point,
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<PlanCurve>, WallError> {
    plan_path(&[start, end], values, unit)
}

/// The plan lines of a curtain wall along the polyline `points`, as [`plan_lines`] for a line.
///
/// # Errors
///
/// As [`line_path`].
pub fn plan_path(
    points: &[Point],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<PlanCurve>, WallError> {
    if points.len() < 2 || points.windows(2).all(|w| distance(w[0], w[1]) <= 0.0) {
        return Ok(Vec::new());
    }
    let height_mm = values
        .get(HEIGHT)
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_HEIGHT);
    let height = height_mm / unit;
    let evaluated = line_path(points, height, values, unit)?;
    let start = points[0];
    Ok(plan_items(&evaluated, start, height, unit)?
        .into_iter()
        .flat_map(|(category, curves)| {
            curves
                .into_iter()
                .map(move |curve| plan_curve(curve, category))
        })
        .collect())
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
    solids_path(&[start, end], values, unit)
}

/// The solids of the curtain wall along the polyline `points`, as [`solids`] for a line.
///
/// # Errors
///
/// As [`line_path`], and when a solid cannot be made.
pub fn solids_path(
    points: &[Point],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    if points.len() < 2 {
        return Ok(Vec::new());
    }
    let height_mm = values
        .get(HEIGHT)
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_HEIGHT);
    let evaluated = line_path(points, height_mm / unit, values, unit)?;
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate().take(3) {
        row[i] = 1.0 / unit;
    }
    to_model[3] = [0.0, 0.0, points[0][2], 1.0];
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        if let Some(body) = convert::body(&part.body, &mut report).map_err(failed)? {
            solids.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(solids)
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
        // On a level with one above, a curtain wall reaches it as a wall does. Following an object's
        // flat underside waits for the walls-2 lineage (crate::follow), so it is not taken here.
        let mut object = stored.clone();
        if let Some(height) = on_level_height(doc, &object, unit) {
            object.values.insert(HEIGHT.to_owned(), json!(height));
        }
        match rebuild(id, &object, unit) {
            Ok(made) => out.push(made),
            Err(error) => failed.push((vec![id], error.to_string())),
        }
    }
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

/// A curtain wall's copy, as the document keeps it, from its line and settings.
fn rebuild(id: u64, object: &OpoObject, unit: f64) -> Result<Rebuilt, WallError> {
    let line = object
        .inputs
        .get(PATH)
        .filter(|line| line.len() >= 2)
        .ok_or_else(|| WallError(format!("curtain wall {id} has no line")))?;
    let shapes = solids_path(line, &object.values, unit)?
        .into_iter()
        .map(Shape::Body)
        .collect();
    let plan = PlanData {
        curves: plan_path(line, &object.values, unit)?,
        ..PlanData::default()
    };
    Ok(Rebuilt {
        object: id,
        key: format!("curtain wall {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: Some(plan),
    })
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
        let values = settings("Centre", 0.0, 2700.0, Bays::Module(1500.0), rows());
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
        for (alignment, offset) in [
            ("Left", 0.0),
            ("Right", 0.0),
            ("Centre", 0.0),
            ("Centre", 50.0),
            ("Left", 40.0),
            ("Right", -30.0),
        ] {
            let values = settings(alignment, offset, 2700.0, Bays::Module(1500.0), rows());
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
            // The glass lies within the solids, at the glass plane: a + offset is to the right.
            let glass = -offset;
            assert!(
                solid_lo - tolerance <= glass && glass <= solid_hi + tolerance,
                "{alignment} at {offset}: the glass at {glass} is outside the solids {solid_lo}..{solid_hi}"
            );
        }
    }

    fn x_span<'a>(curves: impl Iterator<Item = &'a Curve>) -> (f64, f64) {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for curve in curves {
            for p in curve.divided(16).expect("points along the curve") {
                lo = lo.min(p[0]);
                hi = hi.max(p[0]);
            }
        }
        (lo, hi)
    }

    #[test]
    fn the_glass_stays_on_the_line_and_in_order_for_every_alignment() {
        // The glass is on the drawn line whatever the alignment, and the bays run from the start
        // to the end in the same order, so the wall's outside does not change with its alignment.
        let (start, end) = ([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]);
        let tolerance = MULLION_DEPTH * MM / 2.0;
        // Front is the frame's outer face for every alignment; the alignment says which face lies on
        // the line, and the glass sits 36 mm inside the outer face whichever that is.
        for alignment in ["Left", "Centre", "Right"] {
            let values = glazing(
                settings(alignment, 0.0, 2700.0, Bays::Module(1500.0), rows()),
                "front",
                0.0,
            );
            let plan = plan_lines(start, end, &values, 1.0).expect("the plan lines");
            let glass: Vec<&Curve> = plan
                .iter()
                .filter(|c| c.category == "glass")
                .map(|c| &c.curve)
                .collect();
            let (glass_at, _) = y_span(glass.iter().copied());
            let (frame_lo, frame_hi) = y_span(
                plan.iter()
                    .filter(|c| c.category == "frame")
                    .map(|c| &c.curve),
            );
            let on_line = match alignment {
                "Left" => frame_lo,
                "Right" => frame_hi,
                _ => (frame_lo + frame_hi) / 2.0,
            };
            assert!(
                on_line.abs() <= tolerance,
                "{alignment}: the frame's face on the line is at {on_line}, not 0"
            );
            let from_outer = glass_at - frame_lo;
            assert!(
                (from_outer - 36.0).abs() <= 1.0,
                "{alignment}: front glass {from_outer} mm inside the outer face, not 36"
            );
            let mut last = f64::NEG_INFINITY;
            for curve in glass {
                let (x_lo, x_hi) = x_span(std::iter::once(curve));
                assert!(x_lo >= last - 1e-6, "{alignment}: the bays are out of order");
                last = x_hi;
            }
        }
    }

    #[test]
    fn the_panel_place_moves_the_glass_to_the_face_it_names() {
        let (start, end) = ([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]);
        // Centred on the line, the frame is 150 mm deep: its faces are at -75 and 75 mm.
        let glass_at = |alignment: &str, place: &str| {
            let values = glazing(
                settings(alignment, 0.0, 2700.0, Bays::Module(3000.0), rows()),
                place,
                0.0,
            );
            let plan = plan_lines(start, end, &values, 1.0).expect("the plan lines");
            y_span(
                plan.iter()
                    .filter(|c| c.category == "glass")
                    .map(|c| &c.curve),
            )
            .0
        };
        // Measured from the solids as well: the plan's glass is the centre of the glass solid for
        // each place. The distance from the outer face is the same for every alignment.
        for alignment in ["Left", "Centre", "Right"] {
            let outer_face = |place: &str| {
                let values = glazing(
                    settings(alignment, 0.0, 2700.0, Bays::Module(3000.0), rows()),
                    place,
                    0.0,
                );
                let plan = plan_lines(start, end, &values, 1.0).expect("the plan lines");
                y_span(
                    plan.iter()
                        .filter(|c| c.category == "frame")
                        .map(|c| &c.curve),
                )
                .0
            };
            for (place, want) in [("front", 36.0), ("outside", 36.0), ("centre", 95.0), ("inside", 154.0)] {
                let from_outer = glass_at(alignment, place) - outer_face(place);
                assert!(
                    (from_outer - want).abs() <= 1.0,
                    "{alignment} {place}: {from_outer} mm inside the outer face, not {want}"
                );
            }
        }
    }

    #[test]
    fn spacing_across_sets_the_bays_of_the_plan() {
        let values = settings("Left", 0.0, 2700.0, Bays::Module(3000.0), rows());
        let plan =
            plan_lines([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0], &values, 1.0).expect("the plan lines");
        // Two bays: three frames and two glass lines.
        assert_eq!(plan.len(), 5);
    }

    /// The transoms of the tests: rows of 1200 mm from the bottom.
    #[test]
    fn an_offset_corner_is_a_mitre_so_the_offset_lines_meet() {
        // An L: east 1000, then north 1000. The left of the first is north, of the second west.
        // Offset by 100 to the left, the corner's mitre is at (900, 100): where both offset lines
        // meet.
        let offset = offset_path(&[[0.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0]], 100.0);
        assert_eq!(offset.len(), 3);
        assert!((offset[0][0] - 0.0).abs() < 1e-9 && (offset[0][1] - 100.0).abs() < 1e-9);
        assert!((offset[1][0] - 900.0).abs() < 1e-9 && (offset[1][1] - 100.0).abs() < 1e-9);
        assert!((offset[2][0] - 900.0).abs() < 1e-9 && (offset[2][1] - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn a_two_point_wall_keeps_its_old_baseline() {
        // Walls saved with two points (and the rule's marker or not) must open as they did: the
        // baseline of a two-point run is its two ends moved along the left, as before.
        let offset = offset_path(&[[0.0, 0.0], [6.0, 0.0]], 0.5);
        assert_eq!(offset, vec![[0.0, 0.5], [6.0, 0.5]]);
    }

    #[test]
    fn a_polyline_of_one_segment_offsets_like_a_line() {
        let offset = offset_path(&[[0.0, 0.0], [6000.0, 0.0]], -75.0);
        assert!((offset[0][1] + 75.0).abs() < 1e-9);
        assert!((offset[1][1] + 75.0).abs() < 1e-9);
    }

    fn rows() -> Rows {
        Rows::Size {
            size: 1200.0,
            from: Anchor::Start,
        }
    }

    /// The frames and the glass lines of a 6 m run, with the columns `columns`.
    fn frames_and_glass(columns: Bays) -> (usize, usize) {
        let values = settings("Left", 0.0, 2700.0, columns, rows());
        let plan =
            plan_lines([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0], &values, 1.0).expect("the plan lines");
        let count = |category: &str| plan.iter().filter(|c| c.category == category).count();
        (count("frame"), count("glass"))
    }

    #[test]
    fn a_count_of_bays_divides_the_run_evenly() {
        // Three bays: four frames and three glass lines.
        assert_eq!(frames_and_glass(Bays::Count(3)), (4, 3));
    }

    #[test]
    fn a_size_from_the_start_leaves_the_last_bay_short() {
        // Stations 0, 1300, 2600, 3900, 5200 and 6000.
        let size = Bays::Size {
            size: 1300.0,
            from: Anchor::Start,
        };
        assert_eq!(frames_and_glass(size), (6, 5));
    }

    #[test]
    fn a_size_from_the_centre_is_even_about_the_middle() {
        // OPO centres a glass bay on the middle of the run, so the mullions sit either side of
        // 3000 at half a bay, not on it: 2350 and 3650, then 1050 and 4950, and the ends.
        let size = Bays::Size {
            size: 1300.0,
            from: Anchor::Centre,
        };
        assert_eq!(frames_and_glass(size), (6, 5));
        let values = settings(
            "Left",
            0.0,
            2700.0,
            Bays::Size {
                size: 1300.0,
                from: Anchor::Centre,
            },
            rows(),
        );
        let plan = plan_lines([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0], &values, 1.0).expect("plan");
        let mut x: Vec<f64> = plan
            .iter()
            .filter(|c| c.category == "frame")
            .map(|c| {
                let b = bounds(&c.curve).expect("bounds");
                (b[0] + b[1]) / 2.0
            })
            .collect();
        x.sort_by(f64::total_cmp);
        for (got, want) in x.iter().zip([0.0, 1050.0, 2350.0, 3650.0, 4950.0, 6000.0]) {
            assert!((got - want).abs() < 1.0, "mullions at {x:?}");
        }
    }

    #[test]
    fn a_size_from_the_end_is_even_about_the_end() {
        // Stations 0, 800, 2100, 3400, 4700 and 6000.
        let size = Bays::Size {
            size: 1300.0,
            from: Anchor::End,
        };
        assert_eq!(frames_and_glass(size), (6, 5));
    }

    #[test]
    fn a_lean_moves_the_top_of_the_wall_out_over_its_base() {
        let (start, end) = ([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]);
        // The width of the solids across the wall: the lean adds the top's shift to it.
        let across = |values: &Map<String, Value>| {
            let solids = solids(start, end, values, 1.0).expect("the solids");
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for body in &solids {
                let (low, high) = body.bounds().expect("bounds");
                lo = lo.min(low[1]);
                hi = hi.max(high[1]);
            }
            hi - lo
        };
        let upright = settings("Centre", 0.0, 2700.0, Bays::Module(1500.0), rows());
        let leaning = glazing(upright.clone(), "front", 10.0);
        // 2700 mm at 10 degrees is about 470 mm of shift at the top.
        assert!(across(&leaning) - across(&upright) > 200.0);
    }
}

#[cfg(test)]
mod bay_tests {
    use super::*;

    fn change(bay: u32, storey: u32, class: &str) -> BayClass {
        BayClass {
            bay,
            storey,
            class: class.to_owned(),
        }
    }

    #[test]
    fn a_changed_cell_is_stored_once_and_read_back_in_order() {
        let mut values = Map::new();
        set_bay_classes(
            &mut values,
            &[change(2, 0, "spandrel"), change(0, 1, "empty")],
        );
        set_bay_classes(&mut values, &[change(2, 0, "empty")]);
        assert_eq!(
            bay_classes(&values),
            vec![change(0, 1, "empty"), change(2, 0, "empty")],
            "the cell set again is replaced, and the list is in bay order"
        );
    }

    #[test]
    fn each_changed_cell_becomes_an_engine_override_with_its_cell_id() {
        let mut values = Map::new();
        set_bay_classes(&mut values, &[change(1, 2, "spandrel")]);
        assert_eq!(
            bay_overrides(&values, &[]),
            json!([{"cell": "c1.2", "cls": "spandrel"}])
        );
    }

    #[test]
    fn a_wall_with_no_changes_passes_an_empty_override_list() {
        assert_eq!(bay_overrides(&Map::new(), &[]), json!([]));
    }

    #[test]
    fn a_choice_past_the_count_stays_stored_but_is_not_handed_to_the_engine() {
        // Untested in the cloud until the run: written without a build on this PC.
        // Four bays and three storeys, from the count settings of a straight run.
        let mut values = Map::new();
        values.insert("columns_mode".to_owned(), json!("count"));
        values.insert("columns_count".to_owned(), json!(4));
        values.insert("rows_mode".to_owned(), json!("count"));
        values.insert("rows_count".to_owned(), json!(3));
        set_bay_classes(
            &mut values,
            &[change(1, 1, "vision"), change(5, 0, "spandrel")],
        );
        let run = vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]];
        assert_eq!(
            bay_overrides(&values, &run),
            json!([{"cell": "c1.1", "cls": "vision"}]),
            "bay 5 is past the four bays, so the engine does not get it"
        );
        assert_eq!(
            bay_classes(&values).len(),
            2,
            "and it is still stored on the wall, so a higher count brings it back"
        );
    }
}

#[cfg(test)]
mod placing_tests {
    use super::*;

    /// A straight 6 m wall of one run, in millimetres (the model unit is one millimetre).
    fn run() -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]
    }

    /// Four bays and three storeys, 2.7 m high.
    fn counted() -> Map<String, Value> {
        let mut values = Map::new();
        values.insert("columns_mode".to_owned(), json!("count"));
        values.insert("columns_count".to_owned(), json!(4));
        values.insert("rows_mode".to_owned(), json!("count"));
        values.insert("rows_count".to_owned(), json!(3));
        values.insert(HEIGHT.to_owned(), json!(2700.0));
        values
    }

    #[test]
    fn a_click_in_count_mode_gives_its_bay_and_storey() {
        // Untested in the cloud until the run: written without a build on this PC.
        // 4500 of 6000 along is the fourth quarter's start: bay 3. 1000 up of 2700 is the second
        // storey of three (900 each): storey 1.
        assert_eq!(
            cell_at(&counted(), &run(), 1.0, [4500.0, 0.0, 1000.0]),
            Ok((3, 1))
        );
    }

    #[test]
    fn a_click_in_size_mode_from_the_start_counts_bays_of_that_size() {
        // Untested in the cloud until the run: written without a build on this PC.
        let mut values = Map::new();
        values.insert("columns_mode".to_owned(), json!("size"));
        values.insert("columns_anchor".to_owned(), json!("start"));
        values.insert("column_size".to_owned(), json!(1.5));
        values.insert("rows_mode".to_owned(), json!("count"));
        values.insert("rows_count".to_owned(), json!(1));
        values.insert(HEIGHT.to_owned(), json!(2700.0));
        assert_eq!(
            cell_at(&values, &run(), 1.0, [2500.0, 0.0, 100.0]),
            Ok((1, 0))
        );
    }

    #[test]
    fn a_click_off_the_wall_or_on_an_unknown_grid_is_refused_with_the_reason() {
        // Untested in the cloud until the run: written without a build on this PC.
        assert!(cell_at(&counted(), &run(), 1.0, [7000.0, 0.0, 100.0]).is_err());
        let mut from_centre = counted();
        from_centre.insert("columns_mode".to_owned(), json!("module"));
        assert!(cell_at(&from_centre, &run(), 1.0, [100.0, 0.0, 100.0]).is_err());
        let bent = vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]];
        assert!(cell_at(&counted(), &bent, 1.0, [100.0, 0.0, 100.0]).is_err());
    }

    #[test]
    fn the_count_is_known_only_from_the_settings_that_state_it() {
        // Untested in the cloud until the run: written without a build on this PC.
        assert_eq!(bay_counts(&counted(), &run()), (Some(4), Some(3)));
        assert_eq!(bay_counts(&counted(), &[[0.0, 0.0, 0.0]]), (None, None));
        let mut module = counted();
        module.insert("columns_mode".to_owned(), json!("module"));
        assert_eq!(bay_counts(&module, &run()), (None, Some(3)));
    }
}
