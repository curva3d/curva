//! `SectionAddJog` and `SectionRemoveJog`: a jog is a step across a section line. The line turns
//! square, runs across by the step, and turns back to its own direction, so the cut carries on
//! parallel to the first piece. The rest of the line moves across with the step, so its far end
//! moves too; removing the jog moves it back. A jog is made between two corners of the line, and
//! a line made with its arrows stored as objects cannot take one.

use crate::Message;
use crate::commands::arguments::{objects, point};
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::{Curve, Point};

const LINE: &str = "prompt.sectionjog.line";
const AT: &str = "prompt.sectionjog.at";
const STEP: &str = "prompt.sectionjog.step";
const REMOVE_LINE: &str = "prompt.sectionremovejog.line";
const REMOVE_AT: &str = "prompt.sectionremovejog.at";
const ADDED: &str = "done.sectionaddjog";
const REMOVED: &str = "done.sectionremovejog";

/// How nearly two plan directions must agree to count as the same, as a cosine of their angle.
const SAME_DIRECTION: f64 = 1e-6;

/// `SectionAddJog`: pick a section line, then the point where the jog starts on it, then the point
/// across the line that the jog steps to.
#[derive(Default)]
pub struct SectionAddJog;

impl Recipe for SectionAddJog {
    const NAME: &'static str = "SectionAddJog";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects(LINE).one().curves(),
            StepDef::point(AT),
            StepDef::point(STEP),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&line) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let (Some(at), Some(to)) = (point(cx, 1), point(cx, 2)) else {
            return Ok(Made::default());
        };
        let points = line_points(cx, line)?;
        let tol = 1.0 / cx.doc.state().unit.millimetres();
        replaced(line, add_jog(&points, at, to, tol)?, ADDED)
    }
}

/// `SectionRemoveJog`: pick a section line, then a point on the jog to remove.
#[derive(Default)]
pub struct SectionRemoveJog;

impl Recipe for SectionRemoveJog {
    const NAME: &'static str = "SectionRemoveJog";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects(REMOVE_LINE).one().curves(),
            StepDef::point(REMOVE_AT),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&line) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let Some(near) = point(cx, 1) else {
            return Ok(Made::default());
        };
        let points = line_points(cx, line)?;
        let tol = 1.0 / cx.doc.state().unit.millimetres();
        replaced(line, remove_jog(&points, near, tol)?, REMOVED)
    }
}

/// The points of a section line, in plan. A line that is not a section line, or whose arrows are
/// stored as objects, cannot take a jog.
fn line_points(cx: &Context<'_>, line: u64) -> Result<Vec<Point>, Message> {
    let not_line = || Message::new("error.sectionjog.not_line");
    let record = cx.doc.section_line(line).ok_or_else(not_line)?;
    if record.arrows_stored {
        return Err(Message::new("error.sectionjog.invalid"));
    }
    let curve = cx
        .doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == line)
        .and_then(|o| o.shape.curve())
        .ok_or_else(not_line)?;
    let points = match curve {
        Curve::Polyline {
            points,
            closed: false,
        } => points.clone(),
        Curve::Line { start, end } => vec![*start, *end],
        _ => return Err(not_line()),
    };
    if points.len() < 2 {
        return Err(Message::new("error.sectionjog.invalid"));
    }
    Ok(points)
}

/// The line with its new points, as one undo step.
fn replaced(line: u64, points: Vec<Point>, done: &'static str) -> Result<Made, Message> {
    let curve =
        Curve::polyline(points, false).map_err(|_| Message::new("error.sectionjog.invalid"))?;
    Ok(Made {
        replace: vec![(line, Shape::Curve(curve))],
        message: Some(Message::new(done)),
        ..Made::default()
    })
}

/// The line with a jog starting at `at` on it and stepping across to `to`'s side. The first piece
/// keeps its place; the rest moves across by the step.
fn add_jog(points: &[Point], at: Point, to: Point, tol: f64) -> Result<Vec<Point>, Message> {
    let corner = || Message::new("error.sectionjog.corner");
    let (i, on, _) = nearest(points, at).ok_or_else(|| Message::new("error.sectionjog.invalid"))?;
    let (a, b) = (points[i], points[i + 1]);
    if length(plan(on, a)) < tol || length(plan(on, b)) < tol {
        return Err(corner());
    }
    let normal = across(unit(plan(a, b)));
    let step = dot(plan(on, to), normal);
    if step.abs() < tol {
        return Err(Message::new("error.sectionjog.short"));
    }
    let shift = [normal[0] * step, normal[1] * step];
    let mut out: Vec<Point> = points[..=i].to_vec();
    out.push(on);
    out.push(moved(on, shift));
    out.extend(points[i + 1..].iter().map(|p| moved(*p, shift)));
    Ok(out)
}

/// The line with the jog nearest `near` taken out: the step is cut and the rest moves back.
fn remove_jog(points: &[Point], near: Point, tol: f64) -> Result<Vec<Point>, Message> {
    let n = points.len();
    // (distance of the step from `near`, index of the step's first point, across the line)
    let mut best: Option<(f64, usize, [f64; 2])> = None;
    if n >= 4 {
        for k in 1..=n - 3 {
            let before = plan(points[k - 1], points[k]);
            let step = plan(points[k], points[k + 1]);
            let after = plan(points[k + 1], points[k + 2]);
            if length(before) < tol || length(step) < tol || length(after) < tol {
                continue;
            }
            let along = unit(before);
            // A jog's step is square to the piece before it, and the piece after runs the same way.
            if dot(unit(step), along).abs() > SAME_DIRECTION {
                continue;
            }
            if dot(unit(after), along) < 1.0 - SAME_DIRECTION {
                continue;
            }
            let d = distance_to_segment(points[k], points[k + 1], near);
            if best.is_none_or(|(b, _, _)| d < b) {
                best = Some((d, k, across(along)));
            }
        }
    }
    let Some((_, k, normal)) = best else {
        return Err(Message::new("error.sectionjog.none"));
    };
    let step = dot(plan(points[k], points[k + 1]), normal);
    let shift = [-normal[0] * step, -normal[1] * step];
    let mut out: Vec<Point> = points[..k].to_vec();
    out.extend(points[k + 2..].iter().map(|p| moved(*p, shift)));
    Ok(out)
}

/// The segment of the line nearest `at` in plan: its first point's index, the point on it nearest
/// `at`, and how far along it that point is (0 to 1).
fn nearest(points: &[Point], at: Point) -> Option<(usize, Point, f64)> {
    let mut best: Option<(f64, usize, Point, f64)> = None;
    for i in 0..points.len() - 1 {
        let (a, b) = (points[i], points[i + 1]);
        let v = plan(a, b);
        let len2 = v[0] * v[0] + v[1] * v[1];
        if len2 <= 0.0 {
            continue;
        }
        let t = (((at[0] - a[0]) * v[0] + (at[1] - a[1]) * v[1]) / len2).clamp(0.0, 1.0);
        let on = [a[0] + t * v[0], a[1] + t * v[1], a[2] + t * (b[2] - a[2])];
        let d = length(plan(on, at));
        if best.is_none_or(|(bd, ..)| d < bd) {
            best = Some((d, i, on, t));
        }
    }
    best.map(|(_, i, on, t)| (i, on, t))
}

/// The plan distance from `p` to the segment from `a` to `b`.
fn distance_to_segment(a: Point, b: Point, p: Point) -> f64 {
    let v = plan(a, b);
    let len2 = v[0] * v[0] + v[1] * v[1];
    let t = if len2 <= 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * v[0] + (p[1] - a[1]) * v[1]) / len2).clamp(0.0, 1.0)
    };
    length(plan([a[0] + t * v[0], a[1] + t * v[1], 0.0], p))
}

/// The plan vector from `a` to `b`.
fn plan(a: Point, b: Point) -> [f64; 2] {
    [b[0] - a[0], b[1] - a[1]]
}

fn length(v: [f64; 2]) -> f64 {
    v[0].hypot(v[1])
}

fn unit(v: [f64; 2]) -> [f64; 2] {
    let l = length(v);
    [v[0] / l, v[1] / l]
}

/// The direction a quarter turn anticlockwise from `v`.
fn across(v: [f64; 2]) -> [f64; 2] {
    [-v[1], v[0]]
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// `p` moved by `v` in plan, keeping its height.
fn moved(p: Point, v: [f64; 2]) -> Point {
    [p[0] + v[0], p[1] + v[1], p[2]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Processor;
    use curva_document::Document;

    const TOL: f64 = 1.0;

    fn line(points: &[(f64, f64)]) -> Vec<Point> {
        points.iter().map(|&(x, y)| [x, y, 0.0]).collect()
    }

    #[test]
    fn a_jog_steps_across_and_carries_the_rest_of_the_line_on_parallel() {
        let out = add_jog(
            &line(&[(0.0, 0.0), (10000.0, 0.0)]),
            [4000.0, 0.0, 0.0],
            [4000.0, 800.0, 0.0],
            TOL,
        )
        .expect("a jog");
        assert_eq!(
            out,
            line(&[(0.0, 0.0), (4000.0, 0.0), (4000.0, 800.0), (10000.0, 800.0)])
        );
    }

    #[test]
    fn removing_the_jog_brings_the_line_back_to_its_own_path() {
        let jogged = line(&[(0.0, 0.0), (4000.0, 0.0), (4000.0, 800.0), (10000.0, 800.0)]);
        let out = remove_jog(&jogged, [4000.0, 400.0, 0.0], TOL).expect("a jog to remove");
        assert_eq!(out, line(&[(0.0, 0.0), (10000.0, 0.0)]));
    }

    #[test]
    fn a_jog_is_refused_at_a_corner_and_for_a_step_too_short_to_see() {
        let bent = line(&[(0.0, 0.0), (4000.0, 0.0), (4000.0, 4000.0)]);
        assert!(add_jog(&bent, [4000.0, 0.0, 0.0], [5000.0, 0.0, 0.0], TOL).is_err());
        let straight = line(&[(0.0, 0.0), (10000.0, 0.0)]);
        assert!(add_jog(&straight, [4000.0, 0.0, 0.0], [4000.0, 0.5, 0.0], TOL).is_err());
    }

    #[test]
    fn removing_refuses_a_line_with_no_jog() {
        let straight = line(&[(0.0, 0.0), (10000.0, 0.0)]);
        assert!(remove_jog(&straight, [4000.0, 0.0, 0.0], TOL).is_err());
    }

    /// A section line from 0,0 to 5 m, made the way the command makes one.
    fn section(doc: &mut Document) -> u64 {
        let mut processor = Processor::default();
        processor.submit(doc, "SectionLine");
        for text in ["0,0", "5000,0", "", "0,-2000"] {
            processor.submit(doc, text);
        }
        doc.state().section_lines[0].object
    }

    fn points_of(doc: &Document, id: u64) -> Vec<Point> {
        match doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
        {
            Some(Curve::Polyline { points, .. }) => points.clone(),
            other => panic!("not a polyline: {other:?}"),
        }
    }

    #[test]
    fn the_commands_add_a_jog_to_a_section_line_and_remove_it_again() {
        let mut doc = Document::default();
        let id = section(&mut doc);
        let mut add = Processor::default();
        add.submit(&mut doc, "SectionAddJog");
        doc.select(&[id]);
        add.submit(&mut doc, "");
        add.submit(&mut doc, "2500,0");
        add.submit(&mut doc, "2500,800");
        assert_eq!(points_of(&doc, id).len(), 4, "the jog adds two corners");
        let mut remove = Processor::default();
        remove.submit(&mut doc, "SectionRemoveJog");
        doc.select(&[id]);
        remove.submit(&mut doc, "");
        remove.submit(&mut doc, "2500,400");
        assert_eq!(points_of(&doc, id).len(), 2, "the jog is taken out again");
        assert!(doc.undo(), "removing is one undo step");
        assert_eq!(points_of(&doc, id).len(), 4, "undo brings the jog back");
    }
}
