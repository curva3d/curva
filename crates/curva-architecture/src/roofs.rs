//! Roofs drawn in Curva, built by OPO's `roof-pitched` object (spec `docs/specs/roofs.md`, steps 1
//! and 2).
//!
//! `roof-pitched` takes a rectangle with its sides along x and y. A rectangle drawn at any angle is
//! turned into that frame, built there, and turned back where it was drawn, the way a slab is
//! built where it stands. Each roof keeps its corners as its boundary.
//!
//! The asset `assets/RoofPitched/object.ifcx` is built from `opo-format/library` at
//! `objects/roof-pitched` with `opo build`, the way the wall and slab templates are built.

use crate::convert::{self, MM, Report};
use crate::flat_roofs;
use crate::roof_overhang;
use crate::slabs;
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{BOUNDARY, OpoObject, Rebuilt};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Point};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};

/// The type key of a roof.
pub const ROOF_TYPE: &str = "IfcRoof";

/// The slope a new roof starts with, in degrees, as VisualARQ 3.2 starts it. The library's own
/// starting slope is 30.
pub const DEFAULT_SLOPE: f64 = 32.66;

/// The least and most slope, in degrees, that OPO's roof takes: the limits of its `slope` input in
/// the asset (`assets/RoofPitched/object.ifcx`).
pub const MIN_SLOPE: f64 = 1.0;
/// See [`MIN_SLOPE`].
pub const MAX_SLOPE: f64 = 80.0;

/// The type a roof is given when none is typed.
pub const DEFAULT_TYPE: &str = "Default";

/// The library's pitched roof (class template `IfcRoof`, CC0-1.0), built in: version 0.3.0, which
/// takes no edge list. Roofs keep it until they are given an edge slope.
const ROOF_OBJECT: &[u8] = include_bytes!("../assets/RoofPitched/object.ifcx");

/// The folder the built-in roof is cached in, and the name it goes by.
const ROOF_NAME: &str = "RoofPitched";

/// `roof-pitched` 0.13.1, which takes an edge list (`edge_slopes`), built in beside 0.3.0.
const ROOF_OBJECT_013: &[u8] = include_bytes!("../assets/roof-pitched-0.13.1/object.ifcx");

/// The folder the 0.13.1 roof is cached in.
const ROOF_NAME_013: &str = "RoofPitched0131";

/// The settings key that names the object version a roof was made with. Not an OPO setting: it is
/// taken out before the roof is evaluated.
pub const OBJECT_KEY: &str = "object_version";

/// The version a roof takes once it has an edge slope.
pub const EDGE_VERSION: &str = "0.13.1";

/// The built-in roof a roof's settings name, loaded once per version: 0.3.0 unless the roof was
/// given an edge slope.
pub(crate) fn roof_type(values: &Values) -> Result<&'static (Library, Object), WallError> {
    static ROOF: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    static ROOF_013: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    if values.get(OBJECT_KEY).and_then(Value::as_str) == Some(EDGE_VERSION) {
        return cached(&ROOF_013, || built_in(ROOF_NAME_013, ROOF_OBJECT_013));
    }
    cached(&ROOF, || built_in(ROOF_NAME, ROOF_OBJECT))
}

/// A roof's own settings.
pub type Values = Map<String, Value>;

/// The settings of a roof of `form` (`shed`, `gable` or `hip`) at `slope` degrees: only what
/// differs from the type's own. The form is kept when it is not the type's gable; the slope is
/// always kept, since the type starts at 30 degrees.
#[must_use]
pub fn values(form: &str, slope: f64) -> Values {
    let mut values = Map::new();
    if form != "gable" {
        values.insert("form".to_owned(), json!(form));
    }
    values.insert("slope".to_owned(), json!(slope));
    values
}

/// Sets a roof's form to `form`: `shed`, `gable` or `hip`. Gable is the default, so it is left out
/// of the values. The slopes and the other settings stay as they are, except the gable ends: a
/// 90° edge was written for a gable's end, so it goes when the form changes, and a hip is a hip.
pub fn set_form(values: &mut Values, form: &str) {
    let was = values
        .get("form")
        .and_then(Value::as_str)
        .unwrap_or("gable")
        .to_owned();
    if was != form {
        drop_gable_ends(values);
    }
    if form == "gable" {
        values.remove("form");
    } else {
        values.insert("form".to_owned(), json!(form));
    }
}

/// Takes the 90° edges out of a roof's edge list: the gable ends its form gave or a gable edge set.
/// Other edge slopes stay. The list goes when nothing is left in it.
fn drop_gable_ends(values: &mut Values) {
    let kept: Option<Vec<Value>> = values
        .get("edge_slopes")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter(|entry| entry.get(1).and_then(Value::as_f64) != Some(90.0))
                .cloned()
                .collect()
        });
    match kept {
        None => {}
        Some(kept) if kept.is_empty() => {
            values.remove("edge_slopes");
        }
        Some(kept) => {
            values.insert("edge_slopes".to_owned(), Value::Array(kept));
        }
    }
}

/// Sets a roof's slope to `slope` degrees and puts it back in angle mode: the ridge height that a
/// height-mode roof was given is dropped, so the slope is what decides the roof. Other settings
/// (form, reference, offsets, layers) stay as they are.
pub fn set_slope(values: &mut Values, slope: f64) {
    values.insert("slope".to_owned(), json!(slope));
    values.remove("slope_mode");
    values.remove("ridge_height");
}

/// Where a roof sits and how it stands, as the options give it. Each part is set only when given;
/// lengths are in metres and angles in degrees.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    /// The ridge's height above the boundary: the roof is then given by height, not by slope.
    pub ridge_height: Option<f64>,
    /// The `reference` of OPO's roof: `top`, `core_top`, `centre` or `bottom`.
    pub reference: Option<&'static str>,
    /// The offset from the storey's elevation.
    pub elevation_offset: Option<f64>,
    /// Whether the roof is load bearing; OPO's default is yes.
    pub load_bearing: bool,
    /// A gable's ridge: `x` (along the roof's own x axis), `y`, or `auto` (the longer side).
    pub ridge: Option<&'static str>,
}

/// Sets `placement` in `values` for a roof of `form`. The ridge applies to a gable only; a shed
/// and a hip have none, so it is left out for them.
pub fn place(form: &str, values: &mut Values, placement: &Placement) {
    if let Some(height) = placement.ridge_height {
        values.insert("slope_mode".to_owned(), json!("height"));
        values.insert("ridge_height".to_owned(), json!(height));
    }
    if let Some(reference) = placement.reference {
        values.insert("reference".to_owned(), json!(reference));
    }
    if let Some(offset) = placement.elevation_offset {
        values.insert("elevation_offset".to_owned(), json!(offset));
    }
    if !placement.load_bearing {
        values.insert("load_bearing".to_owned(), json!(false));
    }
    if let Some(along) = placement.ridge.filter(|_| form == "gable") {
        values.insert("ridge_along".to_owned(), json!(along));
    }
}

/// The four corners of a rectangle at any angle, in plan, when `points` are four corners of one:
/// each side at a right angle to the next, and the figure with area. The corners keep their
/// order and their height, which must be the same for all four.
#[must_use]
pub fn rectangle(points: &[Point]) -> Option<[Point; 4]> {
    if points.len() != 4 {
        return None;
    }
    let [p0, p1, p2, p3] = [points[0], points[1], points[2], points[3]];
    if points.iter().any(|p| (p[2] - p0[2]).abs() > 1e-9) {
        return None;
    }
    let e1 = [p1[0] - p0[0], p1[1] - p0[1]];
    let e2 = [p3[0] - p0[0], p3[1] - p0[1]];
    let (l1, l2) = (e1[0].hypot(e1[1]), e2[0].hypot(e2[1]));
    if l1 < 1e-9 || l2 < 1e-9 {
        return None;
    }
    let square = (e1[0] * e2[0] + e1[1] * e2[1]).abs() <= 1e-6 * l1 * l2;
    let closes = (p2[0] - (p1[0] + e2[0])).hypot(p2[1] - (p1[1] + e2[1])) <= 1e-6 * (l1 + l2);
    (square && closes).then_some([p0, p1, p2, p3])
}

/// An outline turned into the frame `roof-pitched` takes: its first corner the origin, its first
/// side along x. Its points, and any hole's, are kept in that frame, in plan, in the model's unit.
struct Frame {
    origin: Point,
    cos: f64,
    sin: f64,
}

impl Frame {
    fn of(outline: &[Point]) -> Self {
        let p0 = outline[0];
        let (ex, ey) = (outline[1][0] - p0[0], outline[1][1] - p0[1]);
        let length = ex.hypot(ey);
        Self {
            origin: p0,
            cos: ex / length,
            sin: ey / length,
        }
    }

    /// A point of the plan in the frame: turned back by the frame's angle, from its origin.
    fn local(&self, p: Point) -> [f64; 2] {
        let (dx, dy) = (p[0] - self.origin[0], p[1] - self.origin[1]);
        [
            dx * self.cos + dy * self.sin,
            -dx * self.sin + dy * self.cos,
        ]
    }
}

/// OPO's roof for this outline, its holes and these settings, built in the frame `roof-pitched`
/// takes.
fn evaluate(
    outline: &[Point],
    holes: &[Vec<Point>],
    values: &Values,
    unit: f64,
) -> Result<Evaluated<'static>, WallError> {
    if outline.len() == 6
        && values
            .get("form")
            .and_then(Value::as_str)
            .unwrap_or("gable")
            != "hip"
    {
        return Err(WallError("an L-shaped roof is a hip".to_owned()));
    }
    let (library, roof) = roof_type(values)?;
    let frame = Frame::of(outline);
    let metres = |p: Point| {
        let q = frame.local(p);
        json!([q[0] * unit / MM, q[1] * unit / MM])
    };
    let mut inputs = Map::new();
    inputs.insert(
        BOUNDARY.to_owned(),
        Value::Array(outline.iter().map(|&p| metres(p)).collect()),
    );
    let holes: Vec<Value> = holes
        .iter()
        .map(|ring| Value::Array(ring.iter().map(|&p| metres(p)).collect()))
        .collect();
    inputs.insert("holes".to_owned(), Value::Array(holes));
    let mut settings = values.clone();
    settings.remove(OBJECT_KEY);
    settings.remove(roof_overhang::OVERHANG_KEY);
    roof.evaluate(library, &settings, &inputs, None)
        .map_err(failed)
}

/// The solids of a roof on `outline` (in plan, in the model's unit, at the height of its first
/// corner), with `holes` cut through every layer, and these settings. `unit` is the model's unit in
/// millimetres. The outline is a rectangle at any angle (four corners), or an L (six corners) for
/// a hip; OPO refuses any other shape.
///
/// # Errors
///
/// When the outline is neither, or OPO refuses the shape or the settings, or a solid cannot be made.
pub fn solids(
    outline: &[Point],
    holes: &[Vec<Point>],
    values: &Values,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    let (moved, settings) = roof_overhang::overhung(outline, values, unit)?;
    let outline: &[Point] = &moved;
    let values: &Values = &settings;
    if outline.len() < 4 || (outline.len() == 4 && rectangle(outline).is_none()) {
        return Err(WallError(
            "a roof's outline is a rectangle, or an L for a hip".to_owned(),
        ));
    }
    let frame = Frame::of(outline);
    let evaluated = evaluate(outline, holes, values, unit)?;
    // OPO's solids come in millimetres, at height zero, in the frame. Turned back and lifted, they
    // are where the outline was drawn; the rows are the transform, as the slabs use them.
    let k = 1.0 / unit;
    let (c, s) = (frame.cos, frame.sin);
    let to_model = [
        [c * k, s * k, 0.0, 0.0],
        [-s * k, c * k, 0.0, 0.0],
        [0.0, 0.0, k, 0.0],
        [frame.origin[0], frame.origin[1], outline[0][2], 1.0],
    ];
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        if let Some(body) = convert::body(&part.body, &mut report).map_err(failed)? {
            solids.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(solids)
}

/// Rebuilds each roof of `ids`, adding its copy to `out`, or its id and the reason to `failed`.
pub(crate) fn rebuild_each(
    doc: &Document,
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

/// A roof object's copy, as the document keeps it.
///
/// # Errors
///
/// When the object has no rectangle, or as [`solids`].
fn rebuild(id: u64, object: &OpoObject, unit: f64) -> Result<Rebuilt, WallError> {
    let corners = object
        .inputs
        .get(BOUNDARY)
        .ok_or_else(|| WallError(format!("roof {id} has no outline")))?;
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| object.inputs.get(&slabs::hole(n)).cloned())
        .collect();
    let built = object.values.clone();
    let (eaves, _) = roof_overhang::overhung(corners, &object.values, unit)?;
    let bodies = if flat_roofs::is_flat(&built) {
        flat_roofs::solids(corners, &holes, &built, unit)?
    } else {
        solids(corners, &holes, &built, unit)?
    };
    // A square cut or skylight with no roof above its centre is left out, and counted for the command bar.
    let cuts = crate::roof_square::cuts_of(object);
    let skylights = crate::roof_square::skylights_of(object);
    let mut squares = crate::roof_square::laid_cuts(&bodies, &cuts);
    squares.extend(crate::roof_square::laid_cuts(&bodies, &skylights));
    let (bodies, missing) =
        crate::roof_square::apply(bodies, &cuts, &skylights, unit).map_err(failed)?;
    // The command bar hears of a rise in the openings off the roof once: when a change makes the number
    // go up for this roof, not on each rebuild that finds the same number.
    thread_local! {
        static OFF_ROOF: std::cell::RefCell<std::collections::HashMap<u64, usize>> =
            std::cell::RefCell::new(std::collections::HashMap::new());
    }
    let before = OFF_ROOF.with(|off| off.borrow_mut().insert(id, missing).unwrap_or(0));
    if missing > before {
        let text =
            format!("{missing} roof openings no longer lie on the roof, so they are left out");
        curva_document::log_file::say("ui.roof.openings_gone", vec![missing.to_string()], &text);
    }
    let ridges = ridge_edges(&bodies);
    let shapes = bodies.into_iter().map(Shape::Body).collect();
    Ok(Rebuilt {
        object: id,
        key: format!("roof {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: Some(plan_lines(&eaves, &holes, &ridges, &squares)),
    })
}

/// A roof's plan lines: its eaves (its outline, with any overhang), its holes and its ridges,
/// hips and valleys, each side a line between two corners, category `roof`. An L-shaped roof
/// keeps its inner corner, which a convex hull would lose.
fn plan_lines(
    eaves: &[Point],
    holes: &[Vec<Point>],
    ridges: &[(Point, Point)],
    squares: &[Vec<Point>],
) -> curva_document::plan::PlanData {
    let rings = std::iter::once(eaves)
        .chain(holes.iter().map(Vec::as_slice))
        .chain(squares.iter().map(Vec::as_slice))
        .flat_map(|ring| {
            let n = ring.len();
            (0..n).filter_map(move |i| curva_kernel::Curve::line(ring[i], ring[(i + 1) % n]).ok())
        });
    let ridge_lines = ridges
        .iter()
        .filter_map(|&(a, b)| curva_kernel::Curve::line(a, b).ok());
    let curves = rings
        .chain(ridge_lines)
        .map(|curve| curva_document::plan::PlanCurve {
            curve,
            role: curva_document::plan::PlanRole::Projected,
            category: "roof".to_owned(),
            level: curva_document::plan::Level::Medium,
            hatch: None,
        })
        .collect();
    curva_document::plan::PlanData {
        curves,
        ..curva_document::plan::PlanData::default()
    }
}

/// The roof's ridges, hips and valleys: the edges two sloping faces of the built roof share, where
/// their normals differ, seen from above. Faces that do not slope up (walls, the eaves' edges) are
/// left out, so an edge with only one sloping face beside it is not a ridge.
pub fn ridge_edges(bodies: &[Body]) -> Vec<(Point, Point)> {
    let mut edges: std::collections::BTreeMap<[i64; 6], Vec<(Point, Point, Point)>> =
        std::collections::BTreeMap::new();
    for body in bodies {
        let Ok(mesh) = body.mesh() else { continue };
        for tri in &mesh.triangles {
            let p = tri.map(|i| mesh.positions[i as usize]);
            let mut n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let len = dot(n, n).sqrt();
            if len < 1e-12 {
                continue;
            }
            let mut out = [0.0; 3];
            for &i in tri {
                let normal = mesh.normals[i as usize];
                out = [out[0] + normal[0], out[1] + normal[1], out[2] + normal[2]];
            }
            if dot(n, out) < 0.0 {
                n = [-n[0], -n[1], -n[2]];
            }
            let unit = [n[0] / len, n[1] / len, n[2] / len];
            if unit[2] <= 1e-9 {
                continue;
            }
            for (a, b) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] {
                edges.entry(edge_key(a, b)).or_default().push((unit, a, b));
            }
        }
    }
    edges
        .values()
        .filter_map(|faces| match faces.as_slice() {
            [(n1, a, b), (n2, _, _)] if dot(*n1, *n2) < 1.0 - 1e-6 => {
                Some(([a[0], a[1], 0.0], [b[0], b[1], 0.0]))
            }
            _ => None,
        })
        .collect()
}

/// An edge's key: its two ends rounded to a micrometre, in either order.
fn edge_key(a: Point, b: Point) -> [i64; 6] {
    let round = |p: Point| p.map(|c| (c * 1e6).round() as i64);
    let (x, y) = (round(a), round(b));
    if x <= y {
        [x[0], x[1], x[2], y[0], y[1], y[2]]
    } else {
        [y[0], y[1], y[2], x[0], x[1], x[2]]
    }
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Gives edge `edge` (counted from 1 along the boundary) its own slope of `angle` degrees, 90 for a
/// gable edge. The roof becomes a slope for each edge (`by_edge`), and every other edge keeps its
/// own entry, or the roof's slope when it has none. An entry for this edge is replaced.
pub fn set_edge_slope(values: &mut Values, edge: u64, angle: f64) {
    values.insert("form".to_owned(), json!("by_edge"));
    let mut list: Vec<Value> = values
        .get("edge_slopes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    list.retain(|entry| entry.get(0).and_then(Value::as_u64) != Some(edge));
    list.push(json!([edge, angle]));
    values.insert("edge_slopes".to_owned(), Value::Array(list));
}

/// The gable ends of a gable roof on a rectangle, as edge numbers counted from 1 (edge n runs from
/// point n to point n + 1, the last back to point 1). The ridge runs along `along`: `x` and `y` are
/// the rectangle's own axes, turned so that its first edge is nearest the plan's x (for a rectangle
/// on the axes, these are the plan's x and y), and `auto` is along its longer side, as the object
/// takes it. `long` and `short` are the longer and the shorter side (`auto` is `long`). The gable ends are the
/// edges at a right angle to the ridge. `None` when the outline is
/// not a rectangle.
#[must_use]
pub fn gable_ends(boundary: &[Point], along: &str) -> Option<Vec<u64>> {
    if boundary.len() != 4 {
        return None;
    }
    let edge = |n: usize| {
        let (a, b) = (boundary[n], boundary[(n + 1) % 4]);
        [b[0] - a[0], b[1] - a[1]]
    };
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    let length = |a: [f64; 2]| dot(a, a).sqrt();
    for n in 0..4 {
        let (e, f) = (edge(n), edge((n + 1) % 4));
        if length(e) < 1e-12 || dot(e, f).abs() > 1e-9 * length(e) * length(f) {
            return None;
        }
    }
    let quarter = std::f64::consts::FRAC_PI_2;
    let angle = edge(0)[1].atan2(edge(0)[0]);
    let turn = angle - (angle / quarter).round() * quarter;
    let (u, v) = ([turn.cos(), turn.sin()], [-turn.sin(), turn.cos()]);
    let extent = |axis: [f64; 2]| {
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for p in boundary {
            let s = dot([p[0], p[1]], axis);
            low = low.min(s);
            high = high.max(s);
        }
        high - low
    };
    let long_is_u = extent(u) >= extent(v);
    let along_u = match along {
        "x" => true,
        "y" => false,
        "short" => !long_is_u,
        _ => long_is_u,
    };
    let ridge = if along_u { u } else { v };
    let ends = (0..4)
        .filter(|&n| dot(edge(n), ridge).abs() <= 1e-9 * length(edge(n)))
        .map(|n| n as u64 + 1)
        .collect();
    Some(ends)
}

/// Why a roof cannot take one edge's own slope. Each has a message key in the locale file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeRefusal {
    /// The roof is set by its ridge height, not its slope.
    Height,
    /// A shed roof, whose edges are not yet written as a list.
    Shed,
    /// A gable on an outline that is not an axis-aligned rectangle.
    Rectangle,
}

impl EdgeRefusal {
    /// The message key of this refusal.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Height => "error.roofedge.height",
            Self::Shed => "error.roofedge.shed",
            Self::Rectangle => "error.roofedge.rectangle",
        }
    }
}

/// Gives boundary edge `edge` its own slope of `angle` degrees, 90 for a gable end, so only that
/// edge changes. A gable's two gable ends are written into the list first, so giving one side
/// another slope keeps the gables. A hip roof needs nothing more. A shed roof, and a roof set by
/// its ridge height, are refused, and nothing is written then.
///
/// # Errors
///
/// The [`EdgeRefusal`] that says why the roof refuses.
pub fn edge_slope(
    values: &mut Values,
    boundary: &[Point],
    edge: u64,
    angle: f64,
) -> Result<(), EdgeRefusal> {
    if values.get("slope_mode").and_then(Value::as_str) == Some("height") {
        return Err(EdgeRefusal::Height);
    }
    let form = values
        .get("form")
        .and_then(Value::as_str)
        .unwrap_or("gable")
        .to_owned();
    match form.as_str() {
        "shed" => Err(EdgeRefusal::Shed),
        "gable" => {
            let along = values
                .get("ridge_along")
                .and_then(Value::as_str)
                .unwrap_or("auto")
                .to_owned();
            let Some(ends) = gable_ends(boundary, &along) else {
                return Err(EdgeRefusal::Rectangle);
            };
            for end in ends.into_iter().filter(|end| *end != edge) {
                set_edge_slope(values, end, 90.0);
            }
            set_edge_slope(values, edge, angle);
            values.insert(OBJECT_KEY.to_owned(), json!(EDGE_VERSION));
            Ok(())
        }
        _ => {
            set_edge_slope(values, edge, angle);
            values.insert(OBJECT_KEY.to_owned(), json!(EDGE_VERSION));
            Ok(())
        }
    }
}

#[cfg(test)]
mod form_change_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_gable_turned_to_a_hip_has_no_gable_ends_left_in_its_edges() {
        let mut values = values("gable", 35.0);
        set_edge_slope(&mut values, 2, 90.0);
        set_edge_slope(&mut values, 4, 90.0);
        set_form(&mut values, "hip");
        assert_eq!(values.get("form"), Some(&json!("hip")));
        assert!(
            values.get("edge_slopes").is_none(),
            "{:?}",
            values.get("edge_slopes")
        );
    }

    #[test]
    fn a_custom_edge_slope_survives_a_change_of_form_but_its_gable_ends_do_not() {
        let mut values = values("gable", 35.0);
        set_edge_slope(&mut values, 2, 90.0);
        set_edge_slope(&mut values, 4, 90.0);
        set_edge_slope(&mut values, 1, 40.0);
        set_form(&mut values, "hip");
        assert_eq!(
            values.get("edge_slopes"),
            Some(&json!([[1, 40.0]])),
            "only the 40° edge is left"
        );
    }

    #[test]
    fn a_form_set_again_keeps_its_edges() {
        let mut values = values("gable", 35.0);
        set_edge_slope(&mut values, 2, 90.0);
        let before = values.get("edge_slopes").cloned();
        set_form(&mut values, "by_edge");
        assert_eq!(values.get("edge_slopes").cloned(), before);
    }
}

#[cfg(test)]
#[path = "roofs_tests.rs"]
mod roofs_tests;
#[cfg(test)]
#[path = "roofs_volume_tests.rs"]
mod roofs_volume_tests;

#[cfg(test)]
mod turned_gable_tests {
    use super::gable_ends;

    fn turned(points: [[f64; 2]; 4], degrees: f64) -> Vec<[f64; 3]> {
        let (s, c) = degrees.to_radians().sin_cos();
        points
            .iter()
            .map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c, 0.0])
            .collect()
    }

    #[test]
    fn a_rectangle_turned_by_thirty_degrees_has_the_gable_ends_of_the_straight_one() {
        let straight = [[0.0, 0.0], [6000.0, 0.0], [6000.0, 4000.0], [0.0, 4000.0]];
        let rotated = turned(straight, 30.0);
        let straight: Vec<[f64; 3]> = straight.iter().map(|p| [p[0], p[1], 0.0]).collect();
        for along in ["x", "y", "auto"] {
            assert_eq!(
                gable_ends(&rotated, along),
                gable_ends(&straight, along),
                "{along}"
            );
        }
    }

    #[test]
    fn an_axis_aligned_rectangle_keeps_its_gable_ends() {
        let boundary = turned(
            [[0.0, 0.0], [6000.0, 0.0], [6000.0, 4000.0], [0.0, 4000.0]],
            0.0,
        );
        assert_eq!(gable_ends(&boundary, "auto"), Some(vec![2, 4]));
        assert_eq!(gable_ends(&boundary, "y"), Some(vec![1, 3]));
    }

    #[test]
    fn a_parallelogram_is_not_a_rectangle() {
        let boundary = [
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [7000.0, 4000.0, 0.0],
            [1000.0, 4000.0, 0.0],
        ];
        assert_eq!(gable_ends(&boundary, "auto"), None);
    }
}
