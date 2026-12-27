//! Railings (spec `docs/specs/railings.md`): OPO's railing / guard (`railing-guard`), built into
//! Curva as the wall and slab are.
//!
//! A railing object keeps the path it follows as the input [`PATH`], in the model's unit with the
//! height of each point, and its own settings as values (lengths in metres, as OPO has them). It
//! is built where it stands; OPO works with the path in metres, so only the unit changes.

use crate::convert::{self, MM, Report};
use crate::railing_gaps::{Gap, Gate, HingeEnd, Swing};
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{OpoObject, Rebuilt};
use curva_document::{Document, Shape};
use curva_document::plan::{
    HatchDef, HatchSpec, Level, PlanCurve, PlanData, PlanHatch, PlanRole,
};
use curva_kernel::{Body, Curve, Point};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};

pub use curva_document::opo::PATH;

/// The type key of the built-in railing.
pub const RAILING_TYPE: &str = "railing-guard";

/// The OPO library's railing / guard (CC0-1.0).
const RAILING_OBJECT: &[u8] = include_bytes!("../assets/railing-guard/object.ifcx");

/// The built-in railing type's file, as a document keeps it.
#[must_use]
pub fn railing_type_file() -> &'static [u8] {
    RAILING_OBJECT
}

/// The built-in railing type, loaded once.
pub(crate) fn railing_type() -> Result<&'static (Library, Object), WallError> {
    static RAILING: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&RAILING, || built_in(RAILING_TYPE, RAILING_OBJECT))
}

/// A railing's own settings.
pub type Values = Map<String, Value>;

/// What a railing's infill is made of (OPO's `infill`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Infill {
    /// Vertical balusters.
    #[default]
    Balusters,
    /// Horizontal rails.
    Rails,
    /// A glass panel.
    Glass,
    /// A mesh or sheet panel.
    Mesh,
    /// A handrail alone, on brackets from a wall: no posts and no infill.
    Handrail,
}

impl Infill {
    /// Every infill, in the order offered.
    pub const ALL: [Infill; 5] = [
        Infill::Balusters,
        Infill::Rails,
        Infill::Glass,
        Infill::Mesh,
        Infill::Handrail,
    ];

    /// Its name as typed and shown in the command's options.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Infill::Balusters => "Balusters",
            Infill::Rails => "Rails",
            Infill::Glass => "Glass",
            Infill::Mesh => "Mesh",
            Infill::Handrail => "Handrail",
        }
    }

    /// The infill a name means, whatever its capitals.
    #[must_use]
    pub fn named(name: &str) -> Option<Infill> {
        Self::ALL
            .into_iter()
            .find(|i| i.name().eq_ignore_ascii_case(name))
    }

    /// The infill OPO's values mean.
    #[must_use]
    pub fn from_values(values: &Values) -> Infill {
        if values.get("mount").and_then(Value::as_str) == Some("wall") {
            return Infill::Handrail;
        }
        match values.get("infill").and_then(Value::as_str) {
            Some("rails") => Infill::Rails,
            Some("glass") => Infill::Glass,
            Some("mesh") => Infill::Mesh,
            _ => Infill::Balusters,
        }
    }
}

/// What the Railing command sets, in the model's unit where it is a length. A length of `None`
/// is the type's own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RailingSettings {
    /// The infill.
    pub infill: Infill,
    /// The height of the top rail above the path.
    pub height: Option<f64>,
    /// The width of the posts (square).
    pub post_size: Option<f64>,
    /// The diameter of the top rail.
    pub rail_diameter: Option<f64>,
    /// The diameter of balusters and horizontal rails.
    pub baluster_diameter: Option<f64>,
    /// The centre-to-centre spacing of balusters.
    pub baluster_spacing: Option<f64>,
    /// The largest distance between posts.
    pub post_spacing: Option<f64>,
    /// How far the top rail moves up (positive) or down from its place, in millimetres.
    pub rail_lift: Option<f64>,
    /// How far the top rail stops short of the path's first point, along the rail, in millimetres.
    pub rail_stop_start: Option<f64>,
    /// How far the top rail stops short of the path's last point, along the rail, in millimetres.
    pub rail_stop_end: Option<f64>,
}

impl RailingSettings {
    /// The values a railing keeps, in OPO's metres: only what differs from the type's own.
    /// `unit` is the model's unit in millimetres.
    #[must_use]
    pub fn values(&self, unit: f64) -> Values {
        let mut values = Map::new();
        match self.infill {
            Infill::Balusters => {}
            Infill::Rails => {
                values.insert("infill".into(), json!("rails"));
            }
            Infill::Glass => {
                values.insert("infill".into(), json!("glass"));
            }
            Infill::Mesh => {
                values.insert("infill".into(), json!("mesh"));
            }
            Infill::Handrail => {
                values.insert("mount".into(), json!("wall"));
                // A wall handrail is a rail alone, and that rail is the handrail.
                values.insert("top_is_handrail".into(), json!(true));
            }
        }
        let lengths = [
            ("height", self.height),
            ("post_size", self.post_size),
            ("top_rail_diameter", self.rail_diameter),
            ("infill_diameter", self.baluster_diameter),
            ("post_spacing", self.post_spacing),
            ("rail_lift", self.rail_lift),
            ("rail_stop_start", self.rail_stop_start),
            ("rail_stop_end", self.rail_stop_end),
        ];
        for (name, length) in lengths {
            if let Some(length) = length {
                values.insert(name.into(), json!(length * unit / MM));
            }
        }
        if let Some(spacing) = self.baluster_spacing {
            values.insert("baluster_mode".into(), json!("spacing"));
            values.insert("baluster_spacing".into(), json!(spacing * unit / MM));
        }
        values
    }
}

/// The height of a railing's top rail above its path, in millimetres: its own or the type's 1 m.
#[must_use]
pub fn height_mm(values: &Values) -> f64 {
    values
        .get("height")
        .and_then(Value::as_f64)
        .map_or(1000.0, |m| m * MM)
}

/// The width of a railing's posts, in millimetres: its own or the type's 50 mm.
#[must_use]
pub fn post_size_mm(values: &Values) -> f64 {
    values
        .get("post_size")
        .and_then(Value::as_f64)
        .map_or(50.0, |m| m * MM)
}

/// A path as OPO takes it: in metres, with the height of each point.
fn metres(path: &[Point], unit: f64) -> Value {
    let metres = |v: f64| v * unit / MM;
    Value::Array(
        path.iter()
            .map(|p| json!([metres(p[0]), metres(p[1]), metres(p[2])]))
            .collect(),
    )
}

/// OPO's railing for this path and these settings.
fn evaluate(path: &[Point], values: &Values, unit: f64) -> Result<Evaluated<'static>, WallError> {
    let (library, railing) = railing_type()?;
    let mut inputs = Map::new();
    inputs.insert(PATH.to_owned(), metres(path, unit));
    railing
        .evaluate(library, values, &inputs, None)
        .map_err(failed)
}

/// The solids of a railing, in the model's unit, where they stand: posts, rail and infill, each
/// of its own. `values` are the railing's own settings and `unit` the model's unit in
/// millimetres.
///
/// # Errors
///
/// When the path is not one OPO accepts (two points at least, one after another not alike), or a
/// solid cannot be made.
/// A railing's run length in metres: its path measured along the slope, in the model's unit
/// `unit` (millimetres per unit). Sums the segments of the path, as a member's length is.
#[must_use]
pub fn run_length_m(path: &[Point], unit: f64) -> f64 {
    let units: f64 = path
        .windows(2)
        .map(|p| {
            let (a, b) = (p[0], p[1]);
            ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
        })
        .sum();
    units * unit / 1000.0
}

pub fn solids(path: &[Point], values: &Values, unit: f64) -> Result<Vec<Body>, WallError> {
    if path.len() < 2 {
        return Err(WallError("a railing needs a path of two points".to_owned()));
    }
    let evaluated = evaluate(path, values, unit)?;
    // OPO's solids come in millimetres, where the path is.
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate().take(3) {
        row[i] = 1.0 / unit;
    }
    to_model[3][3] = 1.0;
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

/// Rebuilds each railing of `ids`, adding its copy to `out`, or its id and the reason to `failed`.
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

/// The distance from the path's first point to each of its points, in the model's unit.
fn cumulative(path: &[Point]) -> Vec<f64> {
    let mut out = vec![0.0];
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        out.push(out.last().copied().unwrap_or(0.0) + d);
    }
    out
}

/// The point at distance `d` along the path, on the segment that holds it.
fn point_at(path: &[Point], cum: &[f64], d: f64) -> Point {
    for i in 0..path.len() - 1 {
        if d <= cum[i + 1] {
            let span = cum[i + 1] - cum[i];
            let t = if span > 0.0 { (d - cum[i]) / span } else { 0.0 };
            let (a, b) = (path[i], path[i + 1]);
            return std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
        }
    }
    path[path.len() - 1]
}

/// Whether a corner of the path lies strictly inside the stretch from `from` to `to` (distances
/// along the path, in the model's unit). A gate's leaf may not cover one.
#[must_use]
pub fn corner_within(path: &[Point], from: f64, to: f64) -> bool {
    cumulative(path).iter().any(|&c| c > from && c < to)
}

/// The path between two distances along it, in the model's unit, with its corners: the piece a
/// gap would take out. Empty when the stretch is back to front.
#[must_use]
pub fn stretch(path: &[Point], from: f64, to: f64) -> Vec<Point> {
    let total = cumulative(path).last().copied().unwrap_or(0.0);
    if to <= from {
        return Vec::new();
    }
    runs_without_gaps(path, &[(0.0, from), (to, total)])
        .into_iter()
        .next()
        .unwrap_or_default()
}

/// The pieces of a railing's path left when its gaps are cut out. A gap is a stretch `(from, to)`
/// of distance along the path, in the model's unit; each piece ends at a gap's edge, where an end
/// post stands. The gaps keep their distances, so they stay where they are when the path changes length.
#[must_use]
pub fn runs_without_gaps(path: &[Point], gaps: &[(f64, f64)]) -> Vec<Vec<Point>> {
    if path.len() < 2 {
        return Vec::new();
    }
    let cum = cumulative(path);
    let total = cum.last().copied().unwrap_or(0.0);
    let mut gaps: Vec<(f64, f64)> = gaps
        .iter()
        .map(|&(a, b)| (a.clamp(0.0, total), b.clamp(0.0, total)))
        .filter(|(a, b)| b > a)
        .collect();
    gaps.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut pieces = Vec::new();
    let mut start = 0.0;
    for (a, b) in gaps {
        if a > start {
            pieces.push((start, a));
        }
        start = start.max(b);
    }
    if total > start {
        pieces.push((start, total));
    }
    pieces
        .into_iter()
        .map(|(a, b)| {
            let mut points = vec![point_at(path, &cum, a)];
            for (i, &c) in cum.iter().enumerate() {
                if c > a && c < b {
                    points.push(path[i]);
                }
            }
            points.push(point_at(path, &cum, b));
            points
        })
        .collect()
}

/// The gaps a railing keeps in its values, `[from, to]` pairs in OPO's metres, as distances in the
/// model's unit (millimetres per unit `unit`).
fn gaps_of(values: &Values, unit: f64) -> Vec<Gap> {
    crate::railing_gaps::gaps_from_values(values, unit)
}

/// The lines of the top rail in plan: two per segment of the path, each `half` either side of it,
/// as pairs of plan points in the model's unit. The rail's real width is what the lines are apart.
fn rail_lines(path: &[Point], half: f64) -> Vec<([f64; 2], [f64; 2])> {
    let mut lines = Vec::new();
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 0.0 {
            continue;
        }
        let (nx, ny) = (-dy / len * half, dx / len * half);
        lines.push(([a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny]));
        lines.push(([a[0] - nx, a[1] - ny], [b[0] - nx, b[1] - ny]));
    }
    lines
}

/// A square of `side` centred on each point of the path, as four plan points: where the posts
/// stand. Drawn as outlines for now; the filling is not yet made.
fn post_squares(path: &[Point], side: f64) -> Vec<[[f64; 2]; 4]> {
    let h = side / 2.0;
    path.iter()
        .map(|p| {
            [
                [p[0] - h, p[1] - h],
                [p[0] + h, p[1] - h],
                [p[0] + h, p[1] + h],
                [p[0] - h, p[1] + h],
            ]
        })
        .collect()
}

/// A railing's plan: its top rail as two lines at its real width, and each post as a square, seen
/// from above. The rail's diameter and the post size are the values in OPO's metres.
fn plan_of(path: &[Point], values: &Values, unit: f64) -> PlanData {
    let rail = values
        .get("rail_diameter")
        .and_then(Value::as_f64)
        .map_or(50.0, |m| m * MM)
        / unit;
    let post = post_size_mm(values) / unit;
    let mut curves = Vec::new();
    for (a, b) in rail_lines(path, rail / 2.0) {
        if let Ok(curve) = Curve::line([a[0], a[1], 0.0], [b[0], b[1], 0.0]) {
            curves.push(PlanCurve {
                curve,
                role: PlanRole::Projected,
                category: "railing".to_owned(),
                level: Level::Medium,
                hatch: None,
            });
        }
    }
    let mut hatches = Vec::new();
    for square in post_squares(path, post) {
        let points: Vec<Point> = square.iter().map(|p| [p[0], p[1], 0.0]).collect();
        if let Ok(curve) = Curve::polyline(points, true) {
            // A post is filled solid, as the plan's solid areas are, and outlined.
            hatches.push(PlanHatch {
                loops: vec![curve.clone()],
                layer: 0,
                level: Level::Medium,
                hatch: post_fill(),
            });
            curves.push(PlanCurve {
                curve,
                role: PlanRole::Projected,
                category: "railing post".to_owned(),
                level: Level::Medium,
                hatch: None,
            });
        }
    }
    PlanData {
        curves,
        hatches,
        ..PlanData::default()
    }
}

/// The material of a railing's posts in the library's railing type.
const POST_MATERIAL: &str = "steel";
/// The material keys the post fill is looked up under, in order: steel, then stainless steel, the
/// built-in hatch files' steel with a fill.
const POST_MATERIALS: [&str; 2] = ["steel", "stainless_steel"];

/// The fill of a railing's posts in plan, from the plan style.
fn post_fill() -> HatchDef {
    // The posts are the library's steel. The built-in hatch files define no plain steel, but they
    // do define stainless steel, a steel with its own dark solid fill, so that is the fill used.
    let table = crate::hatch_defs::materials();
    POST_MATERIALS
        .iter()
        .find_map(|key| table.get(*key).cloned())
        .unwrap_or_else(|| HatchDef {
            material: POST_MATERIAL.to_owned(),
            spec: None,
        })
}

/// The clearance a gate's leaf keeps from the railing either side of its gap, in millimetres.
const GATE_CLEARANCE_MM: f64 = 1.0;

/// The gap's leaf in the model: the path between the gap's ends, a millimetre clear of each, so it
/// stands in the gap without touching the railing either side. `None` when the gap is too short.
fn gate_closed_leaf(path: &[Point], gap: &Gap, unit: f64) -> Option<Vec<Point>> {
    let clear = GATE_CLEARANCE_MM / unit;
    let total = cumulative(path).last().copied().unwrap_or(0.0);
    let (a, b) = (gap.from + clear, gap.to - clear);
    if b <= a {
        return None;
    }
    runs_without_gaps(path, &[(0.0, a), (b, total)]).into_iter().next()
}

/// A gate's open leaf in plan, seen from above: its hinge, and the arc its far end swings through
/// from closed (first point) to a quarter turn to the swing side (last point). The swing is seen
/// from the path's direction of travel, from start to end, whichever end the hinge is on.
fn gate_open(path: &[Point], gap: &Gap, gate: Gate, unit: f64) -> Option<([f64; 2], Vec<[f64; 2]>)> {
    let clear = GATE_CLEARANCE_MM / unit;
    let cum = cumulative(path);
    let (hinge_d, far_d, travel) = match gate.hinge {
        HingeEnd::Start => (gap.from + clear, gap.to - clear, 1.0),
        HingeEnd::End => (gap.to - clear, gap.from + clear, -1.0),
    };
    let hinge_p = point_at(path, &cum, hinge_d);
    let far_p = point_at(path, &cum, far_d);
    let hinge = [hinge_p[0], hinge_p[1]];
    let far = [far_p[0], far_p[1]];
    let width = ((far[0] - hinge[0]).powi(2) + (far[1] - hinge[1]).powi(2)).sqrt();
    if width <= 0.0 {
        return None;
    }
    let along = [(far[0] - hinge[0]) / width, (far[1] - hinge[1]) / width];
    let side = match gate.swing {
        Swing::Left => 1.0,
        Swing::Right => -1.0,
    };
    // Turns the leaf's own direction `along` to the swing side of the path's travel.
    let turn = side * travel;
    const STEPS: usize = 16;
    let arc = (0..=STEPS)
        .map(|i| {
            let angle = std::f64::consts::FRAC_PI_2 * i as f64 / STEPS as f64;
            gate_leaf_end(along, hinge, width, angle, turn)
        })
        .collect();
    Some((hinge, arc))
}

/// The plan of a gate's open leaf: its line from the hinge, and its quarter arc, as the doors
/// draw their swing.
fn gate_plan(path: &[Point], gap: &Gap, gate: Gate, unit: f64) -> Vec<PlanCurve> {
    let Some((hinge, arc)) = gate_open(path, gap, gate, unit) else {
        return Vec::new();
    };
    let mut curves = Vec::new();
    if let Some(&open) = arc.last() {
        if let Ok(curve) = Curve::line([hinge[0], hinge[1], 0.0], [open[0], open[1], 0.0]) {
            curves.push(swing_curve(curve));
        }
    }
    let points: Vec<Point> = arc.iter().map(|p| [p[0], p[1], 0.0]).collect();
    if let Ok(curve) = Curve::polyline(points, false) {
        curves.push(swing_curve(curve));
    }
    curves
}

fn swing_curve(curve: Curve) -> PlanCurve {
    PlanCurve {
        curve,
        role: PlanRole::Swing,
        category: "railing gate".to_owned(),
        level: Level::Medium,
        hatch: None,
    }
}

/// A railing object's copy, as the document keeps it.
fn rebuild(id: u64, object: &OpoObject, unit: f64) -> Result<Rebuilt, WallError> {
    let path = object
        .inputs
        .get(PATH)
        .filter(|path| path.len() >= 2)
        .ok_or_else(|| WallError(format!("railing {id} has no path")))?;
    // The railing is built in its pieces: the path with its gaps cut out, each piece with its posts.
    let mut shapes = Vec::new();
    let mut plan = PlanData::default();
    let gaps = gaps_of(&object.values, unit);
    let cuts: Vec<(f64, f64)> = gaps.iter().map(|gap| (gap.from, gap.to)).collect();
    for run in runs_without_gaps(path, &cuts) {
        shapes.extend(
            solids(&run, &object.values, unit)?
                .into_iter()
                .map(Shape::Body),
        );
        let run_plan = plan_of(&run, &object.values, unit);
        plan.curves.extend(run_plan.curves);
        plan.hatches.extend(run_plan.hatches);
    }
    // A gate's leaf: closed in the solids, open in plan as its line and quarter arc.
    for gap in &gaps {
        let Some(gate) = gap.gate else { continue };
        if let Some(leaf) = gate_closed_leaf(path, gap, unit) {
            shapes.extend(
                solids(&leaf, &object.values, unit)?
                    .into_iter()
                    .map(Shape::Body),
            );
        }
        plan.curves.extend(gate_plan(path, gap, gate, unit));
    }
    Ok(Rebuilt {
        object: id,
        key: format!("railing {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: Some(plan),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(z: f64) -> Vec<Point> {
        vec![[0.0, 0.0, z], [3000.0, 0.0, z], [3000.0, 2000.0, z]]
    }

    fn bounds(solids: &[Body]) -> ([f64; 3], [f64; 3]) {
        let all: Vec<_> = solids
            .iter()
            .filter_map(|b| Shape::Body(b.clone()).bounds())
            .collect();
        let low = std::array::from_fn(|k| all.iter().map(|b| b.0[k]).fold(f64::MAX, f64::min));
        let high = std::array::from_fn(|k| all.iter().map(|b| b.1[k]).fold(f64::MIN, f64::max));
        (low, high)
    }

    #[test]
    #[ignore = "blocked on opo-format/library#211: OPO has no exact geometry for the railing top rail and panel steps yet"]
    fn a_railing_follows_its_path_and_stands_a_metre_high() {
        let solids = solids(&path(3000.0), &Map::new(), 1.0).expect("builds");
        assert!(
            solids.len() > 10,
            "posts, rail and balusters: {}",
            solids.len()
        );
        let (low, high) = bounds(&solids);
        assert!((high[2] - 4000.0).abs() < 30.0, "top {high:?}");
        assert!((low[2] - 3000.0).abs() < 1.0, "foot {low:?}");
        assert!(
            low[0] < 1.0 && high[0] > 2990.0 && high[1] > 1990.0,
            "{low:?} {high:?}"
        );
    }

    #[test]
    #[ignore = "blocked on opo-format/library#211: OPO has no exact geometry for the railing top rail and panel steps yet"]
    fn height_and_infill_are_its_settings() {
        let settings = RailingSettings {
            infill: Infill::Glass,
            height: Some(1100.0),
            ..RailingSettings::default()
        };
        let values = settings.values(1.0);
        let glass = solids(&path(0.0), &values, 1.0).expect("builds");
        let balusters = solids(&path(0.0), &Map::new(), 1.0).expect("builds");
        assert!(glass.len() < balusters.len(), "a panel is fewer solids");
        let (_, high) = bounds(&glass);
        assert!((high[2] - 1100.0).abs() < 30.0, "{high:?}");
        assert_eq!(Infill::from_values(&values), Infill::Glass);
    }

    #[test]
    #[ignore = "blocked on opo-format/library#211: OPO has no exact geometry for the railing top rail and panel steps yet"]
    fn a_handrail_is_a_rail_alone() {
        let settings = RailingSettings {
            infill: Infill::Handrail,
            ..RailingSettings::default()
        };
        let values = settings.values(1.0);
        assert_eq!(Infill::from_values(&values), Infill::Handrail);
        let rail = solids(&path(0.0), &values, 1.0).expect("builds");
        let guard = solids(&path(0.0), &Map::new(), 1.0).expect("builds");
        assert!(
            rail.len() < guard.len() / 2,
            "{} {}",
            rail.len(),
            guard.len()
        );
    }

    #[test]
    #[ignore = "blocked on opo-format/library#211: OPO has no exact geometry for the railing top rail and panel steps yet"]
    fn a_path_in_inches_is_built_in_inches() {
        let unit = 25.4;
        let inches: Vec<Point> = path(0.0).iter().map(|p| p.map(|c| c / unit)).collect();
        let solids = solids(&inches, &Map::new(), unit).expect("builds");
        let (_, high) = bounds(&solids);
        assert!((high[2] - 1000.0 / unit).abs() < 2.0, "{high:?}");
    }

    #[test]
    #[ignore = "blocked on opo-format/library#211: OPO has no exact geometry for the railing top rail and panel steps yet"]
    fn a_railing_object_in_a_document_is_built() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let id = doc.add_opo(OpoObject::new(RAILING_TYPE).with_input(PATH, path(0.0)));
        doc.refresh_history();
        assert!(doc.opo_object(id).and_then(|o| o.built).is_some());
    }

    #[test]
    fn a_rail_lift_and_its_stops_are_kept_in_metres() {
        let settings = RailingSettings {
            rail_lift: Some(40.0),
            rail_stop_start: Some(100.0),
            rail_stop_end: Some(0.0),
            ..RailingSettings::default()
        };
        let values = settings.values(1.0);
        let metres = |key: &str| values.get(key).and_then(|v| v.as_f64());
        assert!((metres("rail_lift").expect("kept") - 0.04).abs() < 1e-9);
        assert!((metres("rail_stop_start").expect("kept") - 0.1).abs() < 1e-9);
        assert_eq!(metres("rail_stop_end"), Some(0.0));
        assert!(metres("height").is_none(), "only what was set is kept");
    }

    #[test]
    fn a_railing_whose_height_changes_is_made_again_with_the_new_shape() {
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new(RAILING_TYPE).with_input(PATH, path(0.0)));
        let top = |made: &[Rebuilt]| {
            made.iter()
                .filter_map(|r| r.shapes.as_ref())
                .flatten()
                .filter_map(|shape| shape.bounds())
                .map(|(_, high)| high[2])
                .fold(f64::MIN, f64::max)
        };
        let before = crate::builder::rebuild(&doc, &[id]);
        doc.edit_opo(id, |object| {
            object.values.insert("height".to_owned(), json!(1.2));
        });
        let after = crate::builder::rebuild(&doc, &[id]);
        assert!(
            top(&after) > top(&before) + 0.1,
            "before {} after {}",
            top(&before),
            top(&after)
        );
    }
}

#[cfg(test)]
mod length_tests {
    use super::run_length_m;

    #[test]
    fn a_run_of_3000_mm_is_3_m_in_millimetres() {
        let path = [[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]];
        assert!((run_length_m(&path, 1.0) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_run_of_3_m_is_3_m_in_metres() {
        let path = [[0.0, 0.0, 0.0], [3.0, 0.0, 0.0]];
        assert!((run_length_m(&path, 1000.0) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_sloped_run_is_measured_along_the_slope() {
        // 3 m across and 4 m up: 5 m along the slope, not 3 m.
        let path = [[0.0, 0.0, 0.0], [3000.0, 0.0, 4000.0]];
        assert!((run_length_m(&path, 1.0) - 5.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod plan_tests {
    use super::*;

    fn length(a: [f64; 2], b: [f64; 2]) -> f64 {
        ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
    }

    #[test]
    fn a_straight_rail_in_millimetres_is_two_lines_25_mm_either_side() {
        // A 3000 mm run with a 50 mm rail: two lines 3000 mm long, 25 mm either side of the path.
        let lines = rail_lines(&[[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]], 25.0);
        assert_eq!(lines.len(), 2);
        for (a, b) in lines {
            assert!((length(a, b) - 3000.0).abs() < 1e-9);
            assert!((a[1].abs() - 25.0).abs() < 1e-9, "{a:?}");
        }
    }

    #[test]
    fn a_straight_rail_in_metres_is_two_lines_0_025_m_either_side() {
        // The same run in a metre model: 3 m long, the rail's 0.025 m either side.
        let lines = rail_lines(&[[0.0, 0.0, 0.0], [3.0, 0.0, 0.0]], 0.025);
        assert_eq!(lines.len(), 2);
        for (a, b) in lines {
            assert!((length(a, b) - 3.0).abs() < 1e-9);
            assert!((a[1].abs() - 0.025).abs() < 1e-9, "{a:?}");
        }
    }

    #[test]
    fn each_post_is_a_50_mm_square_centred_on_its_point() {
        // A 3000 mm run has a post at each end; each is 50 mm square, so its corners are 25 mm
        // either side of the point.
        let squares = post_squares(&[[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]], 50.0);
        assert_eq!(squares.len(), 2);
        let first = squares[0];
        let xs: Vec<f64> = first.iter().map(|p| p[0]).collect();
        assert!((xs.iter().cloned().fold(f64::MIN, f64::max) - 25.0).abs() < 1e-9);
        assert!((xs.iter().cloned().fold(f64::MAX, f64::min) + 25.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod gap_tests {
    use super::*;

    fn span(piece: &[Point]) -> f64 {
        let cum = cumulative(piece);
        *cum.last().unwrap_or(&0.0)
    }

    #[test]
    fn a_gap_in_a_3000_mm_run_leaves_two_pieces_ending_at_its_edges() {
        // A 3000 mm run with a gap from 1000 to 2000 mm: two pieces, 1000 mm each, with an end post
        // at each edge of the gap.
        let path = [[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]];
        let pieces = runs_without_gaps(&path, &[(1000.0, 2000.0)]);
        assert_eq!(pieces.len(), 2);
        assert!((span(&pieces[0]) - 1000.0).abs() < 1e-9);
        assert!((span(&pieces[1]) - 1000.0).abs() < 1e-9);
        assert!((pieces[0].last().unwrap()[0] - 1000.0).abs() < 1e-9);
        assert!((pieces[1][0][0] - 2000.0).abs() < 1e-9);
    }

    #[test]
    fn the_same_gap_in_a_3_m_run_is_1_m_pieces_in_metres() {
        let path = [[0.0, 0.0, 0.0], [3.0, 0.0, 0.0]];
        let pieces = runs_without_gaps(&path, &[(1.0, 2.0)]);
        assert_eq!(pieces.len(), 2);
        assert!((span(&pieces[0]) - 1.0).abs() < 1e-9);
        assert!((span(&pieces[1]) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_gap_keeps_its_distances_when_the_path_grows() {
        // The path grows from 3000 to 4000 mm: the gap stays from 1000 to 2000 mm, so the pieces
        // become 1000 and 2000 mm.
        let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let pieces = runs_without_gaps(&path, &[(1000.0, 2000.0)]);
        assert_eq!(pieces.len(), 2);
        assert!((span(&pieces[0]) - 1000.0).abs() < 1e-9);
        assert!((span(&pieces[1]) - 2000.0).abs() < 1e-9);
    }

    #[test]
    fn a_path_with_no_gap_is_one_piece() {
        let path = [[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]];
        assert_eq!(runs_without_gaps(&path, &[]).len(), 1);
    }
}

/// The far end of a gate's leaf in plan: from its hinge, `width` long, turned by `angle` radians to
/// `side` (+1 or -1) of the path, whose direction is `along` (unit length). Closed, it runs along the gap.
#[must_use]
pub fn gate_leaf_end(along: [f64; 2], hinge: [f64; 2], width: f64, angle: f64, side: f64) -> [f64; 2] {
    let across = [-along[1] * side, along[0] * side];
    let (c, s) = (angle.cos(), angle.sin());
    [
        hinge[0] + (along[0] * c + across[0] * s) * width,
        hinge[1] + (along[1] * c + across[1] * s) * width,
    ]
}

#[cfg(test)]
mod gate_tests {
    use super::*;

    fn gate_leaf(along: [f64; 2], hinge: [f64; 2], width: f64, angle: f64, side: f64) -> [f64; 2] {
        gate_leaf_end(along, hinge, width, angle, side)
    }

    #[test]
    fn a_closed_gate_leaf_runs_along_its_gap_in_millimetres() {
        let end = gate_leaf([1.0, 0.0], [1000.0, 0.0], 1000.0, 0.0, 1.0);
        assert!((end[0] - 2000.0).abs() < 1e-9 && end[1].abs() < 1e-9, "{end:?}");
    }

    #[test]
    fn a_gate_swung_a_quarter_turn_to_either_side_stands_across_the_path_in_millimetres() {
        let quarter = std::f64::consts::FRAC_PI_2;
        let left = gate_leaf([1.0, 0.0], [1000.0, 0.0], 1000.0, quarter, 1.0);
        assert!(left[0].abs() < 1e-9 && (left[1] - 1000.0).abs() < 1e-9, "{left:?}");
        let right = gate_leaf([1.0, 0.0], [1000.0, 0.0], 1000.0, quarter, -1.0);
        assert!(right[0].abs() < 1e-9 && (right[1] + 1000.0).abs() < 1e-9, "{right:?}");
    }

    #[test]
    fn the_same_gate_in_metres_is_a_1_m_leaf() {
        let quarter = std::f64::consts::FRAC_PI_2;
        let left = gate_leaf([1.0, 0.0], [1.0, 0.0], 1.0, quarter, 1.0);
        assert!(left[0].abs() < 1e-9 && (left[1] - 1.0).abs() < 1e-9, "{left:?}");
    }
}

#[cfg(test)]
mod gate_build_tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    fn straight(length: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]
    }

    fn gate(hinge: HingeEnd, swing: Swing) -> Gate {
        Gate { hinge, swing }
    }

    #[test]
    fn the_closed_leaf_stands_a_millimetre_clear_of_each_end_of_its_gap() {
        // A 3000 mm run, a gap from 1000 to 2000 mm: the leaf runs from 1001 to 1999 mm.
        let gap = Gap { from: 1000.0, to: 2000.0, gate: None };
        let leaf = gate_closed_leaf(&straight(3000.0), &gap, 1.0).expect("a leaf");
        assert!(near(leaf[0][0], 1001.0), "start {:?}", leaf[0]);
        assert!(near(leaf[leaf.len() - 1][0], 1999.0));
    }

    #[test]
    fn a_hinged_start_gate_opens_a_quarter_turn_to_the_left_in_millimetres() {
        // Hinge at 1001 mm, leaf 998 mm long, swinging left (+y for travel along +x): it ends at (1001, 998).
        let gap = Gap { from: 1000.0, to: 2000.0, gate: None };
        let (hinge, arc) = gate_open(&straight(3000.0), &gap, gate(HingeEnd::Start, Swing::Left), 1.0)
            .expect("an open leaf");
        assert!(near(hinge[0], 1001.0) && near(hinge[1], 0.0));
        let closed = arc[0];
        let open = arc[arc.len() - 1];
        assert!(near(closed[0], 1999.0) && near(closed[1], 0.0), "closed end {closed:?}");
        assert!(near(open[0], 1001.0) && near(open[1], 998.0), "open end {open:?}");
    }

    #[test]
    fn a_hinged_end_gate_swinging_right_opens_towards_minus_y_in_millimetres() {
        // Hinge at 1999 mm; travel is along +x, so right is -y: the open end is (1999, -998).
        let gap = Gap { from: 1000.0, to: 2000.0, gate: None };
        let (hinge, arc) = gate_open(&straight(3000.0), &gap, gate(HingeEnd::End, Swing::Right), 1.0)
            .expect("an open leaf");
        assert!(near(hinge[0], 1999.0));
        let open = arc[arc.len() - 1];
        assert!(near(open[0], 1999.0) && near(open[1], -998.0), "open end {open:?}");
    }

    #[test]
    fn the_same_gate_in_a_metre_model_has_its_leaf_one_millimetre_clear() {
        // A 3 m run in a metre model (1000 mm a unit): the gap from 1 to 2 m; the clearance is 0.001 units.
        let gap = Gap { from: 1.0, to: 2.0, gate: None };
        let leaf = gate_closed_leaf(&straight(3.0), &gap, 1000.0).expect("a leaf");
        assert!(near(leaf[0][0], 1.001), "start {:?}", leaf[0]);
        assert!(near(leaf[leaf.len() - 1][0], 1.999));
        let (_, arc) = gate_open(&straight(3.0), &gap, gate(HingeEnd::Start, Swing::Left), 1000.0)
            .expect("an open leaf");
        let open = arc[arc.len() - 1];
        assert!(near(open[0], 1.001) && near(open[1], 0.998), "open end {open:?}");
    }

    #[test]
    fn a_gap_too_short_for_a_leaf_gets_none() {
        // A 0.5 mm gap cannot hold a leaf 1 mm clear of each end.
        let gap = Gap { from: 500.0, to: 500.5, gate: None };
        assert!(gate_closed_leaf(&straight(3000.0), &gap, 1.0).is_none());
    }
}

#[cfg(test)]
mod post_fill_tests {
    use super::*;

    #[test]
    fn each_post_of_a_three_point_railing_is_a_filled_square_in_plan() {
        // Three path points: three posts, each one a closed loop of its own, filled solid.
        let path: Vec<Point> = vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 2000.0, 0.0]];
        let plan = plan_of(&path, &Map::new(), 1.0);
        assert_eq!(plan.hatches.len(), 3);
        for hatch in &plan.hatches {
            assert_eq!(hatch.loops.len(), 1);
            assert!(hatch.hatch.spec.is_some(), "the posts have a fill");
        }
    }
}
