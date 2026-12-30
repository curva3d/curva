//! Helpers commands in several tabs share.

use crate::Answer;
use crate::commands::arguments::*;
use crate::recipe::Context;
use crate::recipe::Derived;
use crate::recipe::Value;
use crate::{Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::Shape;
use curva_kernel::Body;
use curva_kernel::Curve;
use curva_kernel::KernelError;
use curva_kernel::Point;
use curva_kernel::Spline;
use curva_kernel::cross;
use curva_kernel::dot;
use curva_kernel::sub;
use curva_kernel::unit;

/// A circle perpendicular to `curve` at the point nearest `at`, as Rhino's AroundCurve draws it:
/// its centre on the curve, and the two directions across its plane, so that x × y runs along the
/// curve's tangent there. `None` if the curve has no direction at that point.
pub(crate) fn perpendicular_frame(curve: &Curve, at: Point) -> Option<(Point, [Point; 2])> {
    let spline = Spline::of(curve).ok()?;
    let closest = curve.closest_point(at).ok()?;
    let tangent = unit(spline.derivative(spline.closest(closest)))?;
    let reference = if tangent[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let x = unit(cross(tangent, reference))?;
    let y = cross(tangent, x);
    Some((closest, [x, y]))
}

pub(crate) fn unexpected() -> Step {
    Step::Failed(Message::new("error.unexpected"))
}

/// An answer a step did not ask for, for the framework in `recipe.rs`.
pub(crate) fn unexpected_step() -> Step {
    unexpected()
}

/// The axes of the plane through `a`, `b` and `c`, as Rhino's three-point forms draw in it whatever
/// the construction plane (#695): `plane` itself when the points lie in it or in a line, else X
/// along `a` to `b`, the normal turned to the construction plane's side.
pub(crate) fn plane_through(a: Point, b: Point, c: Point, plane: [Point; 2]) -> [Point; 2] {
    use curva_kernel::{cross, dot, sub, unit};
    let up = cross(plane[0], plane[1]);
    let Some(normal) = unit(cross(sub(b, a), sub(c, a))) else {
        return plane;
    };
    if dot(normal, up).abs() > 1.0 - 1e-9 {
        return plane;
    }
    let normal = if dot(normal, up) < 0.0 {
        normal.map(|v| -v)
    } else {
        normal
    };
    let Some(x) = unit(sub(b, a)) else {
        return plane;
    };
    [x, cross(normal, x)]
}

/// The centre and radius of the circle through three points, on the plane with axes `x` and `y`
/// through the first point. `None` when the points lie in a line.
pub(crate) fn circle_through(
    a: Point,
    b: Point,
    c: Point,
    [x, y]: [Point; 2],
) -> Option<(Point, f64)> {
    let along = |p: Point| {
        let d = curva_kernel::sub(p, a);
        [curva_kernel::dot(d, x), curva_kernel::dot(d, y)]
    };
    let ([bx, by], [cx, cy]) = (along(b), along(c));
    let d = 2.0 * (bx * cy - by * cx);
    if d.abs() < 1e-12 {
        return None;
    }
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    let (u, v) = ((cy * b2 - by * c2) / d, (bx * c2 - cx * b2) / d);
    let centre: Point = std::array::from_fn(|i| a[i] + u * x[i] + v * y[i]);
    Some((centre, u.hypot(v)))
}

/// The points as the plane with axes `[x, y]` sees them: 2D coordinates from `origin`.
fn plane_coords(points: &[Point], origin: Point, [x, y]: [Point; 2]) -> Vec<[f64; 2]> {
    points
        .iter()
        .map(|p| {
            let d = curva_kernel::sub(*p, origin);
            [curva_kernel::dot(d, x), curva_kernel::dot(d, y)]
        })
        .collect()
}

fn to_plane(origin: Point, [x, y]: [Point; 2], [u, v]: [f64; 2]) -> Point {
    std::array::from_fn(|i| origin[i] + u * x[i] + v * y[i])
}

/// The centre and radius of the least-squares circle through `points`, in the plane with axes
/// `[x, y]` (`FitPoints`). Not confirmed in Rhino: the plain meaning of a best fit is used.
/// `None` when the points lie in a line, or there are fewer than three.
pub(crate) fn fit_points(points: &[Point], plane: [Point; 2]) -> Option<(Point, f64)> {
    if points.len() < 3 {
        return None;
    }
    let origin = points[0];
    let pts = plane_coords(points, origin, plane);
    let n = pts.len() as f64;
    let mean = pts
        .iter()
        .fold([0.0, 0.0], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n]);
    let (mut suu, mut suv, mut svv, mut suuu, mut svvv, mut suvv, mut svuu) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for p in &pts {
        let (u, v) = (p[0] - mean[0], p[1] - mean[1]);
        suu += u * u;
        suv += u * v;
        svv += v * v;
        suuu += u * u * u;
        svvv += v * v * v;
        suvv += u * v * v;
        svuu += v * u * u;
    }
    // Kasa's algebraic fit: the centre solves a 2 by 2 system in the centred coordinates.
    let det = suu * svv - suv * suv;
    if det.abs() < 1e-12 * (1.0 + suu + svv) {
        return None;
    }
    let (rhs_u, rhs_v) = ((suuu + suvv) / 2.0, (svvv + svuu) / 2.0);
    let uc = (svv * rhs_u - suv * rhs_v) / det;
    let vc = (suu * rhs_v - suv * rhs_u) / det;
    let radius = (uc * uc + vc * vc + (suu + svv) / n).sqrt();
    let centre = to_plane(origin, plane, [mean[0] + uc, mean[1] + vc]);
    Some((centre, radius))
}

/// The centre and radius of the least-squares sphere through `points` (`FitPoints`). Each point
/// gives |p|² = 2p·c + d with d = r² − |c|², a linear system solved in the least-squares sense.
/// Not confirmed in Rhino: the plain meaning of a best fit is used. `None` with fewer than four
/// points, or when they lie on a circle or in a plane.
pub(crate) fn fit_sphere(points: &[Point]) -> Option<(Point, f64)> {
    if points.len() < 4 {
        return None;
    }
    let (mut m, mut v) = ([[0.0f64; 4]; 4], [0.0f64; 4]);
    for p in points {
        let row = [2.0 * p[0], 2.0 * p[1], 2.0 * p[2], 1.0];
        let rhs = dot(*p, *p);
        for i in 0..4 {
            for j in 0..4 {
                m[i][j] += row[i] * row[j];
            }
            v[i] += row[i] * rhs;
        }
    }
    let [cx, cy, cz, d] = solve4(m, v)?;
    let centre = [cx, cy, cz];
    let r2 = d + dot(centre, centre);
    (r2 > 0.0).then(|| (centre, r2.sqrt()))
}

/// Gaussian elimination with partial pivoting for a 4 by 4 system.
fn solve4(mut m: [[f64; 4]; 4], mut v: [f64; 4]) -> Option<[f64; 4]> {
    for col in 0..4 {
        let pivot = (col..4).max_by(|&a, &b| m[a][col].abs().total_cmp(&m[b][col].abs()))?;
        if m[pivot][col].abs() < 1e-12 {
            return None;
        }
        m.swap(col, pivot);
        v.swap(col, pivot);
        let prow = m[col];
        let vcol = v[col];
        for row in 0..4 {
            if row != col {
                let f = m[row][col] / prow[col];
                for k in col..4 {
                    m[row][k] -= f * prow[k];
                }
                v[row] -= f * vcol;
            }
        }
    }
    Some(std::array::from_fn(|i| v[i] / m[i][i]))
}

/// Whether the on/off option kept under `key` in the document is on. Commands keep their options
/// there, so they are remembered from one run to the next, as Rhino does.
pub(crate) fn option_on(doc: &curva_document::Document, key: &str) -> bool {
    doc.remembered(key).is_some_and(|on| on != 0.0)
}

/// Turns the on/off option kept under `key` in the document on or off.
pub(crate) fn flip_option(doc: &mut curva_document::Document, key: &str) {
    let on = option_on(doc, key);
    doc.remember(key, if on { 0.0 } else { 1.0 });
}

/// `Yes` or `No`, as the prompts show an option's state.
pub(crate) fn yes_no(on: bool) -> &'static str {
    if on { "Yes" } else { "No" }
}

pub(crate) fn geometry_failed(error: &KernelError) -> Step {
    Step::Failed(Message::with("error.geometry", vec![error.to_string()]))
}

pub(crate) fn ask_point(key: &'static str, preview: Vec<Point>) -> Step {
    Step::Ask(Request {
        preview,
        ..Request::new(key, Kind::Point)
    })
}

/// The direction straight out of the plane being drawn on.
pub(crate) fn plane_normal(doc: &curva_document::Document) -> Point {
    let [x, y] = doc.work_plane();
    curva_kernel::cross(x, y)
}

/// Most objects shown moving at once, so that a huge selection does not stall the window.
pub(crate) const MOST_PREVIEW_OBJECTS: usize = 2000;

/// A straight construction line for a preview, or nothing if its ends are in the same place.
pub(crate) fn guide(a: Point, b: Point) -> Vec<curva_kernel::Curve> {
    curva_kernel::Curve::line(a, b).into_iter().collect()
}

/// The shapes chosen objects draw, blocks opened into theirs, for a preview (#507).
fn chosen_shapes(doc: &curva_document::Document, ids: &[u64]) -> Vec<curva_document::Shape> {
    let chosen: std::collections::HashSet<u64> = ids.iter().copied().collect();
    let mut shapes = Vec::new();
    for object in doc
        .state()
        .objects
        .iter()
        .filter(|object| chosen.contains(&object.id))
        .take(MOST_PREVIEW_OBJECTS)
    {
        match object.shape.as_instance() {
            Some(instance) => shapes.extend(
                doc.instance_shapes(&instance)
                    .into_iter()
                    .map(|(shape, _)| shape),
            ),
            None => shapes.push(object.shape.clone()),
        }
    }
    shapes
}

/// How chosen objects would look after a change, for a preview: their lines, blocks included.
pub(crate) fn ghosts(
    doc: &curva_document::Document,
    ids: &[u64],
    change: impl Fn(&curva_kernel::Curve) -> curva_kernel::Curve,
) -> Vec<curva_kernel::Curve> {
    chosen_shapes(doc, ids)
        .iter()
        .flat_map(curva_document::Shape::outlines)
        .map(|curve| change(&curve))
        .collect()
}

/// The surfaces and solids of chosen objects after `change`, for the preview's faces (#507: a
/// solid being arrayed or turned showed only its edges).
pub(crate) fn ghost_bodies(
    doc: &curva_document::Document,
    ids: &[u64],
    change: impl Fn(&curva_kernel::Body) -> curva_kernel::Body,
) -> Vec<curva_kernel::Body> {
    chosen_shapes(doc, ids)
        .iter()
        .filter_map(curva_document::Shape::body)
        .map(change)
        .collect()
}

/// The outline of chosen objects while their base is asked for: moved so the middle of their extent
/// is at `at`, where the base will be picked.
pub(crate) fn base_outline(doc: &curva_document::Document, ids: &[u64], at: Point) -> Vec<Curve> {
    match extent_middle(doc, ids) {
        Some(centre) => {
            let by: Point = std::array::from_fn(|i| at[i] - centre[i]);
            ghosts(doc, ids, |curve| curve.translated(by))
        }
        None => Vec::new(),
    }
}

/// The outline of chosen objects while the turn is asked for: turned about `base` to the pointer
/// `at`, as `make` turns what it places, and the line from the base to the pointer, which is the
/// direction it faces.
pub(crate) fn turn_outline(
    doc: &curva_document::Document,
    ids: &[u64],
    base: Point,
    at: Point,
) -> Vec<Curve> {
    let angle = (at[1] - base[1]).atan2(at[0] - base[0]);
    let turned = curva_kernel::Similarity::rotation(base, [0.0, 0.0, 1.0], angle);
    let mut shown = ghosts(doc, ids, |curve| curve.mapped(&turned));
    shown.extend(Curve::line(base, at).ok());
    shown
}

/// The middle of the extent of chosen objects, or None when none has one.
fn extent_middle(doc: &curva_document::Document, ids: &[u64]) -> Option<Point> {
    let (low, high) = doc
        .state()
        .objects
        .iter()
        .filter(|object| ids.contains(&object.id))
        .filter_map(|object| crate::commands::edit::support::bounds_of(doc, object))
        .reduce(|(lo, hi), (a, b)| {
            (
                std::array::from_fn(|i| lo[i].min(a[i])),
                std::array::from_fn(|i| hi[i].max(b[i])),
            )
        })?;
    Some(crate::commands::edit::support::middle((low, high)))
}

/// Shapes for a preview with block instances opened into the shapes they draw (#507).
pub(crate) fn opened(
    doc: &curva_document::Document,
    shapes: &[curva_document::Shape],
) -> Vec<curva_document::Shape> {
    let mut out = Vec::new();
    for shape in shapes {
        match shape.as_instance() {
            Some(instance) => out.extend(
                doc.instance_shapes(&instance)
                    .into_iter()
                    .map(|(shape, _)| shape),
            ),
            None => out.push(shape.clone()),
        }
    }
    out
}

/// Block instances among chosen objects, with their ids.
pub(crate) fn instances_of(
    doc: &curva_document::Document,
    ids: &[u64],
) -> Vec<(u64, curva_document::blocks::Instance)> {
    doc.state()
        .objects
        .iter()
        .filter(|object| ids.contains(&object.id))
        .filter_map(|object| match &object.shape {
            curva_document::Shape::Instance(instance) => Some((object.id, *instance)),
            _ => None,
        })
        .collect()
}

/// The surfaces and solids among shapes a command would make, for the preview's faces.
pub(crate) fn result_bodies(made: &[curva_document::Shape]) -> Vec<curva_kernel::Body> {
    made.iter()
        .filter_map(curva_document::Shape::body)
        .cloned()
        .collect()
}

/// The bodies a measuring command measures for chosen objects, each with its object's id: a body's
/// own, and for a built architecture object (a wall, a door) or a block instance, the solids it
/// shows. [`bodies_of`] does not look inside an instance, so a built wall was measured as nothing.
pub(crate) fn measured_bodies(
    doc: &curva_document::Document,
    ids: &[u64],
) -> Vec<(u64, curva_kernel::Body)> {
    let mut bodies = Vec::new();
    for object in doc
        .state()
        .objects
        .iter()
        .filter(|object| ids.contains(&object.id))
    {
        if let Some(body) = object.shape.body() {
            bodies.push((object.id, body.clone()));
        } else if let Some(instance) = object.shape.as_instance() {
            for (shape, _) in doc.instance_shapes(&instance) {
                if let Some(body) = shape.body() {
                    bodies.push((object.id, body.clone()));
                }
            }
        }
    }
    bodies
}

/// `value` to six significant figures, without trailing zeros, as the measuring commands show it.
pub(crate) fn figures(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return format!("{value}");
    }
    let decimals = (5 - value.abs().log10().floor() as i32).max(0) as usize;
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// The surfaces and solids among chosen objects, with their ids.
pub(crate) fn bodies_of(
    doc: &curva_document::Document,
    ids: &[u64],
) -> Vec<(u64, curva_kernel::Body)> {
    doc.state()
        .objects
        .iter()
        .filter(|object| ids.contains(&object.id))
        .filter_map(|object| Some((object.id, object.shape.body()?.clone())))
        .collect()
}

/// The curves of chosen objects, with their ids; surfaces and solids are left out.
pub(crate) fn curves_of(
    doc: &curva_document::Document,
    ids: &[u64],
) -> Vec<(u64, curva_kernel::Curve)> {
    doc.state()
        .objects
        .iter()
        .filter(|object| ids.contains(&object.id))
        .filter_map(|object| Some((object.id, object.curve()?.clone())))
        .collect()
}

/// The curve passing within `reach` of `at`, if any, for commands that pick a curve.
pub(crate) fn curve_at(
    doc: &curva_document::Document,
    at: Point,
    reach: f64,
) -> Result<Option<(u64, curva_kernel::Curve)>, KernelError> {
    for object in &doc.state().objects {
        if let Some(curve) = object.curve()
            && curva_kernel::gap(curve.closest_point(at)?, at) <= reach
        {
            return Ok(Some((object.id, curve.clone())));
        }
    }
    Ok(None)
}

/// How far outside a wall's face a click still picks the wall, in millimetres.
pub(crate) const WALL_PICK_REACH: f64 = 50.0;

/// The point on a wall's path nearest to the wall under `at` in plan, when `at` is within the
/// wall's outline plus `reach`. The height of `at` does not matter: a wall is picked wherever it is
/// clicked on its body, and the point answered is the nearest one on its path.
pub(crate) fn wall_point_at(doc: &Document, at: Point, reach: f64) -> Option<Point> {
    doc.selectable().into_iter().find_map(|id| {
        let wall = doc
            .opo_object(id)
            .filter(|o| o.opo_type == curva_architecture::walls::WALL_TYPE)?;
        let path = wall.inputs.get(curva_document::opo::PATH)?;
        let half = wall_half_thickness(wall);
        path.windows(2).find_map(|pair| {
            let on = nearest_on_segment(at, pair[0], pair[1]);
            let plan = ((on[0] - at[0]).powi(2) + (on[1] - at[1]).powi(2)).sqrt();
            (plan <= half + reach).then_some(on)
        })
    })
}

/// Half the thickness of a wall, in millimetres: the sum of its layers, which a wall without layers
/// of its own takes as the library wall's 230 mm.
fn wall_half_thickness(wall: &curva_document::opo::OpoObject) -> f64 {
    const LIBRARY_WALL_THICKNESS: f64 = 230.0;
    let total = wall
        .values
        .get("layers")
        .and_then(|layers| layers.as_array())
        .map(|layers| {
            layers
                .iter()
                .filter_map(|layer| layer.get("thickness").and_then(|t| t.as_f64()))
                .sum::<f64>()
                * curva_architecture::convert::MM
        });
    total.unwrap_or(LIBRARY_WALL_THICKNESS) / 2.0
}

/// The point of the segment from `a` to `b` nearest to `at` in plan.
fn nearest_on_segment(at: Point, a: Point, b: Point) -> Point {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared <= f64::EPSILON {
        0.0
    } else {
        ((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / length_squared
    }
    .clamp(0.0, 1.0);
    [a[0] + t * dx, a[1] + t * dy, a[2] + t * (b[2] - a[2])]
}

/// A curve in pieces, cut wherever it crosses the cutters.
pub(crate) fn cut_by(
    curve: &curva_kernel::Curve,
    cutters: &[curva_kernel::Curve],
) -> Result<Vec<curva_kernel::Curve>, KernelError> {
    let mut points = Vec::new();
    for cutter in cutters {
        points.extend(curva_kernel::crossings(curve, cutter)?);
    }
    curve.cut_at(&points)
}

/// Curves worked out for a preview, without the ids they would replace.
pub(crate) fn ghost_results(made: Vec<(u64, curva_kernel::Curve)>) -> Vec<curva_kernel::Curve> {
    made.into_iter()
        .take(MOST_PREVIEW_OBJECTS)
        .map(|(_, curve)| curve)
        .collect()
}

pub(crate) fn ask_objects(key: &'static str) -> Step {
    Step::Ask(Request::new(key, Kind::Objects))
}

/// The objects a command works on: those given as the answer, or else the ones selected; `None`
/// when there are none, so the command can ask for them.
pub(crate) fn objects_or_selection(
    doc: &curva_document::Document,
    answer: Option<crate::Answer>,
) -> Option<Vec<u64>> {
    let chosen = chosen(doc, &answer);
    (!chosen.is_empty()).then_some(chosen)
}

/// Which curves a `Sel` command for one kind of curve picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CurveKind {
    Line,
    Polyline,
    Circle,
    Arc,
    Closed,
    Open,
}

impl CurveKind {
    pub(crate) fn takes(self, curve: &Curve) -> bool {
        let closed = curve.is_closed().unwrap_or(false);
        match self {
            Self::Line => matches!(curve, Curve::Line { .. }),
            Self::Polyline => matches!(curve, Curve::Polyline { .. }),
            Self::Circle => matches!(curve, Curve::Circle { .. }),
            Self::Arc => matches!(curve, Curve::Arc { .. }),
            Self::Closed => !matches!(curve, Curve::Point { .. }) && closed,
            Self::Open => !matches!(curve, Curve::Point { .. }) && !closed,
        }
    }
}

/// The points answered so far, up to an Enter.
pub(crate) fn picked(cx: &Context<'_>) -> Vec<Point> {
    cx.values.iter().filter_map(Value::point).collect()
}

/// The exact piece of the parabola with its vertex at `vertex`, opening along `axis` towards
/// its focus `focal` away, from `from` to `to` along `side`: a quadratic whose middle control
/// point is where the end tangents meet.
pub(crate) fn parabola_piece(
    vertex: Point,
    axis: Point,
    side: Point,
    focal: f64,
    from: f64,
    to: f64,
) -> Result<Curve, curva_kernel::KernelError> {
    let at = |s: f64, height: f64| plus(plus(vertex, side, s), axis, height);
    let points = vec![
        at(from, from * from / (4.0 * focal)),
        at((from + to) / 2.0, from * to / (4.0 * focal)),
        at(to, to * to / (4.0 * focal)),
    ];
    Curve::nurbs(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, Vec::new())
}

/// The centre of a solid's volume, from its mesh, by summing the tetrahedra its triangles make
/// with the origin.
pub(crate) fn volume_centroid(body: &Body) -> Option<Point> {
    let mesh = body.mesh().ok()?;
    let (mut volume, mut moment) = (0.0, [0.0; 3]);
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|i| mesh.positions[i as usize]);
        let v = dot(a, cross(b, c)) / 6.0;
        volume += v;
        for i in 0..3 {
            moment[i] += v * (a[i] + b[i] + c[i]) / 4.0;
        }
    }
    (volume.abs() > 1e-12).then(|| moment.map(|m| m / volume))
}

// CUSTOM KERNEL OPERATION: mesh-area-centroid
pub(crate) fn area_centroid(body: &Body) -> Option<Point> {
    let mesh = body.mesh().ok()?;
    let (mut area, mut moment) = (0.0, [0.0; 3]);
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|i| mesh.positions[i as usize]);
        let n = cross(sub(b, a), sub(c, a));
        let piece = dot(n, n).sqrt() / 2.0;
        area += piece;
        for i in 0..3 {
            moment[i] += piece * (a[i] + b[i] + c[i]) / 3.0;
        }
    }
    (area > 1e-12).then(|| moment.map(|m| m / area))
}

pub(crate) fn chosen(doc: &Document, answer: &Option<Answer>) -> Vec<u64> {
    match answer {
        Some(Answer::Objects(list)) => list.clone(),
        _ => doc.selection(),
    }
}

pub(crate) fn added_curves(curves: Vec<Curve>, from: u64) -> Vec<Derived> {
    curves
        .into_iter()
        .map(|curve| Derived {
            shape: Shape::Curve(curve),
            from,
            history: None,
        })
        .collect()
}

pub(crate) fn body_of(cx: &Context<'_>, id: u64) -> Option<Body> {
    bodies_of(cx.doc, &[id]).into_iter().next().map(|(_, b)| b)
}

pub(crate) fn first_curve(cx: &Context<'_>, index: usize) -> Option<(u64, Curve)> {
    curves_of(cx.doc, objects(cx, index)).into_iter().next()
}

/// Whether two bodies' bounding boxes overlap. Bodies whose boxes do not meet cannot cut
/// each other, so the expensive body test is skipped for them.
pub(crate) fn boxes_meet(a: (Point, Point), b: (Point, Point)) -> bool {
    (0..3).all(|k| a.0[k] <= b.1[k] && b.0[k] <= a.1[k])
}

/// The bounding box of each body, for the cheap test in [`boxes_meet`].
pub(crate) fn boxes_of(
    bodies: &[(u64, Body)],
) -> Result<Vec<(curva_kernel::Point, curva_kernel::Point)>, curva_kernel::KernelError> {
    bodies.iter().map(|(_, body)| body.bounds()).collect()
}
