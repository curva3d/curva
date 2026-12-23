//! Solid primitives, as in Rhino: `Sphere`, `Cylinder`, `Cone`, `TruncatedCone`, `Torus` and
//! `Tube`, each on the plane being drawn on, made by spinning or pulling a profile.
//! (`docs/commands/rhino-parity.md` lists the Rhino options still to come.)

use super::round_ways::{
    self, Base, FOUR_POINT, THREE_POINT, TWO_POINT, points_taken, sphere_through,
};
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value, point_run, run_points};
use curva_document::Shape;
use curva_kernel::{Body, Curve, KernelError, Point, Spline, cross, dot, gap, sub, unit};
use std::f64::consts::TAU;

const DIAMETER: &str = "Diameter";
const WALL_THICKNESS: &str = "WallThickness";
pub(super) const SOLID: &str = "Solid";
const BOTH_SIDES: &str = "BothSides";
pub(super) const DIRECTION_CONSTRAINT: &str = "DirectionConstraint";
/// The ways a cylinder's or cone's height direction is set, as Rhino 8 lists them.
pub(super) const DIRECTIONS: [&str; 3] = ["None", "Vertical", "AroundCurve"];
/// Torus's `AroundCurve`: the ring goes round a picked curve, as the smallest circle round it.
const AROUND_CURVE: &str = "AroundCurve";
const FIT_POINTS: &str = "FitPoints";

pub(super) fn point(cx: &Context<'_>, index: usize) -> Option<Point> {
    cx.values.get(index).and_then(Value::point)
}

pub(super) fn number(cx: &Context<'_>, index: usize) -> Option<f64> {
    cx.values.get(index).and_then(Value::number)
}

pub(super) fn plus(p: Point, d: Point, by: f64) -> Point {
    std::array::from_fn(|i| p[i] + d[i] * by)
}

/// The plane's X direction and its normal.
fn frame(cx: &Context<'_>) -> (Point, Point, Point) {
    let [x, y] = cx.plane();
    (x, y, cross(x, y))
}

fn failed(error: &KernelError) -> Message {
    Message::with("error.geometry", vec![error.to_string()])
}

/// A size given as a radius, or as a diameter with `Diameter` on.
fn radius(cx: &Context<'_>, size: f64) -> f64 {
    if cx.toggle(DIAMETER) {
        size / 2.0
    } else {
        size
    }
}

/// A solid of revolution about the line through `centre` along `up`, from a closed profile
/// drawn in the plane of `x` and `up` as (distance out, height) pairs.
pub(super) fn spun(
    centre: Point,
    x: Point,
    up: Point,
    profile: &[(f64, f64)],
) -> Result<Body, KernelError> {
    let points: Vec<Point> = profile
        .iter()
        .map(|(out, high)| plus(plus(centre, x, *out), up, *high))
        .collect();
    let outline = Curve::polyline(points, true)?;
    Body::revolved(&[outline], centre, up, TAU, true)
}

/// The sides alone of a cylinder-like solid: the straight `(out, high)` line spun about `up`,
/// as Rhino's `Solid=No`.
pub(super) fn side(
    centre: Point,
    x: Point,
    up: Point,
    line: &[(f64, f64)],
) -> Result<Body, KernelError> {
    let at = |(out, high): &(f64, f64)| plus(plus(centre, x, *out), up, *high);
    let line = Curve::polyline(line.iter().map(at).collect(), false)?;
    Body::revolved(&[line], centre, up, TAU, false)
}

pub(super) fn made(body: Result<Body, KernelError>, done: &'static str) -> Result<Made, Message> {
    let body = body.map_err(|e| failed(&e))?;
    Ok(Made {
        add: vec![Shape::Body(body)],
        message: Some(Message::new(done)),
        ..Made::default()
    })
}

/// A circle's guide while its centre and radius are being picked.
/// While the pointer gives a round solid's last size, it shows as curves round its sides rather
/// than being built at every move of the pointer, as Rhino previews it (#671: a cylinder took
/// 60 ms and a torus 320 ms a move). Each profile is `(out, high)` points spun about `up` through
/// `centre`: a circle at every point off the axis, and the profile at four quarters round.
pub(super) fn sketched(
    centre: Point,
    (x, y, up): (Point, Point, Point),
    profiles: &[&[(f64, f64)]],
) -> Made {
    let mut curves = Vec::new();
    for profile in profiles {
        for (out, high) in profile.iter().filter(|(out, _)| *out > 1e-12) {
            curves.extend(Curve::circle_on(plus(centre, up, *high), *out, x, y));
        }
        for quarter in 0..4 {
            let (s, c) = (f64::from(quarter) * TAU / 4.0).sin_cos();
            let side: Point = std::array::from_fn(|i| x[i] * c + y[i] * s);
            let points = profile
                .iter()
                .map(|(out, high)| plus(plus(centre, side, *out), up, *high))
                .collect();
            curves.extend(Curve::polyline(points, false));
        }
    }
    Made {
        add: curves.into_iter().map(Shape::Curve).collect(),
        ..Made::default()
    }
}

pub(super) fn circle_guide(centre: Point, r: f64, x: Point, y: Point) -> Made {
    Made {
        guides: Curve::circle_on(centre, r, x, y).ok().into_iter().collect(),
        ..Made::default()
    }
}

/// The base circle of a cylinder or cone, the way picked, and the index of the next answer.
pub(super) fn round_base(cx: &Context<'_>) -> Option<(Base, usize)> {
    if let Some(n) = points_taken(cx.mode) {
        return round_ways::base(cx, cx.mode?).map(|base| (base, n));
    }
    let [x, y] = cx.plane();
    let (centre, size) = (point(cx, 0)?, number(cx, 1)?);
    let r = radius(cx, size);
    Some((Base { centre, r, x, y }, 2))
}

/// The steps to a round base: its centre and radius, or its points the `2Point` or `3Point` way.
/// `first` lists the options the first step offers.
fn base_steps(
    cx: &Context<'_>,
    centre: &'static str,
    size: &'static str,
    first: &'static [&'static str],
) -> Vec<StepDef> {
    if let Some(mode) = cx.mode.filter(|_| points_taken(cx.mode).is_some()) {
        return round_ways::point_steps(cx, mode);
    }
    let mut steps = vec![StepDef::point(centre).offering(first)];
    steps.extend(point(cx, 0).map(|c| StepDef::number(size).from(c).offering(&[DIAMETER])));
    steps
}

/// The base once it is all in, and the index of the next answer.
fn whole_base(cx: &Context<'_>) -> Option<(Base, usize)> {
    round_base(cx).filter(|(_, next)| cx.values.len() >= *next)
}

/// The direction `at`'s nearest curve runs in there, or `None` when no curve passes within the
/// pick distance: the curve's own tangent, read from its spline at the closest parameter.
fn curve_tangent(doc: &curva_document::Document, at: Point) -> Option<Point> {
    let (_, curve) = crate::commands::curve_at(doc, at, crate::recipe::ON_CURVE).ok()??;
    let spline = Spline::of(&curve).ok()?;
    let closest = curve.closest_point(at).ok()?;
    unit(spline.derivative(spline.closest(closest)))
}

/// The base around a point on a curve with `DirectionConstraint=AroundCurve`: its circle lies
/// perpendicular to the curve there, its centre on the curve, and its axis runs along the curve.
pub(super) fn around_base(cx: &Context<'_>) -> Option<(Base, usize)> {
    let at = point(cx, 0)?;
    let tangent = curve_tangent(cx.doc, at)?;
    let (_, curve) = crate::commands::curve_at(cx.doc, at, crate::recipe::ON_CURVE).ok()??;
    let centre = curve.closest_point(at).ok()?;
    let reference = if tangent[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let x = unit(cross(tangent, reference))?;
    let y = cross(tangent, x);
    let r = radius(cx, number(cx, 1)?);
    Some((Base { centre, r, x, y }, 2))
}

/// The steps for `DirectionConstraint=AroundCurve`: a point on a curve, the radius there, then
/// the height along the curve's tangent (`ending` offered at it).
fn around_curve_steps(
    cx: &Context<'_>,
    [_, size, height]: [&'static str; 3],
    ending: &[&'static str],
) -> Vec<StepDef> {
    let mut steps = vec![StepDef::pick("prompt.round.curve").offering(&[DIRECTION_CONSTRAINT])];
    if let Some(at) = point(cx, 0) {
        steps.push(StepDef::number(size).from(at).offering(&[DIAMETER]));
        if cx.values.len() >= 2
            && let Some(tangent) = curve_tangent(cx.doc, at)
        {
            steps.push(StepDef::along(height, at, tangent).offering(ending));
        }
    }
    steps
}

/// The steps to a cylinder's or cone's base, then its height (offering `ending`), in the
/// direction `DirectionConstraint` sets: `Vertical` along the construction plane's +Z following
/// the mouse, `AroundCurve` along the tangent at a picked curve point, and otherwise `None`,
/// which takes a height point in space or a typed number in the pointer's direction.
pub(super) fn round_steps(
    cx: &Context<'_>,
    prompts @ [centre, size, height]: [&'static str; 3],
    ending: &[&'static str],
) -> Vec<StepDef> {
    if cx.name(DIRECTION_CONSTRAINT) == "AroundCurve" {
        return around_curve_steps(cx, prompts, ending);
    }
    let mut steps = base_steps(
        cx,
        centre,
        size,
        &[TWO_POINT, THREE_POINT, DIRECTION_CONSTRAINT, SOLID],
    );
    if let Some((base, _)) = whole_base(cx) {
        let step = if cx.name(DIRECTION_CONSTRAINT) == "Vertical" {
            let [x, y] = cx.plane();
            StepDef::along(height, base.centre, cross(x, y))
        } else {
            StepDef::point_or_number(height).from(base.centre)
        };
        steps.push(step.offering(ending));
    }
    steps
}

/// How a cylinder or cone grows from its base: the direction (of length 1) and the height along
/// it. `None` when the height is not known yet.
pub(super) fn growth(cx: &Context<'_>, base: &Base, next: usize) -> Option<(Point, f64)> {
    match cx.name(DIRECTION_CONSTRAINT).as_str() {
        "Vertical" => {
            let [x, y] = cx.plane();
            let high = number(cx, next).filter(|h| h.abs() > 1e-9)?;
            Some((cross(x, y), high))
        }
        "AroundCurve" => {
            let high = number(cx, next).filter(|h| h.abs() > 1e-9)?;
            Some((base.up(), high))
        }
        _ => match cx.values.get(next) {
            Some(Value::Point(p)) => {
                let length = gap(*p, base.centre);
                if length <= 1e-9 {
                    return None;
                }
                Some((unit(sub(*p, base.centre))?, length))
            }
            Some(Value::Number(high)) if high.abs() > 1e-9 => {
                let dir = cx
                    .cursor()
                    .and_then(|c| unit(sub(c, base.centre)))
                    .unwrap_or_else(|| base.up());
                Some((dir, *high))
            }
            _ => None,
        },
    }
}

/// `Sphere`: its centre, then its radius; or the ends of a diameter with `2Point`, three
/// points on a great circle with `3Point`, or four points on it with `4Point`.
#[derive(Default)]
pub struct Sphere;

/// The curve picked as the first answer, if it is one.
fn picked_curve(cx: &Context<'_>) -> Option<Curve> {
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return None;
    };
    crate::commands::support::curves_of(cx.doc, ids)
        .into_iter()
        .next()
        .map(|(_, curve)| curve)
}

/// `Sphere` AroundCurve (help: "Creates a sphere from its center point on a curve, and a point on
/// the base circle perpendicular to the curve"): the curve, the centre on it, then a point on the
/// base circle, whose distance from the centre is the radius (not confirmed in Rhino).
fn around_steps(cx: &Context<'_>) -> Vec<StepDef> {
    let mut steps = vec![StepDef::objects("prompt.sphere.around").curves().one()];
    if picked_curve(cx).is_none() {
        return steps;
    }
    steps.push(StepDef::point("prompt.sphere.around_point"));
    if let (Some(curve), Some(at)) = (picked_curve(cx), point(cx, 1)) {
        let centre = crate::commands::support::perpendicular_frame(&curve, at)
            .map_or(at, |(centre, _)| centre);
        steps.push(StepDef::point("prompt.sphere.around_base").from(centre));
    }
    steps
}

/// The sphere from `Sphere` AroundCurve's answers, or `None` until they are all given.
fn around_sphere(cx: &Context<'_>) -> Result<Option<(Point, f64)>, Message> {
    let (Some(curve), Some(at), Some(base)) = (picked_curve(cx), point(cx, 1), point(cx, 2)) else {
        return Ok(None);
    };
    let Some((centre, _)) = crate::commands::support::perpendicular_frame(&curve, at) else {
        return Err(Message::new("error.bad_radius"));
    };
    Ok(Some((centre, gap(centre, base))))
}

impl Recipe for Sphere {
    const NAME: &'static str = "sphere";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::mode(TWO_POINT),
        OptionDef::mode(THREE_POINT),
        OptionDef::mode(FOUR_POINT),
        OptionDef::mode(AROUND_CURVE),
        OptionDef::mode(FIT_POINTS),
        OptionDef::toggle(DIAMETER, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(AROUND_CURVE) {
            return around_steps(cx);
        }
        if cx.mode == Some(FIT_POINTS) {
            return point_run(cx, "prompt.sphere.fit_first", "prompt.sphere.fit_next", 4);
        }
        if let Some(mode) = cx.mode.filter(|_| points_taken(cx.mode).is_some()) {
            return round_ways::point_steps(cx, mode);
        }
        let first = StepDef::point("prompt.sphere.centre").offering(&[
            TWO_POINT,
            THREE_POINT,
            FOUR_POINT,
            AROUND_CURVE,
            FIT_POINTS,
            DIAMETER,
        ]);
        let mut steps = vec![first];
        steps.extend(point(cx, 0).map(|c| {
            StepDef::number("prompt.sphere.radius")
                .from(c)
                .offering(&[DIAMETER])
        }));
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = match cx.mode {
            Some(AROUND_CURVE) => around_sphere(cx)?,
            Some(FIT_POINTS) => {
                let points = run_points(cx);
                if points.len() < 4 {
                    None
                } else {
                    Some(
                        crate::commands::support::fit_sphere(&points)
                            .ok_or_else(|| Message::new("error.fit_points"))?,
                    )
                }
            }
            Some(FOUR_POINT) => {
                let picked = [0, 1, 2, 3].map(|k| point(cx, k));
                match picked {
                    [Some(a), Some(b), Some(c), Some(d)] => Some(
                        sphere_through(a, b, c, d)
                            .ok_or_else(|| Message::new("error.bad_radius"))?,
                    ),
                    _ => None,
                }
            }
            Some(mode @ (TWO_POINT | THREE_POINT)) => {
                round_ways::base(cx, mode).map(|base| (base.centre, base.r))
            }
            _ => point(cx, 0)
                .zip(number(cx, 1))
                .map(|(c, size)| (c, radius(cx, size))),
        };
        let Some((centre, r)) = found else {
            return Ok(Made::default());
        };
        if r <= 1e-9 {
            return Err(Message::new("error.bad_radius"));
        }
        // The engine's own sphere: one exact spherical face, as drawings need it (a half circle
        // spun round made a general spline face).
        let mut result = made(Body::sphere(centre, r), "done.sphere")?;
        let frame = curva_document::SphereFrame { centre, radius: r };
        result.add_history = Some(curva_document::Recipe::primitive_sphere(&frame));
        Ok(result)
    }
}

/// `Cylinder`: its base circle (centre and radius, `2Point` or `3Point`), then its height.
/// `DirectionConstraint` sets which way the height goes: `None` (the first) to a picked point or
/// along the pointer's side, `Vertical` straight up from the construction plane following the
/// mouse, or `AroundCurve` along the tangent at a picked point on a curve, as Rhino 8's help
/// describes. `Solid` off leaves the ends open; `BothSides` goes as far each way.
#[derive(Default)]
pub struct Cylinder;

impl Recipe for Cylinder {
    const NAME: &'static str = "cylinder";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(DIRECTION_CONSTRAINT, "None"),
        OptionDef::mode(TWO_POINT),
        OptionDef::mode(THREE_POINT),
        OptionDef::toggle(DIAMETER, false),
        OptionDef::toggle(SOLID, true),
        OptionDef::toggle(BOTH_SIDES, false),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == DIRECTION_CONSTRAINT).then(|| DIRECTIONS.iter().map(|&c| c.to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let prompts = [
            "prompt.cylinder.centre",
            "prompt.cylinder.radius",
            "prompt.cylinder.height",
        ];
        round_steps(cx, prompts, &[SOLID, BOTH_SIDES])
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let around = cx.name(DIRECTION_CONSTRAINT) == "AroundCurve";
        let found = if around {
            around_base(cx)
        } else {
            round_base(cx)
        };
        let Some((base, next)) = found else {
            return Ok(Made::default());
        };
        let Some((axis, high)) = growth(cx, &base, next) else {
            return Ok(circle_guide(base.centre, base.r, base.x, base.y));
        };
        let (start, length) = if cx.toggle(BOTH_SIDES) {
            (plus(base.centre, axis, -high), 2.0 * high)
        } else {
            (base.centre, high)
        };
        if cx.previewing {
            let frame = (base.x, base.y, axis);
            return Ok(sketched(
                start,
                frame,
                &[&[(base.r, 0.0), (base.r, length)]],
            ));
        }
        let circle = Curve::circle_on(start, base.r, base.x, base.y).map_err(|e| failed(&e))?;
        let solid = cx.toggle(SOLID);
        let mut result = made(
            Body::extruded(&[circle], axis, length, solid),
            "done.cylinder",
        )?;
        let frame =
            curva_document::CylinderFrame::new(start, base.x, base.y, axis, base.r, length, solid);
        result.add_history = Some(curva_document::Recipe::primitive_cylinder(&frame));
        Ok(result)
    }
}

/// `Cone`: its base circle (centre and radius, `2Point` or `3Point`), then the height of its
/// apex. `DirectionConstraint` sets the way to the apex as for `Cylinder`.
#[derive(Default)]
pub struct Cone;

impl Recipe for Cone {
    const NAME: &'static str = "cone";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(DIRECTION_CONSTRAINT, "None"),
        OptionDef::mode(TWO_POINT),
        OptionDef::mode(THREE_POINT),
        OptionDef::toggle(DIAMETER, false),
        OptionDef::toggle(SOLID, true),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == DIRECTION_CONSTRAINT).then(|| DIRECTIONS.iter().map(|&c| c.to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let prompts = [
            "prompt.cone.centre",
            "prompt.cone.radius",
            "prompt.cone.apex",
        ];
        round_steps(cx, prompts, &[SOLID])
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let around = cx.name(DIRECTION_CONSTRAINT) == "AroundCurve";
        let found = if around {
            around_base(cx)
        } else {
            round_base(cx)
        };
        let Some((base, next)) = found else {
            return Ok(Made::default());
        };
        let Some((axis, high)) = growth(cx, &base, next) else {
            return Ok(circle_guide(base.centre, base.r, base.x, base.y));
        };
        let profile = [(0.0, 0.0), (base.r, 0.0), (0.0, high)];
        if cx.previewing {
            let frame = (base.x, base.y, axis);
            return Ok(sketched(base.centre, frame, &[&profile[1..]]));
        }
        let solid = cx.toggle(SOLID);
        let apex = plus(base.centre, axis, high);
        let frame =
            curva_document::ConeFrame::new(base.centre, base.x, base.y, base.r, apex, solid);
        let history = curva_document::Recipe::primitive_cone(&frame);
        // Straight up from the base circle, the cone turns about its own axis and is exact;
        // an oblique one goes from the base circle to the apex picked in space.
        if dot(axis, base.up()) > 1.0 - 1e-9 {
            let body = if solid {
                spun(base.centre, base.x, axis, &profile)
            } else {
                side(base.centre, base.x, axis, &profile[1..])
            };
            let mut result = made(body, "done.cone")?;
            result.add_history = Some(history);
            return Ok(result);
        }
        let circle =
            Curve::circle_on(base.centre, base.r, base.x, base.y).map_err(|e| failed(&e))?;
        let mut result = made(Body::extruded_to_point(&circle, apex, solid), "done.cone")?;
        result.add_history = Some(history);
        Ok(result)
    }
}

/// `Torus`: the circle through the middle of its tube (centre and radius, `2Point` or
/// `3Point`), then the tube's radius.
#[derive(Default)]
pub struct Torus;

impl Recipe for Torus {
    const NAME: &'static str = "torus";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::mode(TWO_POINT),
        OptionDef::mode(THREE_POINT),
        OptionDef::mode(AROUND_CURVE),
        OptionDef::toggle(DIAMETER, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(AROUND_CURVE) {
            // The curve, a point on it, the ring's radius, then the tube's.
            let mut steps = vec![StepDef::objects("prompt.torus.around").curves().one()];
            if !matches!(cx.values.first(), Some(Value::Objects(_))) {
                return steps;
            }
            steps.push(StepDef::point("prompt.torus.around_point"));
            if let Some(at) = point(cx, 1) {
                steps.push(StepDef::number("prompt.torus.radius").from(at));
            }
            if around_frame(cx).is_some() {
                steps.push(StepDef::number("prompt.torus.second").offering(&[]));
            }
            return steps;
        }
        let mut steps = base_steps(
            cx,
            "prompt.torus.centre",
            "prompt.torus.radius",
            &[TWO_POINT, THREE_POINT, AROUND_CURVE],
        );
        if let Some((base, _)) = whole_base(cx) {
            let on_ring = plus(base.centre, base.x, base.r);
            steps.push(
                StepDef::number("prompt.torus.second")
                    .from(on_ring)
                    .offering(&[]),
            );
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = if cx.mode == Some(AROUND_CURVE) {
            around_frame(cx)
        } else {
            round_base(cx)
        };
        let Some((base, next)) = found else {
            return Ok(Made::default());
        };
        let Some(tube) = number(cx, next) else {
            return Ok(circle_guide(base.centre, base.r, base.x, base.y));
        };
        if tube <= 1e-9 || tube >= base.r {
            return Err(Message::new("error.torus"));
        }
        let (up, ring_at) = (base.up(), plus(base.centre, base.x, base.r));
        if cx.previewing {
            // The tube's inside and outside, its top and bottom, and its section at four quarters.
            let (r, t) = (base.r, tube);
            let rings: [&[(f64, f64)]; 4] =
                [&[(r - t, 0.0)], &[(r + t, 0.0)], &[(r, t)], &[(r, -t)]];
            let mut shown = sketched(base.centre, (base.x, base.y, up), &rings);
            shown
                .add
                .retain(|shape| matches!(shape, Shape::Curve(Curve::Circle { .. })));
            for quarter in 0..4 {
                let (s, c) = (f64::from(quarter) * TAU / 4.0).sin_cos();
                let side: Point = std::array::from_fn(|i| base.x[i] * c + base.y[i] * s);
                let at = plus(base.centre, side, r);
                shown
                    .add
                    .extend(Curve::circle_on(at, t, side, up).ok().map(Shape::Curve));
            }
            return Ok(shown);
        }
        let ring = Curve::circle_on(ring_at, tube, base.x, up).map_err(|e| failed(&e))?;
        let mut result = made(
            Body::revolved(&[ring], base.centre, up, TAU, true),
            "done.torus",
        )?;
        let frame = curva_document::TorusFrame::new(base.centre, base.x, up, base.r, tube);
        result.add_history = Some(curva_document::Recipe::primitive_torus(&frame));
        Ok(result)
    }
}

/// The base for `AroundCurve`, as Rhino draws it: the picked curve, a point on it (the base's
/// centre), then the ring's radius. The base stands perpendicular to the curve there, and the
/// torus's centre line runs along the curve. Returns the base and the index of the tube's radius.
fn around_frame(cx: &Context<'_>) -> Option<(Base, usize)> {
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return None;
    };
    let (_, curve) = crate::commands::support::curves_of(cx.doc, ids)
        .into_iter()
        .next()?;
    let at = point(cx, 1)?;
    let (centre, [x, y]) = crate::commands::support::perpendicular_frame(&curve, at)?;
    let r = radius(cx, number(cx, 2)?);
    Some((Base { centre, r, x, y }, 3))
}

/// `Tube`: the base's centre, two radii and the height. `Diameter` takes the sizes as diameters.
/// At the second radius, `WallThickness` takes the wall's thickness instead, as in Rhino 8
/// (measured): more than zero goes outwards from the first radius, less than zero inwards.
#[derive(Default)]
pub struct Tube;

/// Tube's steps for `DirectionConstraint=AroundCurve`: a point on a curve, the outer radius there,
/// the inner radius or the wall thickness, then the height along the curve's tangent.
fn around_tube_steps(cx: &Context<'_>) -> Vec<StepDef> {
    let mut steps = vec![StepDef::pick("prompt.round.curve").offering(&[DIRECTION_CONSTRAINT])];
    let Some(at) = point(cx, 0) else {
        return steps;
    };
    steps.push(
        StepDef::number("prompt.tube.outer")
            .from(at)
            .offering(&[DIAMETER]),
    );
    if cx.values.len() < 2 {
        return steps;
    }
    steps.push(if cx.mode == Some(WALL_THICKNESS) {
        StepDef::number("prompt.tube.wall")
            .remembered(WALL_THICKNESS, 1.0)
            .offering(&[])
    } else {
        StepDef::number("prompt.tube.inner")
            .from(at)
            .offering(&[WALL_THICKNESS])
    });
    if cx.values.len() >= 3
        && let Some(tangent) = curve_tangent(cx.doc, at)
    {
        steps.push(StepDef::along("prompt.tube.height", at, tangent).offering(&[BOTH_SIDES]));
    }
    steps
}

impl Recipe for Tube {
    const NAME: &'static str = "tube";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(DIRECTION_CONSTRAINT, "None"),
        OptionDef::toggle(DIAMETER, false),
        OptionDef::mode(WALL_THICKNESS),
        OptionDef::toggle(BOTH_SIDES, false),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == DIRECTION_CONSTRAINT).then(|| DIRECTIONS.iter().map(|&c| c.to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.name(DIRECTION_CONSTRAINT) == "AroundCurve" {
            return around_tube_steps(cx);
        }
        let mut steps =
            vec![StepDef::point("prompt.tube.centre").offering(&[DIRECTION_CONSTRAINT])];
        if let Some(c) = point(cx, 0) {
            steps.push(
                StepDef::number("prompt.tube.outer")
                    .from(c)
                    .offering(&[DIAMETER]),
            );
            if cx.values.len() >= 2 {
                steps.push(if cx.mode == Some(WALL_THICKNESS) {
                    StepDef::number("prompt.tube.wall")
                        .remembered(WALL_THICKNESS, 1.0)
                        .offering(&[])
                } else {
                    StepDef::number("prompt.tube.inner")
                        .from(c)
                        .offering(&[WALL_THICKNESS])
                });
            }
            if cx.values.len() >= 3 {
                let (_, _, up) = frame(cx);
                steps.push(StepDef::along("prompt.tube.height", c, up).offering(&[BOTH_SIDES]));
            }
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        // Round about a picked curve, the base is the one `AroundCurve` makes; otherwise it is the
        // centre picked, with the outer radius after it.
        let ((c, x, y, up), first, next) = if cx.name(DIRECTION_CONSTRAINT) == "AroundCurve" {
            let Some((base, next)) = around_base(cx) else {
                return Ok(Made::default());
            };
            ((base.centre, base.x, base.y, base.up()), base.r, next)
        } else {
            let (x, y, up) = frame(cx);
            let (Some(c), Some(first)) = (point(cx, 0), number(cx, 1)) else {
                return Ok(Made::default());
            };
            ((c, x, y, up), radius(cx, first), 2)
        };
        // The wall's thickness is measured along the radius, diameters or not.
        let second = number(cx, next).map(|typed| {
            if cx.mode == Some(WALL_THICKNESS) {
                first + typed
            } else {
                radius(cx, typed)
            }
        });
        let (Some(second), Some(high)) = (second, number(cx, next + 1)) else {
            return Ok(circle_guide(c, first, x, y));
        };
        let (outer, inner) = (first.max(second), first.min(second));
        if inner <= 1e-9 || outer - inner <= 1e-9 || high.abs() <= 1e-9 {
            return Err(Message::new("error.tube"));
        }
        let (start, length) = if cx.toggle(BOTH_SIDES) {
            (plus(c, up, -high), 2.0 * high)
        } else {
            (c, high)
        };
        if cx.previewing {
            let walls: [&[(f64, f64)]; 2] = [
                &[(outer, 0.0), (outer, length)],
                &[(inner, 0.0), (inner, length)],
            ];
            return Ok(sketched(start, (x, y, up), &walls));
        }
        let rings = [
            Curve::circle_on(start, outer, x, y).map_err(|e| failed(&e))?,
            Curve::circle_on(start, inner, x, y).map_err(|e| failed(&e))?,
        ];
        let mut result = made(Body::extruded(&rings, up, length, true), "done.tube")?;
        let frame = curva_document::TubeFrame::new(start, x, y, up, outer, inner, length);
        result.add_history = Some(curva_document::Recipe::primitive_tube(&frame));
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;
    use std::f64::consts::PI;

    #[test]
    fn a_truncated_cone_on_two_points_tapers_to_its_top_radius() {
        // Base radius 3 from two points, height 5, top radius 2: volume pi h (RÂ² + Rr + rÂ²) / 3.
        let mut doc = Document::default();
        run(
            &mut doc,
            &["truncatedcone", "2point", "-3,0,0", "3,0,0", "5", "2"],
        );
        let volume = doc.state().objects[0]
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((volume - PI * 95.0 / 3.0).abs() < 1e-3, "{volume}");
    }

    #[test]
    fn a_tube_around_a_curve_stands_perpendicular_to_it() {
        // A line along x: the rings are perpendicular to it, centred on it at (5,0,0), outer
        // radius 2, inner 1, length 3: volume pi (4 - 1) 3.
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        run(
            &mut doc,
            &["tube", "AroundCurve", "", "5,0,0", "2", "1", "3"],
        );
        let volume = doc
            .state()
            .objects
            .last()
            .unwrap()
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((volume - 9.0 * PI).abs() < 1e-3, "{volume}");
    }

    #[test]
    fn round_solids_preview_as_curves_and_are_built_when_the_size_is_given() {
        for (command, answers) in [
            ("cylinder", vec!["0,0,0", "3"]),
            ("cone", vec!["0,0,0", "3"]),
            ("tube", vec!["0,0,0", "3", "2"]),
            ("torus", vec!["0,0,0", "5"]),
        ] {
            let mut doc = Document::default();
            let mut steps = vec![command];
            steps.extend(answers);
            let mut processor = run(&mut doc, &steps);
            assert!(
                processor.preview_bodies(&doc, None, "2").is_empty(),
                "{command}"
            );
            assert!(!processor.preview(&doc, None, "2").is_empty(), "{command}");
            processor.submit(&mut doc, "2");
            let body = doc.state().objects[0].shape.body().unwrap();
            assert!(body.is_solid(), "{command}");
        }
    }

    fn volume(doc: &Document) -> f64 {
        doc.state().objects[0]
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap()
    }

    /// The figures Rhino 8 gave: the wall grows outwards from the first radius, or inwards when
    /// the thickness is below zero, and it is along the radius with `Diameter` on too.
    #[test]
    fn a_tube_takes_a_wall_thickness_or_diameters() {
        for (answers, expected) in [
            (
                vec!["0,0,0", "10", "wallthickness", "2", "6"],
                PI * 44.0 * 6.0,
            ),
            (
                vec!["0,0,0", "10", "wallthickness", "-2", "4"],
                PI * 36.0 * 4.0,
            ),
            (
                vec!["0,0,0", "diameter", "20", "wallthickness", "2", "4"],
                PI * 44.0 * 4.0,
            ),
            (vec!["0,0,0", "diameter", "20", "12", "4"], PI * 64.0 * 4.0),
            (vec!["0,0,0", "6", "10", "4"], PI * 64.0 * 4.0),
        ] {
            let mut doc = Document::default();
            let mut lines = vec!["tube"];
            lines.extend(answers);
            run(&mut doc, &lines);
            let made = volume(&doc);
            assert!(
                (made - expected).abs() < 1e-3 * expected,
                "{lines:?}: {made}"
            );
        }
    }

    /// Rhino 8's areas for a radius of 2, a height of 4 and a top radius of 1: the sides alone.
    #[test]
    fn a_cone_without_solid_is_its_side_alone() {
        for (lines, expected) in [
            (vec!["cone", "0,0,0", "2", "solid", "4"], 28.0993),
            (
                vec!["truncatedcone", "solid", "0,0,0", "2", "4", "1"],
                38.8594,
            ),
        ] {
            let mut doc = Document::default();
            run(&mut doc, &lines);
            let body = doc.state().objects[0].shape.body().unwrap();
            assert!(!body.is_solid(), "{lines:?}");
            let area = body.area().unwrap();
            assert!((area - expected).abs() < 1e-3, "{lines:?}: {area}");
        }
    }

    #[test]
    fn the_primitives_have_their_volumes() {
        for (lines, expected) in [
            (vec!["sphere", "0,0,0", "5"], 4.0 / 3.0 * PI * 125.0),
            (
                vec!["sphere", "2point", "-5,0,0", "5,0,0"],
                4.0 / 3.0 * PI * 125.0,
            ),
            (vec!["cylinder", "0,0,0", "3", "10"], PI * 9.0 * 10.0),
            (vec!["cone", "0,0,0", "4", "6"], PI * 16.0 * 6.0 / 3.0),
            (
                vec!["truncatedcone", "0,0,0", "4", "6", "2"],
                PI * 6.0 / 3.0 * (16.0 + 8.0 + 4.0),
            ),
            (vec!["torus", "0,0,0", "8", "2"], 2.0 * PI * PI * 8.0 * 4.0),
            (vec!["tube", "0,0,0", "3", "1", "10"], PI * 8.0 * 10.0),
        ] {
            let mut doc = Document::default();
            run(&mut doc, &lines);
            let made = volume(&doc);
            assert!(
                (made - expected).abs() < 1e-3 * expected,
                "{lines:?}: {made} against {expected}"
            );
        }
    }

    #[test]
    fn options_change_them() {
        let mut doc = Document::default();
        run(&mut doc, &["sphere", "0,0,0", "diameter", "10"]);
        assert!((volume(&doc) - 4.0 / 3.0 * PI * 125.0).abs() < 1e-3);
        let mut doc = Document::default();
        run(&mut doc, &["cylinder", "0,0,0", "3", "bothsides", "5"]);
        assert!((volume(&doc) - PI * 9.0 * 10.0).abs() < 1e-3);
    }

    /// `DirectionConstraint=None` (the first): the height point sets the way and the length,
    /// making an oblique cylinder or cone; a typed number goes the pointer's way from the base's
    /// centre. Rhino 8's help describes the three ways (#514).
    #[test]
    fn direction_constraint_none_takes_the_height_point_or_the_pointers_way() {
        // An oblique cylinder: base radius 2 at the origin, top centre at (4, 0, 3).
        // Its volume is the base area times the height square to the base, 3.
        let mut doc = Document::default();
        run(&mut doc, &["cylinder", "0,0,0", "2", "4,0,3"]);
        let body = doc.state().objects[0].shape.body().unwrap();
        let made = body.volume().unwrap();
        assert!((made - PI * 4.0 * 3.0).abs() < 1e-2, "{made}");
        let (low, high) = body.bounds().unwrap();
        assert!(
            low[2].abs() < 1e-6 && (high[2] - 3.0).abs() < 1e-6,
            "{low:?} {high:?}"
        );

        // An oblique cone with its apex at (4, 0, 6), a perpendicular height of 6.
        let mut doc = Document::default();
        run(&mut doc, &["cone", "0,0,0", "2", "4,0,6"]);
        let made = volume(&doc);
        assert!((made - PI * 4.0 * 6.0 / 3.0).abs() < 1e-2, "{made}");

        // A typed number takes the pointer's direction from the base's centre: the pointer
        // lies along (1, 0, 1), so a height of 3 grows 3/root 2 along +X and +Z.
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "cylinder");
        processor.submit(&mut doc, "0,0,0");
        processor.submit(&mut doc, "2");
        // While the number is typed, the preview shows the cylinder out along the pointer.
        assert!(
            !processor
                .preview(&doc, Some([10.0, 0.0, 10.0]), "3")
                .is_empty()
        );
        processor.submit_at(&mut doc, "3", Some([10.0, 0.0, 10.0]));
        let body = doc.state().objects[0].shape.body().unwrap();
        let reach = 3.0 / 2.0_f64.sqrt();
        let made = body.volume().unwrap();
        assert!((made - PI * 4.0 * reach).abs() < 1e-2, "{made}");
        let (low, high) = body.bounds().unwrap();
        assert!(
            low[2].abs() < 1e-6 && (high[2] - reach).abs() < 1e-6,
            "{low:?} {high:?}"
        );
    }

    /// `DirectionConstraint=Vertical` grows along the construction plane's +Z: a typed height
    /// ignores where the pointer is, and both solids stand upright.
    #[test]
    fn direction_constraint_vertical_stands_on_the_construction_plane() {
        for command in ["cylinder", "cone"] {
            let mut doc = Document::default();
            let mut processor = Processor::default();
            processor.submit(&mut doc, command);
            processor.submit(&mut doc, "directionconstraint=vertical");
            processor.submit(&mut doc, "0,0,0");
            processor.submit(&mut doc, "2");
            processor.submit_at(&mut doc, "5", Some([10.0, 0.0, 0.0]));
            assert!(!processor.is_running(), "{command}");
            let body = doc.state().objects[0].shape.body().unwrap();
            let (low, high) = body.bounds().unwrap();
            assert!(
                low[2].abs() < 1e-6 && (high[2] - 5.0).abs() < 1e-6,
                "{command}: {low:?} {high:?}"
            );
            let expected = if command == "cylinder" {
                PI * 4.0 * 5.0
            } else {
                PI * 4.0 * 5.0 / 3.0
            };
            let made = body.volume().unwrap();
            assert!(
                (made - expected).abs() < 1e-2 * expected,
                "{command}: {made}"
            );
        }
    }

    /// `DirectionConstraint=AroundCurve` grows from a point on a curve along the curve's tangent,
    /// the curve's direction being the way a typed height goes.
    #[test]
    fn direction_constraint_around_curve_follows_the_curves_tangent() {
        for command in ["cylinder", "cone"] {
            let mut doc = Document::default();
            doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
            let mut processor = Processor::default();
            processor.submit(&mut doc, command);
            processor.submit(&mut doc, "directionconstraint=aroundcurve");
            processor.click(&mut doc, [4.0, 0.0, 5.0]);
            processor.click(&mut doc, [4.0, 0.0, 0.0]);
            processor.submit(&mut doc, "1");
            processor.submit(&mut doc, "3");
            assert!(!processor.is_running(), "{command}");
            let body = doc.state().objects[1].shape.body().unwrap();
            let (low, high) = body.bounds().unwrap();
            assert!(
                (low[0] - 4.0).abs() < 1e-6 && (high[0] - 7.0).abs() < 1e-6,
                "{command}: {low:?} {high:?}"
            );
            let expected = if command == "cylinder" { PI * 3.0 } else { PI };
            let made = body.volume().unwrap();
            assert!(
                (made - expected).abs() < 1e-2 * expected,
                "{command}: {made}"
            );
        }
    }

    #[test]
    fn the_other_ways_measure_as_rhino_does() {
        // Rhino 8's volumes for the same picks (#448).
        for (lines, expected) in [
            (
                vec!["sphere", "3point", "0,0,0", "10,0,0", "5,5,0"],
                523.599,
            ),
            (
                vec!["sphere", "4point", "0,0,0", "10,0,0", "5,5,0", "5,2,4"],
                535.918,
            ),
            (vec!["cylinder", "2point", "0,0,0", "4,0,0", "5"], 62.832),
            (
                vec!["cylinder", "3point", "0,0,0", "4,0,0", "2,2,0", "5"],
                62.832,
            ),
            (vec!["cone", "2point", "0,0,0", "4,0,0", "5"], 20.944),
            (vec!["torus", "2point", "0,0,0", "20,0,0", "2"], 789.568),
            (
                vec!["torus", "3point", "0,0,0", "20,0,0", "10,10,0", "2"],
                789.568,
            ),
            (vec!["torus", "0,0,0", "diameter", "20", "2"], 789.568),
            (
                vec!["cone", "3point", "0,0,0", "4,0,0", "2,2,0", "5"],
                20.944,
            ),
        ] {
            let mut doc = Document::default();
            run(&mut doc, &lines);
            let made = volume(&doc);
            assert!(
                (made - expected).abs() < 1e-2,
                "{lines:?}: {made} against {expected}"
            );
        }
    }

    #[test]
    fn a_torus_around_a_curve_has_its_centre_on_the_curve() {
        let mut doc = Document::default();
        // a circle of radius 5 in XY: at its point (5,0,0) the curve runs along Y. The base
        // stands perpendicular to it there, the ring of radius 5 and a tube of radius 1 give the
        // torus 2 pi^2 R r^2
        let ring =
            doc.add(Curve::circle_on([0.0; 3], 5.0, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).unwrap());
        doc.select(&[ring]);
        run(&mut doc, &["torus", "AroundCurve", "", "5,0,0", "5", "1"]);
        let volume = doc
            .state()
            .objects
            .last()
            .unwrap()
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((volume - 2.0 * PI * PI * 5.0).abs() < 1e-2, "{volume}");
    }

    #[test]
    fn a_sphere_around_a_curve_is_centred_on_it() {
        let mut doc = Document::default();
        // a circle of radius 5 in XY: at (5,0,0) its centre sits on the curve; the base point
        // (5,0,2) is 2 from it, so the sphere has radius 2
        let ring =
            doc.add(Curve::circle_on([0.0; 3], 5.0, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).unwrap());
        doc.select(&[ring]);
        run(&mut doc, &["sphere", "AroundCurve", "", "5,0,0", "5,0,2"]);
        let volume = doc
            .state()
            .objects
            .last()
            .unwrap()
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((volume - 4.0 / 3.0 * PI * 8.0).abs() < 1e-2, "{volume}");
    }

    #[test]
    fn a_sphere_fitted_through_points_on_it() {
        // four points on a sphere of radius 3 about (1,2,3)
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "sphere",
                "fitpoints",
                "4,2,3",
                "-2,2,3",
                "1,5,3",
                "1,2,6",
                "",
            ],
        );
        let volume = doc
            .state()
            .objects
            .last()
            .unwrap()
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((volume - 4.0 / 3.0 * PI * 27.0).abs() < 1e-2, "{volume}");
    }
}

#[cfg(test)]
mod record_tests {
    use crate::commands::run;
    use curva_document::{Document, Unit};

    fn last_id(doc: &Document) -> u64 {
        doc.state().objects.last().expect("a primitive").id
    }

    fn size_of(doc: &Document, id: u64) -> [f64; 3] {
        let recipe = doc.recipe_of(id).expect("the primitive has its record");
        let shape = recipe.remade_shape().expect("a record makes its primitive");
        let (low, high) = shape.bounds().expect("bounds");
        std::array::from_fn(|k| ((high[k] - low[k]) * 1e6).round() / 1e6)
    }

    #[test]
    fn a_sphere_remembers_its_radius_and_a_move_keeps_it() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        run(&mut doc, &["Sphere", "0,0", "500"]);
        let id = last_id(&doc);
        assert_eq!(size_of(&doc, id), [1000.0, 1000.0, 1000.0]);
        doc.select(&[id]);
        run(&mut doc, &["Move", "0,0", "2000,0"]);
        let id = last_id(&doc);
        assert_eq!(size_of(&doc, id), [1000.0, 1000.0, 1000.0]);
    }

    #[test]
    fn a_cylinder_remembers_its_base_radius_and_height() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        run(&mut doc, &["Cylinder", "0,0", "500", "2000"]);
        let id = last_id(&doc);
        assert_eq!(size_of(&doc, id), [1000.0, 1000.0, 2000.0]);
    }

    #[test]
    fn a_cone_remembers_its_base_and_apex() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        run(&mut doc, &["Cone", "0,0", "500", "0,0,2000"]);
        // The kernel's bounds of a cone are a little under the apex (1999.8 mm), so allow half a mm.
        let size = size_of(&doc, last_id(&doc));
        assert!((size[2] - 2000.0).abs() < 0.5, "height {size:?}");
        assert!((size[0] - 1000.0).abs() < 1e-6);
    }

    #[test]
    fn a_torus_remembers_its_ring_and_tube() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        run(&mut doc, &["Torus", "0,0", "500", "100"]);
        assert_eq!(size_of(&doc, last_id(&doc)), [1200.0, 1200.0, 200.0]);
    }

    #[test]
    fn a_tube_remembers_its_radii_and_height() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        run(&mut doc, &["Tube", "0,0", "500", "400", "2000"]);
        assert_eq!(size_of(&doc, last_id(&doc)), [1000.0, 1000.0, 2000.0]);
    }

    #[test]
    fn a_metre_model_remembers_a_sphere_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        doc.set_recording_history(true);
        run(&mut doc, &["Sphere", "0,0", "0.5"]);
        assert_eq!(size_of(&doc, last_id(&doc)), [1.0, 1.0, 1.0]);
    }
}
