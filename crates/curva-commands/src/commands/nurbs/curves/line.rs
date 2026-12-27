//! `Line`, as in Rhino: a straight line between two points. Option `BothSides` makes the first
//! point the middle of the line. Options `Vertical` (along the construction plane's normal),
//! `Angled` (the base line's direction turned by a typed angle), `Bisector` (along the bisector of
//! an angle) and `FourPoint` (on a base line, both ends dropped onto it) follow Rhino 8's measured
//! geometry (#514). `Normal`, `Perpendicular` and `Tangent` take a curve, then a start dropped onto
//! it, then the end. `Extension` takes a curve picked near one of its ends, then the end point or
//! a typed length: the line runs on from that end along the curve's direction there.

use super::support::leaving;
use crate::Message;
use crate::commands::curve_at;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Curve, Point, Spline, cross, dot, gap, sub, unit};

const BOTH_SIDES: &str = "BothSides";
const VERTICAL: &str = "Vertical";
const ANGLED: &str = "Angled";
const BISECTOR: &str = "Bisector";
const FOUR_POINT: &str = "FourPoint";
const NORMAL: &str = "Normal";
const PERPENDICULAR: &str = "Perpendicular";
const TANGENT: &str = "Tangent";
const EXTENSION: &str = "Extension";

/// One question the line asks: its prompt, whether it takes a typed number or a curve picked, and
/// the answer it is measured from, for the pointer's rubber band.
struct Ask {
    prompt: &'static str,
    number: bool,
    curve: bool,
    from: Option<usize>,
}

/// The questions for the way chosen, in Rhino's order.
fn asks(mode: Option<&str>) -> Vec<Ask> {
    let ask = |prompt: &'static str, number: bool, from: Option<usize>| Ask {
        prompt,
        number,
        curve: false,
        from,
    };
    let pick = |prompt: &'static str| Ask {
        prompt,
        number: false,
        curve: true,
        from: None,
    };
    match mode {
        Some(NORMAL | PERPENDICULAR | TANGENT) => vec![
            pick("prompt.line.curve"),
            ask("prompt.line.start", false, None),
            ask("prompt.line.end", false, Some(1)),
        ],
        Some(ANGLED) => vec![
            ask("prompt.line.base_start", false, None),
            ask("prompt.line.base_end", false, Some(0)),
            ask("prompt.line.pivot", true, None),
            ask("prompt.line.end", false, Some(0)),
        ],
        Some(BISECTOR) => vec![
            ask("prompt.line.bisector_start", false, None),
            ask("prompt.line.bisect_start", false, Some(0)),
            ask("prompt.line.bisect_end", false, Some(0)),
            ask("prompt.line.end", false, Some(0)),
        ],
        Some(FOUR_POINT) => vec![
            ask("prompt.line.base_start", false, None),
            ask("prompt.line.base_end", false, Some(0)),
            ask("prompt.line.start", false, None),
            ask("prompt.line.end", false, Some(2)),
        ],
        _ => vec![
            ask("prompt.line.start", false, None),
            ask("prompt.line.end", false, Some(0)),
        ],
    }
}

fn point(cx: &Context<'_>, index: usize) -> Option<Point> {
    cx.values.get(index).and_then(Value::point)
}

/// `p` moved along the unit vector `direction` from `origin`, to the foot of its perpendicular.
fn foot(origin: Point, direction: Point, p: Point) -> Point {
    let along = dot(sub(p, origin), direction);
    std::array::from_fn(|i| origin[i] + direction[i] * along)
}

/// The construction plane's normal, which Vertical and Angled go along or turn about.
fn normal(cx: &Context<'_>) -> Option<Point> {
    let [x, y] = cx.plane();
    unit(cross(x, y))
}

/// The unit direction of the base line, from its start to its end; `None` if they coincide.
fn base_direction(cx: &Context<'_>) -> Option<Point> {
    unit(sub(point(cx, 1)?, point(cx, 0)?))
}

/// The unit direction of the bisector of the angle at the first point, between the other two.
fn bisector(cx: &Context<'_>) -> Option<Point> {
    let apex = point(cx, 0)?;
    let one = unit(sub(point(cx, 1)?, apex))?;
    let two = unit(sub(point(cx, 2)?, apex))?;
    unit(std::array::from_fn(|i| one[i] + two[i]))
}

/// The curve the first answer picked, if it is one.
fn picked_curve(cx: &Context<'_>) -> Option<Curve> {
    let id = match cx.values.first()? {
        Value::Objects(ids) => *ids.first()?,
        _ => return None,
    };
    cx.doc
        .state()
        .objects
        .iter()
        .find(|object| object.id == id)?
        .curve()
        .cloned()
}

/// The unit tangent of the spline at `u`, and the unit direction it bends toward there, `None`
/// where it is straight. Only the tangent's line is used, so its sign does not matter. Inside the
/// curve the derivatives come from the side of `u` whose span next to it is the longer: an
/// interior knot close to `u` would leave a tiny span on the other side, and the derivatives
/// divide by spans. At the ends they come from the end itself.
fn tangent_and_bend(spline: &Spline, u: f64) -> Option<(Point, Option<Point>)> {
    let (first, last) = spline.domain();
    let (_, slope, second) = if u <= first {
        leaving(spline, false)
    } else if u >= last {
        leaving(spline, true)
    } else {
        let before = spline
            .knots
            .iter()
            .copied()
            .filter(|k| *k < u)
            .fold(first, f64::max);
        let after = spline
            .knots
            .iter()
            .copied()
            .filter(|k| *k > u)
            .fold(last, f64::min);
        let (left, right) = spline.split(u)?;
        if u - before >= after - u {
            left.end_derivatives()
        } else {
            leaving(&right, false)
        }
    };
    let tangent = unit(slope)?;
    let along = dot(second, tangent);
    let across: Point = std::array::from_fn(|i| second[i] - along * tangent[i]);
    // Straight where the bending is noise next to the speed squared.
    let size = dot(across, across).sqrt();
    let bend = if size > 1e-9 * dot(slope, slope) {
        unit(across)
    } else {
        None
    };
    Some((tangent, bend))
}

/// The start, dropped onto the picked curve, with the curve's unit tangent there and the way it
/// bends (`None` where it is straight).
fn on_curve(cx: &Context<'_>) -> Option<(Point, Point, Option<Point>)> {
    let curve = picked_curve(cx)?;
    let on = curve.closest_point(point(cx, 1)?).ok()?;
    let spline = Spline::of(&curve).ok()?;
    let (first, last) = spline.domain();
    let u = spline.closest(on).clamp(first, last);
    let (tangent, bend) = tangent_and_bend(&spline, u)?;
    Some((on, tangent, bend))
}

/// `p` projected onto the normal plane of the curve at `origin`: the plane through `origin` across
/// `tangent`, whichever plane the curve lies in. Rhino ends Perpendicular there, and Normal on a
/// straight curve.
fn normal_plane(origin: Point, tangent: Point, p: Point) -> Point {
    let along = dot(sub(p, origin), tangent);
    std::array::from_fn(|i| p[i] - along * tangent[i])
}

/// `Extension`'s steps: the pick on the curve near the end, then the end point or a typed length.
fn extension_steps(cx: &Context<'_>) -> Vec<StepDef> {
    let mut steps = vec![StepDef::pick("prompt.line.extension_curve").offering(&[])];
    if !cx.values.is_empty() {
        steps.push(StepDef::point_or_number("prompt.line.extension_end").offering(&[]));
    }
    steps
}

/// The end of the curve nearest the pick, the point there and the way out of the curve past it,
/// and the line's end: the foot of the end point on that way out, or a typed length along it.
fn extension(cx: &Context<'_>) -> Option<(Point, Point)> {
    let pick = point(cx, 0)?;
    let (_, curve) =
        curve_at(cx.doc, pick, crate::recipe::on_curve(cx.doc.state().unit)).ok()??;
    let spline = Spline::of(&curve).ok()?;
    let (first, last) = spline.domain();
    let at_last = gap(pick, spline.point(last)) <= gap(pick, spline.point(first));
    let (from, slope, _) = leaving(&spline, at_last);
    let direction = unit(slope)?;
    let end = match cx.values.get(1)? {
        Value::Point(p) => foot(from, direction, *p),
        Value::Number(n) => std::array::from_fn(|i| from[i] + direction[i] * n),
        _ => return None,
    };
    Some((from, end))
}

/// The line's middle (or start) and its end in the way chosen, from the answers so far; `None`
/// until they make one.
fn ends(cx: &Context<'_>) -> Option<(Point, Point)> {
    match cx.mode {
        Some(EXTENSION) => extension(cx),
        Some(VERTICAL) => {
            let start = point(cx, 0)?;
            Some((start, foot(start, normal(cx)?, point(cx, 1)?)))
        }
        Some(ANGLED) => {
            let base = point(cx, 0)?;
            let along = base_direction(cx)?;
            let turn = cx.values.get(2)?.number()?.to_radians();
            let across = cross(normal(cx)?, along);
            let direction = unit(std::array::from_fn(|i| {
                along[i] * turn.cos() + across[i] * turn.sin()
            }))?;
            Some((base, foot(base, direction, point(cx, 3)?)))
        }
        Some(BISECTOR) => {
            let apex = point(cx, 0)?;
            Some((apex, foot(apex, bisector(cx)?, point(cx, 3)?)))
        }
        Some(FOUR_POINT) => {
            let base = point(cx, 0)?;
            let along = base_direction(cx)?;
            Some((
                foot(base, along, point(cx, 2)?),
                foot(base, along, point(cx, 3)?),
            ))
        }
        Some(NORMAL | PERPENDICULAR | TANGENT) => {
            let (on, tangent, bend) = on_curve(cx)?;
            let end = point(cx, 2)?;
            let finish = match (cx.mode, bend) {
                // Normal runs toward the bend; where the curve is straight, it runs across.
                (Some(NORMAL), Some(bend)) => foot(on, bend, end),
                (Some(NORMAL | PERPENDICULAR), _) => normal_plane(on, tangent, end),
                _ => foot(on, tangent, end),
            };
            Some((on, finish))
        }
        _ => Some((point(cx, 0)?, point(cx, 1)?)),
    }
}

/// The recipe.
#[derive(Default)]
pub struct Line;

impl Recipe for Line {
    const NAME: &'static str = "line";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(BOTH_SIDES, false),
        OptionDef::mode(VERTICAL),
        OptionDef::mode(ANGLED),
        OptionDef::mode(BISECTOR),
        OptionDef::mode(FOUR_POINT),
        OptionDef::mode(NORMAL),
        OptionDef::mode(PERPENDICULAR),
        OptionDef::mode(TANGENT),
        OptionDef::mode(EXTENSION),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(EXTENSION) {
            return extension_steps(cx);
        }
        let list = asks(cx.mode);
        let asked = cx.values.len().min(list.len() - 1);
        list[..=asked]
            .iter()
            .enumerate()
            .map(|(index, ask)| {
                let step = if ask.curve {
                    StepDef::objects(ask.prompt).curves().one()
                } else if ask.number {
                    StepDef::number(ask.prompt)
                } else {
                    StepDef::point(ask.prompt)
                };
                // Rhino lists the options only at the first prompt, and only while no way is chosen.
                let step = if index > 0 || cx.mode.is_some() {
                    step.offering(&[])
                } else {
                    step
                };
                match ask.from.and_then(|from| point(cx, from)) {
                    Some(base) => step.from(base),
                    None => step,
                }
            })
            .collect()
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        match cx.mode {
            Some(ANGLED | FOUR_POINT) if cx.values.len() >= 2 && base_direction(cx).is_none() => {
                Err(Message::new("error.line_base"))
            }
            Some(BISECTOR) if cx.values.len() >= 3 && bisector(cx).is_none() => {
                Err(Message::new("error.line_sides"))
            }
            _ => Ok(()),
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some((middle, end)) = ends(cx) else {
            // A curve with no direction at the point picked: say so, rather than make nothing.
            if let Some(NORMAL | PERPENDICULAR | TANGENT) = cx.mode {
                return Err(Message::new("error.line_direction"));
            }
            return Ok(Made::default());
        };
        // BothSides: the middle is the first point, so the other end mirrors the end through it.
        let start: Point = if cx.toggle(BOTH_SIDES) {
            std::array::from_fn(|i| 2.0 * middle[i] - end[i])
        } else {
            middle
        };
        let line = Curve::line(start, end)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        Ok(Made {
            add: vec![Shape::Curve(line)],
            message: Some(Message::new("done.line")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn makes_a_line_of_the_right_length() {
        let mut doc = Document::default();
        run(&mut doc, &["line", "0,0,0", "3,4,0"]);
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - 5.0).abs() < 1e-9);
    }

    #[test]
    fn identical_points_make_nothing() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["l", "1,1", "1,1"]);
        assert!(doc.state().objects.is_empty());
        assert!(!processor.is_running());
    }

    #[test]
    fn both_sides_starts_from_the_middle_and_is_remembered() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["line", "bothsides"]);
        assert!(processor.prompt().unwrap().contains("BothSides=Yes"));
        run(&mut doc, &["line", "0,0", "3,4"]);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert_eq!(points[0], [-3.0, -4.0, 0.0]);
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - 10.0).abs() < 1e-9);
    }

    /// A line from 0 to 10 on the x axis, then Extension: the curve picked at `pick`, then the
    /// answer typed. The pick is a click, as the interface makes it.
    fn extended(pick: [f64; 3], answer: &str) -> Document {
        let mut doc = Document::default();
        doc.add(curva_kernel::Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "line");
        processor.submit(&mut doc, "extension");
        processor.click(&mut doc, pick);
        processor.submit(&mut doc, answer);
        doc
    }

    #[test]
    fn extension_runs_on_from_the_end_nearest_the_pick_by_a_typed_length() {
        // Picked near 10: the extension runs on from 10 by 5.
        let doc = extended([9.0, 0.0, 0.0], "5");
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [10.0, 0.0, 0.0]) < 1e-9);
        assert!(curva_kernel::gap(last, [15.0, 0.0, 0.0]) < 1e-9);
    }

    #[test]
    fn extension_at_the_start_runs_the_other_way_to_a_point() {
        // Picked near 0, the start: the end point 3,4 drops onto the way out, to -3.
        let doc = extended([1.0, 0.0, 0.0], "-3,4,0");
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [0.0; 3]) < 1e-9);
        assert!(curva_kernel::gap(last, [-3.0, 0.0, 0.0]) < 1e-9);
    }

    #[test]
    fn extension_with_a_point_is_the_foot_of_it_on_the_way_out() {
        // Picked near 10; the end point 12,4 lies beside the way out, so it drops to 12.
        let doc = extended([9.0, 0.0, 0.0], "12,4,0");
        let (_, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(last, [12.0, 0.0, 0.0]) < 1e-9);
    }

    /// The first and last points of the line made by the last answer.
    fn ends_of(doc: &Document, index: usize) -> (curva_kernel::Point, curva_kernel::Point) {
        let points = doc.state().objects[index]
            .curve()
            .unwrap()
            .sample()
            .unwrap();
        (points[0], points[points.len() - 1])
    }

    #[test]
    fn vertical_ends_on_the_construction_normal_as_in_rhino() {
        // Measured in Rhino 8 (#514): start 0,0,0 and end 20,5,7 give 0,0,0 to 0,0,7.
        let mut doc = Document::default();
        run(&mut doc, &["line", "vertical", "0,0,0", "20,5,7"]);
        let (first, last) = ends_of(&doc, 0);
        assert!(curva_kernel::gap(first, [0.0, 0.0, 0.0]) < 1e-9);
        assert!(curva_kernel::gap(last, [0.0, 0.0, 7.0]) < 1e-9);
    }

    #[test]
    fn angled_turns_the_base_direction_by_the_pivot_angle_as_in_rhino() {
        // Measured in Rhino 8 (#514): base 0,0 to 10,0, pivot 30, end 20,20 give 0,0 to
        // 23.660254, 13.660254: the end dropped onto the angled line.
        let mut doc = Document::default();
        run(&mut doc, &["line", "angled", "0,0", "10,0", "30", "20,20"]);
        let (first, last) = ends_of(&doc, 0);
        assert!(curva_kernel::gap(first, [0.0, 0.0, 0.0]) < 1e-9);
        assert!(curva_kernel::gap(last, [23.660254, 13.660254, 0.0]) < 1e-6);
    }

    #[test]
    fn bisector_runs_along_the_bisector_of_the_angle_as_in_rhino() {
        // Measured in Rhino 8 (#514): vertex 0,0, sides to 10,0 and 0,10, end 20,10 give 0,0 to
        // 15,15.
        let mut doc = Document::default();
        run(
            &mut doc,
            &["line", "bisector", "0,0", "10,0", "0,10", "20,10"],
        );
        let (first, last) = ends_of(&doc, 0);
        assert!(curva_kernel::gap(first, [0.0, 0.0, 0.0]) < 1e-9);
        assert!(curva_kernel::gap(last, [15.0, 15.0, 0.0]) < 1e-9);
    }

    #[test]
    fn four_point_drops_both_ends_onto_the_base_line_as_in_rhino() {
        // Measured in Rhino 8 (#514): base 0,0 to 10,0, start 0,10, end 20,20 give 0,0 to 20,0.
        let mut doc = Document::default();
        run(
            &mut doc,
            &["line", "fourpoint", "0,0", "10,0", "0,10", "20,20"],
        );
        let (first, last) = ends_of(&doc, 0);
        assert!(curva_kernel::gap(first, [0.0, 0.0, 0.0]) < 1e-9);
        assert!(curva_kernel::gap(last, [20.0, 0.0, 0.0]) < 1e-9);
    }

    #[test]
    fn both_sides_mirrors_the_end_through_the_middle_of_a_vertical_line() {
        // Measured in Rhino 8 (#514): BothSides with vertical, start 0,0,0 and end 20,5,7 give
        // 0,0,-7 to 0,0,7, length 14.
        let mut doc = Document::default();
        run(
            &mut doc,
            &["line", "bothsides", "vertical", "0,0,0", "20,5,7"],
        );
        let (first, last) = ends_of(&doc, 0);
        assert!(curva_kernel::gap(first, [0.0, 0.0, -7.0]) < 1e-9);
        assert!(curva_kernel::gap(last, [0.0, 0.0, 7.0]) < 1e-9);
    }

    #[test]
    fn a_base_with_no_length_makes_nothing() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["line", "angled", "1,1", "1,1"]);
        assert!(doc.state().objects.is_empty());
        assert!(!processor.is_running());
    }

    #[test]
    fn no_way_is_remembered_for_the_next_line() {
        // Rhino 8 showed this in a scripted run (#514), not yet checked by hand: the line after a
        // vertical one is a plain line.
        let mut doc = Document::default();
        run(&mut doc, &["line", "vertical", "0,0,0", "0,0,5"]);
        run(&mut doc, &["line", "0,0,0", "5,0,0"]);
        let (_, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(last, [5.0, 0.0, 0.0]) < 1e-9);
    }

    /// A circle of radius 2.5 at the origin, picked beforehand: the case Rhino gets with `_SelID`.
    fn selected_circle() -> Document {
        let mut doc = Document::default();
        run(&mut doc, &["circle", "0,0,0", "2.5"]);
        let id = doc.state().objects[0].id;
        doc.select(&[id]);
        doc
    }

    #[test]
    fn normal_ends_on_the_normal_of_the_dropped_start_as_in_rhino() {
        // Measured in Rhino 8 (#514): start 5,0,0, dropped onto the circle to 2.5,0,0, and end
        // 20,5,0 give 2.5,0,0 to 20,0,0.
        let mut doc = selected_circle();
        run(&mut doc, &["line", "normal", "5,0,0", "20,5,0"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [2.5, 0.0, 0.0]) < 1e-6);
        assert!(curva_kernel::gap(last, [20.0, 0.0, 0.0]) < 1e-6);
    }

    #[test]
    fn normal_with_both_sides_has_the_dropped_start_as_its_middle_as_in_rhino() {
        // Measured in Rhino 8 (#514): the same with BothSides give -15,0,0 to 20,0,0.
        let mut doc = selected_circle();
        run(
            &mut doc,
            &["line", "bothsides", "normal", "5,0,0", "20,5,0"],
        );
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [-15.0, 0.0, 0.0]) < 1e-6);
        assert!(curva_kernel::gap(last, [20.0, 0.0, 0.0]) < 1e-6);
    }

    #[test]
    fn perpendicular_ends_across_the_curve_at_the_dropped_start_as_in_rhino() {
        // Measured in Rhino 8 (#514): start 5,0,0, dropped to 2.5,0,0, and end 20,20,0 give
        // 2.5,0,0 to 20,0,0.
        let mut doc = selected_circle();
        run(&mut doc, &["line", "perpendicular", "5,0,0", "20,20,0"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [2.5, 0.0, 0.0]) < 1e-6);
        assert!(curva_kernel::gap(last, [20.0, 0.0, 0.0]) < 1e-6);
    }

    #[test]
    fn perpendicular_with_both_sides_mirrors_through_the_middle_as_in_rhino() {
        // Measured in Rhino 8 (#514): BothSides, middle 2.5,0,0, end 20,20,0 give -15,0,0 to
        // 20,0,0.
        let mut doc = selected_circle();
        run(
            &mut doc,
            &["line", "bothsides", "perpendicular", "2.5,0,0", "20,20,0"],
        );
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [-15.0, 0.0, 0.0]) < 1e-6);
        assert!(curva_kernel::gap(last, [20.0, 0.0, 0.0]) < 1e-6);
    }

    #[test]
    fn tangent_ends_on_the_tangent_at_the_dropped_start_as_in_rhino() {
        // Measured in Rhino 8 (#514): start 5,0,0, dropped to 2.5,0,0, and end 20,20,0 give
        // 2.5,0,0 to 2.5,20,0.
        let mut doc = selected_circle();
        run(&mut doc, &["line", "tangent", "5,0,0", "20,20,0"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [2.5, 0.0, 0.0]) < 1e-6);
        assert!(curva_kernel::gap(last, [2.5, 20.0, 0.0]) < 1e-6);
    }

    #[test]
    fn tangent_with_both_sides_mirrors_through_the_middle_as_in_rhino() {
        // Measured in Rhino 8 (#514): BothSides, middle 2.5,0,0, end 20,20,0 give 2.5,-20,0 to
        // 2.5,20,0.
        let mut doc = selected_circle();
        run(
            &mut doc,
            &["line", "bothsides", "tangent", "2.5,0,0", "20,20,0"],
        );
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [2.5, -20.0, 0.0]) < 1e-6);
        assert!(curva_kernel::gap(last, [2.5, 20.0, 0.0]) < 1e-6);
    }

    #[test]
    fn normal_away_from_the_seam_turns_with_the_curve() {
        // Rhino 8 measured the rule on a circle (#514): Normal runs along the bend. Start 0,5,0
        // drops to 0,2.5,0, where the bend runs along y, and the end 5,20,0 drops onto that line at
        // 0,20,0. Not run at this point in Rhino itself.
        let mut doc = selected_circle();
        run(&mut doc, &["line", "normal", "0,5,0", "5,20,0"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [0.0, 2.5, 0.0]) < 1e-6);
        assert!(curva_kernel::gap(last, [0.0, 20.0, 0.0]) < 1e-6);
    }

    #[test]
    fn normal_on_a_straight_curve_is_perpendicular_to_it() {
        // Measured in Rhino 8 (#514) with the end in the plane: a straight curve has no bend, so
        // Normal runs across it. Start 4,3,0 drops to 4,0,0 on the line, and the end 7,9,0 lands
        // at 4,9,0.
        let mut doc = Document::default();
        run(&mut doc, &["line", "0,0,0", "10,0,0"]);
        let id = doc.state().objects[0].id;
        doc.select(&[id]);
        run(&mut doc, &["line", "normal", "4,3,0", "7,9,0"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [4.0, 0.0, 0.0]) < 1e-9);
        assert!(curva_kernel::gap(last, [4.0, 9.0, 0.0]) < 1e-9);
    }

    /// The curve given, selected beforehand: the case Rhino gets with `_SelID`.
    fn selected(curve: curva_kernel::Curve) -> Document {
        let mut doc = Document::default();
        let id = doc.add(curve);
        doc.select(&[id]);
        doc
    }

    /// A circle of radius 2.5 at the origin, in the plane of the two axes given.
    fn selected_circle_on(x: [f64; 3], y: [f64; 3]) -> Document {
        selected(curva_kernel::Curve::circle_on([0.0; 3], 2.5, x, y).unwrap())
    }

    #[test]
    fn normal_out_of_the_plane_on_a_front_circle_as_in_rhino() {
        // Measured in Rhino 8 (#514): a circle in the front plane, start 0,0,5 dropped to 0,0,2.5,
        // and end 5,5,20 give 0,0,2.5 to 0,0,20: Normal runs along the bend, down to the centre.
        let mut doc = selected_circle_on([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        run(&mut doc, &["line", "normal", "0,0,5", "5,5,20"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [0.0, 0.0, 2.5]) < 1e-6);
        assert!(curva_kernel::gap(last, [0.0, 0.0, 20.0]) < 1e-6);
    }

    #[test]
    fn perpendicular_out_of_the_plane_on_a_front_circle_as_in_rhino() {
        // Measured in Rhino 8 (#514): the same circle, start 0,0,5 and end 5,5,20 give 0,0,2.5 to
        // 0,5,20: the end lands on the normal plane of the curve at the start, out of the circle's
        // own plane.
        let mut doc = selected_circle_on([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        run(&mut doc, &["line", "perpendicular", "0,0,5", "5,5,20"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [0.0, 0.0, 2.5]) < 1e-6);
        assert!(curva_kernel::gap(last, [0.0, 5.0, 20.0]) < 1e-6);
    }

    #[test]
    fn normal_on_a_tilted_circle_as_in_rhino() {
        // Measured in Rhino 8 (#514): a circle tilted 45 degrees about x, start 0,2,2 dropped to
        // 0,1.76777,1.76777, and end 5,5,5 give 0,1.76777,1.76777 to 0,5,5.
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let mut doc = selected_circle_on([1.0, 0.0, 0.0], [0.0, s, s]);
        run(&mut doc, &["line", "normal", "0,2,2", "5,5,5"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [0.0, 2.5 * s, 2.5 * s]) < 1e-6);
        assert!(curva_kernel::gap(last, [0.0, 5.0, 5.0]) < 1e-6);
    }

    #[test]
    fn perpendicular_on_a_tilted_circle_as_in_rhino() {
        // Measured in Rhino 8 (#514): the same tilted circle, start 0,2,2 and end 5,5,5 give
        // 0,1.76777,1.76777 to 0,5,5.
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let mut doc = selected_circle_on([1.0, 0.0, 0.0], [0.0, s, s]);
        run(&mut doc, &["line", "perpendicular", "0,2,2", "5,5,5"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [0.0, 2.5 * s, 2.5 * s]) < 1e-6);
        assert!(curva_kernel::gap(last, [0.0, 5.0, 5.0]) < 1e-6);
    }

    #[test]
    fn normal_on_a_straight_line_with_the_end_off_it_as_in_rhino() {
        // Measured in Rhino 8 (#514): a line from 0,0,0 to 10,0,0, start 4,3,0 dropped to 4,0,0,
        // and end 7,9,4 give 4,0,0 to 4,9,4: a straight line has no bend, so Normal runs across it.
        let mut doc = selected(curva_kernel::Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        run(&mut doc, &["line", "normal", "4,3,0", "7,9,4"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [4.0, 0.0, 0.0]) < 1e-6);
        assert!(curva_kernel::gap(last, [4.0, 9.0, 4.0]) < 1e-6);
    }

    #[test]
    fn normal_along_a_line_up_the_normal_as_in_rhino() {
        // Measured in Rhino 8 (#514): a line from 0,0,0 to 0,0,10, start 3,0,5 dropped to 0,0,5,
        // and end 5,5,9 give 0,0,5 to 5,5,5. No construction-plane direction is needed for it.
        let mut doc = selected(curva_kernel::Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap());
        run(&mut doc, &["line", "normal", "3,0,5", "5,5,9"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [0.0, 0.0, 5.0]) < 1e-6);
        assert!(curva_kernel::gap(last, [5.0, 5.0, 5.0]) < 1e-6);
    }

    #[test]
    fn perpendicular_along_a_line_up_the_normal_as_in_rhino() {
        // Measured in Rhino 8 (#514): the same line, start 3,0,5 and end 5,5,9 give 0,0,5 to 5,5,5.
        let mut doc = selected(curva_kernel::Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap());
        run(&mut doc, &["line", "perpendicular", "3,0,5", "5,5,9"]);
        let (first, last) = ends_of(&doc, 1);
        assert!(curva_kernel::gap(first, [0.0, 0.0, 5.0]) < 1e-6);
        assert!(curva_kernel::gap(last, [5.0, 5.0, 5.0]) < 1e-6);
    }
}
