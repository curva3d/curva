//! `Polyline`, as in Rhino: straight segments through points, ended by Enter, or by `Close` once
//! there are three points. `Undo` takes back the last point. Each point takes typed distances and
//! angles from the one before. `Length` gives the next segment a typed length, in the direction of
//! the point picked after it; it is off again after that segment. Rhino's arc segments (`Mode`),
//! `Direction` (a tangent to the arc's first end, so it belongs with arcs), `Helpers` and
//! `PersistentClose` are still to come (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Curve, Point, sub, unit};

const CLOSE: &str = "Close";
const LENGTH: &str = "Length";

/// The recipe.
#[derive(Default)]
pub struct Polyline;

/// Whether the last point given is back on the first, after at least two others: then the
/// polyline closes and the command ends, as in Rhino.
fn closes_on_start(points: &[curva_kernel::Point]) -> bool {
    points.len() >= 4 && curva_kernel::gap(points[0], points[points.len() - 1]) < 1e-9
}

/// The vertices the answers make, and whether a `Length` segment is part way: its length is
/// awaited (`length` `None`) or given, with its direction point still to come.
struct Answers {
    vertices: Vec<Point>,
    awaiting: bool,
    length: Option<f64>,
}

/// The vertices the answers make. `Length` is answered with a length and then a point, which
/// sets the next vertex the length along the direction to that point; it needs a vertex before it.
fn answers(values: &[Value]) -> Answers {
    let mut made = Answers {
        vertices: Vec::new(),
        awaiting: false,
        length: None,
    };
    for value in values {
        match value {
            Value::Word(LENGTH) if !made.vertices.is_empty() => {
                made.awaiting = true;
                made.length = None;
            }
            Value::Number(n) if made.awaiting => made.length = Some(*n),
            Value::Point(p) => {
                let segment = match (made.awaiting, made.length, made.vertices.last()) {
                    (true, Some(n), Some(last)) => unit(sub(*p, *last))
                        .map(|dir| std::array::from_fn(|i| last[i] + dir[i] * n)),
                    _ => None,
                };
                let was_awaiting = made.awaiting;
                made.awaiting = false;
                made.length = None;
                match segment {
                    Some(vertex) => made.vertices.push(vertex),
                    None if !was_awaiting => made.vertices.push(*p),
                    None => {}
                }
            }
            _ => {}
        }
    }
    made
}

impl Recipe for Polyline {
    const NAME: &'static str = "polyline";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::finish(CLOSE),
        OptionDef::undo(),
        OptionDef::act(LENGTH),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let made = answers(cx.values);
        // One step for each answer given, as asked: a number for a length, else a point.
        let mut steps: Vec<StepDef> = cx
            .values
            .iter()
            .enumerate()
            .map(|(i, value)| match value {
                Value::Number(_) => StepDef::number("prompt.polyline.length"),
                _ => StepDef::point(if i == 0 {
                    "prompt.polyline.start"
                } else {
                    "prompt.polyline.next"
                }),
            })
            .collect();
        // Enter has finished the command: nothing more is asked.
        if cx.values.last() == Some(&Value::Empty) {
            return steps;
        }
        if made.awaiting && made.length.is_none() {
            steps.push(StepDef::number("prompt.polyline.length"));
            return steps;
        }
        if made.awaiting {
            let last = made.vertices.last().copied().unwrap_or_default();
            steps.push(StepDef::point("prompt.polyline.direction").from(last));
            return steps;
        }
        // A point back on the start closes it: nothing more is asked.
        if closes_on_start(&made.vertices) {
            return steps;
        }
        let count = made.vertices.len();
        let offered: &[&'static str] = match count {
            0 => &[],
            1 | 2 => &[LENGTH, "Undo"],
            _ => &[LENGTH, CLOSE, "Undo"],
        };
        let mut next = StepDef::point(if count == 0 {
            "prompt.polyline.start"
        } else {
            "prompt.polyline.next"
        })
        .offering(offered);
        if let Some(last) = made.vertices.last() {
            next = next.from(*last);
        }
        if count >= 2 {
            next = next.optional();
        }
        steps.push(next);
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut points = answers(cx.values).vertices;
        let closed = cx.mode == Some(CLOSE) || closes_on_start(&points);
        if closes_on_start(&points) {
            points.pop();
        }
        if points.len() < 2 {
            return Ok(Made::default());
        }
        let count = points.len();
        let polyline = Curve::polyline(points, closed)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        Ok(Made {
            add: vec![Shape::Curve(polyline)],
            message: Some(Message::with("done.polyline", vec![count.to_string()])),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn length_gives_the_next_segment_its_length_in_the_direction_picked() {
        // From 0,0 a segment of length 5 towards 30,40 (direction 3,4): one segment of length 5.
        let mut doc = Document::default();
        run(&mut doc, &["polyline", "0,0", "length", "5", "30,40", ""]);
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - 5.0).abs() < 1e-9);
    }

    #[test]
    fn length_is_off_again_after_its_segment() {
        // The point 10,0 after the length segment is a plain point: 5, then from 3,4 to 10,0.
        let mut doc = Document::default();
        run(
            &mut doc,
            &["polyline", "0,0", "length", "5", "30,40", "10,0", ""],
        );
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - (5.0 + 65f64.sqrt())).abs() < 1e-9, "{length}");
    }

    #[test]
    fn the_points_given_are_offered_to_snap_to_so_it_can_close_on_its_start() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["polyline", "0,0", "10,0", "10,10"]);
        let preview = &processor.current_request().unwrap().preview;
        assert_eq!(preview.first(), Some(&[0.0, 0.0, 0.0]));
        assert_eq!(preview.last(), Some(&[10.0, 10.0, 0.0]));
    }

    #[test]
    fn the_start_point_picked_again_closes_it_and_ends_the_command() {
        let mut doc = Document::default();
        let processor = run(
            &mut doc,
            &["polyline", "0,0,0", "10,0,0", "10,10,0", "0,0,0"],
        );
        assert!(!processor.is_running());
        let curve = doc.state().objects[0].curve().unwrap();
        assert!(curve.is_closed().unwrap());
        assert!((curve.length().unwrap() - 34.142_135_6).abs() < 1e-6);
    }

    #[test]
    fn enter_finishes_an_open_polyline() {
        let mut doc = Document::default();
        run(&mut doc, &["polyline", "0,0", "10,0", "10,10", ""]);
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - 20.0).abs() < 1e-9);
    }

    #[test]
    fn close_adds_the_last_segment() {
        let mut doc = Document::default();
        run(&mut doc, &["pl", "0,0", "10,0", "10,10", "0,10", "close"]);
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - 40.0).abs() < 1e-9);
    }

    #[test]
    fn enter_needs_two_points_first() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["pl", "0,0", ""]);
        assert!(processor.is_running());
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn undo_takes_back_the_last_point_and_distances_can_be_typed() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["pl", "0,0", "50,50", "undo", "10<0", "10<90", ""],
        );
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - 20.0).abs() < 1e-9, "{length}");
    }
}
