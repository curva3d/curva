//! `Circle`, as in Rhino. By default from its centre, then a radius, typed or picked; at the radius,
//! `Diameter` takes the diameter instead. Options `2Point` (the ends of a diameter) and `3Point`
//! (three points on the circle). `Vertical` stands the circle up on the construction plane, along
//! the direction of the radius point; `Orientation` takes the direction perpendicular to the circle
//! as well. Both are from Rhino's help page and not yet confirmed in Rhino. `Tangent` takes two curves
//! and a radius, or three curves; it picks the circle nearest the point clicked, and says so when none
//! fits. Rhino's other ways are still to come (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value, point_run, run_points};
use curva_document::Shape;
use curva_kernel::{Curve, Point, cross, dot, gap, sub, unit};
use std::f64::consts::{PI, TAU};

const TWO_POINT: &str = "2Point";
const THREE_POINT: &str = "3Point";
const AROUND_CURVE: &str = "AroundCurve";
const FIT_POINTS: &str = "FitPoints";
const DIAMETER: &str = "Diameter";
const VERTICAL: &str = "Vertical";
const ORIENTATION: &str = "Orientation";
const CIRCUMFERENCE: &str = "Circumference";
const AREA: &str = "Area";
const TANGENT: &str = "Tangent";

/// The recipe.
#[derive(Default)]
pub struct Circle;

fn point(cx: &Context<'_>, index: usize) -> Option<Point> {
    cx.values.get(index).and_then(Value::point)
}

/// The curve picked for `AroundCurve`, if the first answer is one.
fn picked_curve(cx: &Context<'_>) -> Option<Curve> {
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return None;
    };
    crate::commands::support::curves_of(cx.doc, ids)
        .into_iter()
        .next()
        .map(|(_, curve)| curve)
}

/// `v` with its part along `normal` taken away, as a unit vector; `None` if nothing is left.
fn flat_on(v: Point, normal: Point) -> Option<Point> {
    let along = dot(v, normal);
    unit(std::array::from_fn(|i| v[i] - normal[i] * along))
}

/// The radius of a circle from the radius step, and the direction it points in from the centre:
/// the picked point's direction, or none when a number was typed. Diameter halves it.
fn radius_and_base(cx: &Context<'_>, centre: Point) -> Option<(f64, Option<Point>)> {
    let value = cx.values.get(1)?;
    let (size, base) = match (value.point(), value.number()) {
        (Some(p), _) => (gap(centre, p), Some(sub(p, centre))),
        (None, Some(n)) => (n, None),
        _ => return None,
    };
    Some((
        if cx.toggle(DIAMETER) {
            size / 2.0
        } else {
            size
        },
        base,
    ))
}

/// The centre, radius and the two axes of a Vertical or Orientation circle. Vertical's circle
/// holds the construction plane's normal and the radius's direction across it; Orientation's is
/// perpendicular to the direction picked.
fn plane_frame(cx: &Context<'_>) -> Option<(Point, f64, [Point; 2])> {
    let [px, py] = cx.plane();
    let centre = point(cx, 0)?;
    let (radius, base) = radius_and_base(cx, centre)?;
    if cx.mode == Some(ORIENTATION) {
        let facing = point(cx, 2).and_then(|d| unit(sub(d, centre)))?;
        let across = flat_on(base.unwrap_or(px), facing)?;
        Some((centre, radius, [across, cross(facing, across)]))
    } else {
        let normal = unit(cross(px, py))?;
        let across = flat_on(base.unwrap_or(px), normal)?;
        Some((centre, radius, [across, normal]))
    }
}

/// The centre and radius of a circle drawn from its centre and a typed or picked size; Diameter
/// halves the size. Circumference and Area take the size as the measure: a typed value gives the
/// radius C / 2π or √(A / π), and a picked point gives the radius as its distance from the centre.
fn centre_and_size(cx: &Context<'_>) -> Option<(Point, f64)> {
    let centre = point(cx, 0)?;
    let value = cx.values.get(1)?;
    let measured = match cx.mode {
        Some(CIRCUMFERENCE | AREA) => Some(match (value.point(), value.number()) {
            (Some(p), _) => gap(centre, p),
            (None, Some(n)) if cx.mode == Some(CIRCUMFERENCE) => n / TAU,
            (None, Some(n)) => (n / PI).sqrt(),
            _ => return None,
        }),
        _ => None,
    };
    if let Some(radius) = measured {
        return Some((centre, radius));
    }
    let size = value.number()?;
    Some((
        centre,
        if cx.toggle(DIAMETER) {
            size / 2.0
        } else {
            size
        },
    ))
}

/// The step for the size after the centre: a radius or diameter, a circumference, or an area. The
/// measures also take a point, which gives the radius as it does for the radius.
fn size_step(cx: &Context<'_>, centre: Point) -> StepDef {
    let prompt = match cx.mode {
        Some(CIRCUMFERENCE) => "prompt.circle.circumference",
        Some(AREA) => "prompt.circle.area",
        _ if cx.toggle(DIAMETER) => "prompt.circle.diameter",
        _ => "prompt.circle.radius",
    };
    match cx.mode {
        Some(CIRCUMFERENCE | AREA) => StepDef::point_or_number(prompt).from(centre).offering(&[]),
        _ => StepDef::number(prompt).from(centre).offering(&[DIAMETER]),
    }
}

/// Vertical and Orientation: the centre, then the radius, picked or typed. Orientation then asks
/// for the direction perpendicular to the circle.
fn plane_steps(cx: &Context<'_>) -> Vec<StepDef> {
    let mut steps = vec![StepDef::point("prompt.circle.centre").offering(&[
        TWO_POINT,
        THREE_POINT,
        AROUND_CURVE,
        FIT_POINTS,
        VERTICAL,
        ORIENTATION,
    ])];
    let Some(centre) = point(cx, 0) else {
        return steps;
    };
    let prompt = if cx.toggle(DIAMETER) {
        "prompt.circle.diameter"
    } else {
        "prompt.circle.radius"
    };
    steps.push(
        StepDef::point_or_number(prompt)
            .from(centre)
            .offering(&[DIAMETER]),
    );
    if cx.mode == Some(ORIENTATION) && cx.values.get(1).is_some() {
        steps.push(StepDef::point("prompt.circle.orientation").from(centre));
    }
    steps
}

/// AroundCurve: the curve, a point on it (the centre), then the radius, the circle standing
/// perpendicular to the curve there.
/// Tangent: two curves and a radius, or three curves; then a point near where the circle goes,
/// which picks among the circles that fit, nearest first.
fn tangent_steps(cx: &Context<'_>) -> Vec<StepDef> {
    let mut steps = vec![
        StepDef::objects("prompt.circle.tangent_curves")
            .curves()
            .at_least(2),
    ];
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return steps;
    };
    let count = crate::commands::support::curves_of(cx.doc, ids).len();
    let answered = cx.values.len();
    if count == 2 {
        steps.push(StepDef::number("prompt.circle.tangent_radius"));
        if answered >= 2 {
            steps.push(StepDef::point("prompt.circle.tangent_near"));
        }
    } else if count == 3 && answered >= 1 {
        steps.push(StepDef::point("prompt.circle.tangent_near"));
    }
    steps
}

/// The circle Tangent makes: the solution nearest the point picked, or an error when none fits.
fn tangent_made(cx: &Context<'_>) -> Result<Made, Message> {
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return Ok(Made::default());
    };
    let curves: Vec<Curve> = crate::commands::support::curves_of(cx.doc, ids)
        .into_iter()
        .map(|(_, curve)| curve)
        .collect();
    let (radius, pick) = match curves.len() {
        2 => (
            cx.values.get(1).and_then(Value::number),
            cx.values.get(2).and_then(Value::point),
        ),
        3 => (None, cx.values.get(1).and_then(Value::point)),
        other => {
            return Err(Message::with(
                "error.circle.tangent_count",
                vec![other.to_string()],
            ));
        }
    };
    let (Some(pick), true) = (pick, curves.len() == 3 || radius.is_some()) else {
        return Err(Message::new("error.circle.tangent_missing"));
    };
    let [x, y] = cx.plane();
    let plane = (cx.doc.work_frame().0, x, y);
    let found = curva_kernel::tangent_circle::tangent_circles(&curves, plane, radius, &[pick]);
    let Some((centre, r)) = found.first().copied() else {
        return Err(Message::new("error.circle.no_tangent"));
    };
    circle_made(centre, r, [x, y], Vec::new())
}

fn around_steps(cx: &Context<'_>) -> Vec<StepDef> {
    let mut steps = vec![StepDef::objects("prompt.circle.around").curves().one()];
    let Some(curve) = picked_curve(cx) else {
        return steps;
    };
    steps.push(StepDef::point("prompt.circle.around_point"));
    if let Some(at) = point(cx, 1) {
        let centre = crate::commands::support::perpendicular_frame(&curve, at)
            .map_or(at, |(centre, _)| centre);
        let prompt = if cx.toggle(DIAMETER) {
            "prompt.circle.diameter"
        } else {
            "prompt.circle.radius"
        };
        steps.push(StepDef::number(prompt).from(centre).offering(&[DIAMETER]));
    }
    steps
}

impl Recipe for Circle {
    const NAME: &'static str = "circle";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::mode(TWO_POINT),
        OptionDef::mode(THREE_POINT),
        OptionDef::mode(AROUND_CURVE),
        OptionDef::mode(FIT_POINTS),
        OptionDef::mode(VERTICAL),
        OptionDef::mode(ORIENTATION),
        OptionDef::mode(CIRCUMFERENCE),
        OptionDef::mode(AREA),
        OptionDef::mode(TANGENT),
        OptionDef::toggle(DIAMETER, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let first = point(cx, 0);
        match cx.mode {
            Some(AROUND_CURVE) => around_steps(cx),
            Some(TANGENT) => tangent_steps(cx),
            Some(VERTICAL | ORIENTATION) => plane_steps(cx),
            Some(FIT_POINTS) => {
                point_run(cx, "prompt.circle.fit_first", "prompt.circle.fit_next", 3)
            }
            Some(TWO_POINT) => {
                let mut steps = vec![StepDef::point("prompt.circle.diameter_start").offering(&[])];
                steps.extend(first.map(|a| {
                    StepDef::point("prompt.circle.diameter_end")
                        .from(a)
                        .offering(&[])
                }));
                steps
            }
            Some(THREE_POINT) => {
                let mut steps = vec![StepDef::point("prompt.circle.first").offering(&[])];
                if let Some(a) = first {
                    steps.push(StepDef::point("prompt.circle.second").from(a).offering(&[]));
                    if let Some(b) = point(cx, 1) {
                        steps.push(StepDef::point("prompt.circle.third").from(b).offering(&[]));
                    }
                }
                steps
            }
            _ => {
                let mut steps = vec![StepDef::point("prompt.circle.centre").offering(&[
                    TWO_POINT,
                    THREE_POINT,
                    AROUND_CURVE,
                    TANGENT,
                    FIT_POINTS,
                    VERTICAL,
                    ORIENTATION,
                    CIRCUMFERENCE,
                    AREA,
                ])];
                if let Some(centre) = first {
                    steps.push(size_step(cx, centre));
                }
                steps
            }
        }
    }

    /// Ends only with enough points: the command stays open and asks again otherwise.
    fn finish_check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if matches!(cx.mode, Some(FIT_POINTS)) && run_points(cx).len() < 3 {
            return Err(Message::new("error.circle_three_points"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(TANGENT) {
            return tangent_made(cx);
        }
        let [mut x, mut y] = cx.plane();
        let (centre, radius, guides) = match cx.mode {
            Some(TWO_POINT) => match (point(cx, 0), point(cx, 1)) {
                (Some(a), Some(b)) => (
                    std::array::from_fn(|i| (a[i] + b[i]) / 2.0),
                    gap(a, b) / 2.0,
                    Curve::line(a, b).ok().into_iter().collect(),
                ),
                _ => return Ok(Made::default()),
            },
            Some(THREE_POINT) => match (point(cx, 0), point(cx, 1), point(cx, 2)) {
                (Some(a), Some(b), Some(c)) => {
                    // In the plane of the three points, as in Rhino (#695).
                    [x, y] = crate::commands::plane_through(a, b, c, [x, y]);
                    let Some((centre, radius)) = crate::commands::circle_through(a, b, c, [x, y])
                    else {
                        return Err(Message::new("error.arc_points_in_line"));
                    };
                    (centre, radius, Vec::new())
                }
                (Some(a), Some(b), None) => {
                    return Ok(Made {
                        guides: Curve::line(a, b).ok().into_iter().collect(),
                        ..Made::default()
                    });
                }
                _ => return Ok(Made::default()),
            },
            Some(AROUND_CURVE) => {
                let (Some(curve), Some(at), Some(size)) = (
                    picked_curve(cx),
                    point(cx, 1),
                    cx.values.get(2).and_then(Value::number),
                ) else {
                    return Ok(Made::default());
                };
                let Some((centre, [ax, ay])) =
                    crate::commands::support::perpendicular_frame(&curve, at)
                else {
                    return Err(Message::new("error.around_curve"));
                };
                [x, y] = [ax, ay];
                let radius = if cx.toggle(DIAMETER) {
                    size / 2.0
                } else {
                    size
                };
                (centre, radius, Vec::new())
            }
            Some(VERTICAL | ORIENTATION) => {
                let Some((centre, radius, [across, up])) = plane_frame(cx) else {
                    return Ok(Made::default());
                };
                [x, y] = [across, up];
                (centre, radius, Vec::new())
            }
            Some(FIT_POINTS) => match fit_centre(cx, [x, y])? {
                Some((centre, radius)) => (centre, radius, Vec::new()),
                None => return Ok(Made::default()),
            },
            _ => match centre_and_size(cx) {
                Some((centre, radius)) => (centre, radius, Vec::new()),
                None => return Ok(Made::default()),
            },
        };
        circle_made(centre, radius, [x, y], guides)
    }
}

/// The circle through the points picked for FitPoints, if there are three.
fn fit_centre(cx: &Context<'_>, plane: [Point; 2]) -> Result<Option<(Point, f64)>, Message> {
    let points = run_points(cx);
    if points.len() < 3 {
        return Ok(None);
    }
    crate::commands::support::fit_points(&points, plane)
        .map(Some)
        .ok_or_else(|| Message::new("error.fit_points"))
}

/// The circle made, with its guides, as the command's result.
fn circle_made(
    centre: Point,
    radius: f64,
    [x, y]: [Point; 2],
    guides: Vec<Curve>,
) -> Result<Made, Message> {
    let circle = Curve::circle_on(centre, radius, x, y)
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    Ok(Made {
        add: vec![Shape::Curve(circle)],
        guides,
        message: Some(Message::new("done.circle")),
        ..Made::default()
    })
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use std::f64::consts::TAU;

    fn length(doc: &Document) -> f64 {
        doc.state().objects[0].curve().unwrap().length().unwrap()
    }

    #[test]
    fn makes_a_circle_of_the_right_size() {
        let mut doc = Document::default();
        run(&mut doc, &["circle", "1,2,3", "5"]);
        assert!((length(&doc) - TAU * 5.0).abs() < 1e-9);
    }

    #[test]
    fn a_circle_goes_on_the_plane_being_drawn_on() {
        let mut doc = Document::default();
        doc.set_work_plane([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        run(&mut doc, &["circle", "0,10", "5"]);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(points.iter().all(|p| p[1].abs() < 1e-9));
        assert!(points.iter().any(|p| (p[2] - 15.0).abs() < 1e-6));
    }

    #[test]
    fn a_circle_keeps_the_plane_its_centre_was_picked_on() {
        let mut doc = Document::default();
        let mut processor = crate::Processor::default();
        doc.set_work_plane([[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        processor.submit(&mut doc, "circle");
        processor.submit(&mut doc, "0,0,0");
        doc.set_work_plane([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
        processor.submit(&mut doc, "4");
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(points.iter().all(|p| p[0].abs() < 1e-9));
    }

    #[test]
    fn a_zero_radius_makes_nothing() {
        let mut doc = Document::default();
        run(&mut doc, &["c", "0,0", "0"]);
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn diameter_takes_the_diameter_and_is_remembered() {
        let mut doc = Document::default();
        run(&mut doc, &["circle", "0,0", "diameter", "10"]);
        run(&mut doc, &["circle", "20,0", "10"]);
        for object in &doc.state().objects {
            let length = object.curve().unwrap().length().unwrap();
            assert!((length - TAU * 5.0).abs() < 1e-9);
        }
    }

    #[test]
    fn vertical_stands_the_circle_up_along_the_plane_x_for_a_typed_radius() {
        let mut doc = Document::default();
        run(&mut doc, &["circle", "vertical", "0,0,0", "5"]);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(points.iter().all(|p| p[1].abs() < 1e-9));
        assert!(points.iter().any(|p| (p[2] - 5.0).abs() < 1e-6));
    }

    #[test]
    fn vertical_takes_its_direction_from_the_radius_point() {
        let mut doc = Document::default();
        run(&mut doc, &["circle", "vertical", "0,0,0", "3,4,0"]);
        assert!((length(&doc) - TAU * 5.0).abs() < 1e-9);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(
            points
                .iter()
                .all(|p| (4.0 * p[0] - 3.0 * p[1]).abs() < 1e-6)
        );
    }

    #[test]
    fn orientation_puts_the_circle_perpendicular_to_the_direction_given() {
        let mut doc = Document::default();
        run(&mut doc, &["circle", "orientation", "0,0,0", "5", "0,1,0"]);
        assert!((length(&doc) - TAU * 5.0).abs() < 1e-9);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(points.iter().all(|p| p[1].abs() < 1e-9));
    }

    #[test]
    fn circumference_and_area_give_the_radius_from_the_measure() {
        let mut doc = Document::default();
        run(&mut doc, &["circle", "circumference", "0,0,0", "20"]);
        assert!((length(&doc) - 20.0).abs() < 1e-9);
        let mut doc = Document::default();
        run(&mut doc, &["circle", "area", "0,0,0", "12.566370614359172"]);
        assert!((length(&doc) - TAU * 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_picked_point_gives_the_radius_for_the_measures_too() {
        let mut doc = Document::default();
        run(&mut doc, &["circle", "area", "0,0,0", "3,4,0"]);
        assert!((length(&doc) - TAU * 5.0).abs() < 1e-9);
    }

    #[test]
    fn two_point_and_three_point() {
        let mut doc = Document::default();
        run(&mut doc, &["circle", "2point", "-3,0", "3,0"]);
        assert!((length(&doc) - TAU * 3.0).abs() < 1e-9);
        let mut doc = Document::default();
        run(&mut doc, &["circle", "3point", "4,0", "0,4", "-4,0"]);
        assert!((length(&doc) - TAU * 4.0).abs() < 1e-9);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(points.iter().all(|p| (p[0].hypot(p[1]) - 4.0).abs() < 1e-6));
    }

    #[test]
    fn around_a_curve_stands_perpendicular_with_its_centre_on_the_curve() {
        let mut doc = Document::default();
        // a square of side 4; its bottom side runs along X, so the circle at (2,0,0) stands in
        // the YZ plane, perpendicular to X, with radius 1
        let ring = doc.add(
            curva_kernel::Curve::polyline(
                vec![
                    [0.0, 0.0, 0.0],
                    [4.0, 0.0, 0.0],
                    [4.0, 4.0, 0.0],
                    [0.0, 4.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.select(&[ring]);
        run(&mut doc, &["circle", "AroundCurve", "", "2,0,0", "1"]);
        let circle = doc.state().objects.last().unwrap().curve().unwrap();
        assert!((circle.length().unwrap() - TAU).abs() < 1e-6);
        let points = circle.sample().unwrap();
        assert!(points.iter().all(|p| (p[0] - 2.0).abs() < 1e-6));
        let centre = points.iter().fold([0.0; 3], |c, p| {
            std::array::from_fn(|i| c[i] + p[i] / points.len() as f64)
        });
        assert!(centre[1].abs() < 1e-2 && centre[2].abs() < 1e-2);
    }

    #[test]
    fn fit_points_is_a_circle_through_points_on_one() {
        let mut doc = Document::default();
        // points on a circle of radius 5 about 1,2: the fit gives it back
        // Enter ends the points
        run(
            &mut doc,
            &["circle", "fitpoints", "6,2", "1,7", "-4,2", "1,-3", ""],
        );
        let circle = doc.state().objects.last().unwrap().curve().unwrap();
        assert!((circle.length().unwrap() - TAU * 5.0).abs() < 1e-6);
    }

    #[test]
    fn fit_through_two_points_stays_open_with_the_reason() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["circle", "fitpoints", "0,0", "5,0", ""]);
        assert!(processor.prompt().unwrap().contains("three"));
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn tangent_to_two_axes_with_a_radius_is_the_circle_nearest_the_pick() {
        let mut doc = Document::default();
        let a = doc.add(curva_kernel::Curve::line([-100.0, 0.0, 0.0], [100.0, 0.0, 0.0]).unwrap());
        let b = doc.add(curva_kernel::Curve::line([0.0, -100.0, 0.0], [0.0, 100.0, 0.0]).unwrap());
        doc.select(&[a, b]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "circle");
        processor.submit(&mut doc, "Tangent");
        processor.submit(&mut doc, "1");
        processor.click(&mut doc, [0.9, 0.9, 0.0]);
        assert_eq!(doc.state().objects.len(), 3, "the two lines and the circle");
        let circle = doc.state().objects.last().unwrap().curve().unwrap();
        assert!((circle.length().unwrap() - TAU).abs() < 1e-6);
    }

    #[test]
    fn tangent_to_three_lines_is_the_incircle_with_its_radius_found() {
        let mut doc = Document::default();
        let a = doc.add(curva_kernel::Curve::line([0.0, 0.0, 0.0], [6.0, 0.0, 0.0]).unwrap());
        let b = doc.add(curva_kernel::Curve::line([0.0, 0.0, 0.0], [0.0, 8.0, 0.0]).unwrap());
        let c = doc.add(curva_kernel::Curve::line([6.0, 0.0, 0.0], [0.0, 8.0, 0.0]).unwrap());
        doc.select(&[a, b, c]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "circle");
        processor.submit(&mut doc, "Tangent");
        processor.click(&mut doc, [1.8, 1.8, 0.0]);
        assert_eq!(
            doc.state().objects.len(),
            4,
            "the three lines and the circle"
        );
        let circle = doc.state().objects.last().unwrap().curve().unwrap();
        assert!((circle.length().unwrap() - 4.0 * std::f64::consts::PI).abs() < 1e-6);
    }
}
