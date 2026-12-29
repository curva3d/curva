//! `Polyline`, as in Rhino: straight segments through points, ended by Enter, or by `Close` once
//! there are three points. `Undo` takes back the last point. Each point takes typed distances and
//! angles from the one before. `Length` gives the next line segment a typed length, in the
//! direction of the point picked after it; it is off again after that segment. `Mode` (`Line` or
//! `Arc`) is how the next point is reached: an arc starts tangent to the segment before it, or to
//! the direction `Direction` gives (asked for when nothing is before it), and ends on the point.
//! `Direction` is off again after the arc it is for. `ThroughPoint` makes the next arc pass through
//! a picked point (then its end), and `Center` makes it turn about a picked centre (then its end);
//! both are from the Rhino 8 help page, not confirmed in Rhino. `Helpers` and `PersistentClose` are
//! still to come (`docs/commands/rhino-reference.md`).

use super::tangent_arc::tangent_arc;
use crate::Message;
use crate::commands::circle_through;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Curve, KernelError, Point, cross, dot, sub, unit};

const CLOSE: &str = "Close";
const LENGTH: &str = "Length";
const LINE: &str = "Line";
const ARC: &str = "Arc";
const DIRECTION: &str = "Direction";
const START: &str = "prompt.polyline.start";
const NEXT: &str = "prompt.polyline.next";
const LENGTH_PROMPT: &str = "prompt.polyline.length";
const LENGTH_DIRECTION: &str = "prompt.polyline.direction";
const TANGENT: &str = "prompt.polyline.tangent";
const THROUGH: &str = "ThroughPoint";
const CENTRE: &str = "Center";
const THROUGH_PROMPT: &str = "prompt.polyline.through";
const CENTRE_PROMPT: &str = "prompt.polyline.centre";

/// The recipe.
#[derive(Default)]
pub struct Polyline;

/// What the answers given so far ask for next, within a segment.
#[derive(Clone, Copy, Default, PartialEq)]
enum Pending {
    #[default]
    Nothing,
    /// `Length` was given: its number is awaited.
    Length,
    /// The length is given: the point after it sets the direction.
    LengthSet(f64),
    /// `Direction` was given: its point is awaited.
    Direction,
    /// `ThroughPoint` was given: the point the arc passes through is awaited.
    Through,
    /// The point the arc passes through is given: the arc's end is awaited.
    ThroughSet(Point),
    /// `Center` was given: the arc's centre is awaited.
    Centre,
    /// The centre is given: the arc's end is awaited.
    CentreSet(Point),
}

/// One piece of the path: a straight line, or an arc from `start` to `end` about `centre`, going
/// anticlockwise from `start` on the plane of `x` and `y`.
#[derive(Clone, Copy)]
enum Seg {
    Line(Point, Point),
    Arc {
        centre: Point,
        start: Point,
        end: Point,
        x: Point,
        y: Point,
    },
}

/// The path the answers so far make.
#[derive(Default)]
struct Walk {
    vertices: Vec<Point>,
    segs: Vec<Seg>,
    /// The direction the path leaves its last vertex in, when a segment leaves it.
    tangent: Option<Point>,
    /// The direction the next arc leaves in: given by `Direction`, or by the first point of an arc
    /// that has no segment before it.
    turn: Option<Point>,
    pending: Pending,
}

impl Walk {
    /// Takes the next point: the end of an arc, or the next vertex of a line. While a direction is
    /// awaited, or an arc has nothing to be tangent to, the point sets the direction instead.
    fn add(&mut self, p: Point, arc: bool, normal: Point) {
        let Some(&last) = self.vertices.last() else {
            self.vertices.push(p);
            return;
        };
        match std::mem::take(&mut self.pending) {
            Pending::LengthSet(n) => {
                let end = unit(sub(p, last))
                    .map_or(p, |dir| std::array::from_fn(|i| last[i] + dir[i] * n));
                self.line_to(end, last);
                return;
            }
            Pending::Direction if arc => {
                self.turn = unit(sub(p, last));
                return;
            }
            Pending::Through => {
                self.pending = Pending::ThroughSet(p);
                return;
            }
            Pending::ThroughSet(through) => {
                self.through_to(p, last, through);
                return;
            }
            Pending::Centre => {
                self.pending = Pending::CentreSet(p);
                return;
            }
            Pending::CentreSet(centre) => {
                self.centre_to(p, last, centre, normal);
                return;
            }
            _ => {}
        }
        if arc && self.tangent.is_none() && self.turn.is_none() {
            self.turn = unit(sub(p, last));
            return;
        }
        match self.turn.take().or(self.tangent) {
            Some(tangent) if arc => self.arc_to(p, last, tangent, normal),
            _ => self.line_to(p, last),
        }
    }

    /// Adds an arc from `start` to `end` about `centre`, turning anticlockwise about `turning`
    /// from `start` (so the arc is in the plane of `x` and the turning direction).
    fn push_arc(&mut self, centre: Point, start: Point, end: Point, x: Point, turning: Point) {
        let y = cross(turning, x);
        self.segs.push(Seg::Arc {
            centre,
            start,
            end,
            x,
            y,
        });
        self.vertices.push(end);
        self.tangent = unit(cross(turning, sub(end, centre)));
    }

    /// `ThroughPoint`: the arc from `last` through `through` to `p`, on the plane of the three
    /// points. A straight line when they lie in a line.
    fn through_to(&mut self, p: Point, last: Point, through: Point) {
        let turning = unit(cross(sub(through, last), sub(p, last)));
        let Some(turning) = turning else {
            self.line_to(p, last);
            return;
        };
        // The plane of the three points, from the first chord and the turning normal.
        let Some(u) = unit(sub(through, last)) else {
            self.line_to(p, last);
            return;
        };
        let plane = [u, cross(turning, u)];
        let centre = circle_through(last, through, p, plane).map(|(c, _)| c);
        let Some((centre, x)) = centre.and_then(|c| unit(sub(last, c)).map(|x| (c, x))) else {
            self.line_to(p, last);
            return;
        };
        // The three points run anticlockwise about `turning`, so the arc from `last` meets `through`
        // before `p`.
        self.push_arc(centre, last, p, x, turning);
    }

    /// `Center`: the arc from `last` about `centre` to the point `p` in its direction, the shorter
    /// way round from `last`, the way the pointer turns; the end is set on the radius through `last`.
    fn centre_to(&mut self, p: Point, last: Point, centre: Point, normal: Point) {
        let radius = dot(sub(last, centre), sub(last, centre)).sqrt();
        let (Some(x), Some(toward)) = (unit(sub(last, centre)), unit(sub(p, centre))) else {
            self.line_to(p, last);
            return;
        };
        let end: Point = std::array::from_fn(|i| centre[i] + toward[i] * radius);
        // Arcs turn anticlockwise about their turning direction: flip it when the pointer turns
        // the other way, so the shorter sweep from `last` is the one taken.
        let turning = if dot(cross(x, toward), normal) < 0.0 {
            std::array::from_fn(|i| -normal[i])
        } else {
            normal
        };
        self.push_arc(centre, last, end, x, turning);
    }

    fn line_to(&mut self, p: Point, last: Point) {
        self.segs.push(Seg::Line(last, p));
        self.vertices.push(p);
        self.tangent = unit(sub(p, last));
    }

    /// The arc from `last`, leaving it along `tangent`, to `p`; a straight line when `p` lies on
    /// that tangent.
    fn arc_to(&mut self, p: Point, last: Point, tangent: Point, normal: Point) {
        let Some(arc) = tangent_arc(last, p, tangent, normal) else {
            self.line_to(p, last);
            return;
        };
        self.segs.push(Seg::Arc {
            centre: arc.centre,
            start: last,
            end: p,
            x: arc.x,
            y: arc.y,
        });
        self.vertices.push(p);
        self.tangent = Some(arc.end_tangent);
    }

    /// Whether the next point is the direction of an arc rather than a vertex.
    fn wants_direction(&self, arc: bool) -> bool {
        arc && !self.vertices.is_empty()
            && (self.pending == Pending::Direction
                || (self.tangent.is_none() && self.turn.is_none()))
    }
}

/// The path the answers make, read in order: each point is an arc when its mode is `Arc`.
fn walk(cx: &Context<'_>) -> Walk {
    let plane = cx.plane();
    let normal = unit(cross(plane[0], plane[1])).unwrap_or([0.0, 0.0, 1.0]);
    let mut walk = Walk::default();
    for (i, value) in cx.values.iter().enumerate() {
        match value {
            Value::Word(LENGTH) if !walk.vertices.is_empty() => walk.pending = Pending::Length,
            Value::Word(DIRECTION) if !walk.vertices.is_empty() => {
                walk.pending = Pending::Direction;
            }
            Value::Word(THROUGH) if !walk.vertices.is_empty() => {
                walk.pending = Pending::Through;
            }
            Value::Word(CENTRE) if !walk.vertices.is_empty() => {
                walk.pending = Pending::Centre;
            }
            Value::Number(n) if walk.pending == Pending::Length => {
                walk.pending = Pending::LengthSet(*n);
            }
            Value::Point(p) => walk.add(*p, cx.mode_at(i) == Some(ARC), normal),
            _ => {}
        }
    }
    walk
}

/// Whether the last point given is back on the first, after at least two others: then the
/// polyline closes and the command ends, as in Rhino.
fn closes_on_start(points: &[curva_kernel::Point]) -> bool {
    points.len() >= 4 && curva_kernel::gap(points[0], points[points.len() - 1]) < 1e-9
}

/// The curve of one segment.
fn part_of(seg: &Seg) -> Result<Curve, KernelError> {
    match *seg {
        Seg::Line(a, b) => Curve::line(a, b),
        Seg::Arc {
            centre,
            start,
            end,
            x,
            y,
        } => Curve::arc(centre, start, end, x, y),
    }
}

/// The curve of a path with arcs in it: its segments joined end to end, with the closing line
/// when it is closed and not already back on its start.
fn path_of(walk: &Walk, closed: bool) -> Result<Curve, KernelError> {
    let mut parts = walk
        .segs
        .iter()
        .map(part_of)
        .collect::<Result<Vec<_>, _>>()?;
    let ends = (walk.vertices.first(), walk.vertices.last());
    if let (true, (Some(&first), Some(&last))) = (closed && !closes_on_start(&walk.vertices), ends)
    {
        parts.push(Curve::line(last, first)?);
    }
    match parts.len() {
        1 => Ok(parts.remove(0)),
        _ => Curve::compound(parts),
    }
}

/// The step for a point an arc asks for: the arc's through point or centre, then its end.
fn arc_point_step(pending: Pending, last: Option<Point>) -> StepDef {
    let prompt = match pending {
        Pending::Through => THROUGH_PROMPT,
        Pending::Centre => CENTRE_PROMPT,
        _ => NEXT,
    };
    let mut step = StepDef::point(prompt);
    if let Some(last) = last {
        step = step.from(last);
    }
    step
}

impl Recipe for Polyline {
    const NAME: &'static str = "polyline";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::finish(CLOSE),
        OptionDef::undo(),
        OptionDef::act(LENGTH),
        OptionDef::mode(LINE),
        OptionDef::mode(ARC),
        OptionDef::act(DIRECTION),
        OptionDef::act(THROUGH),
        OptionDef::act(CENTRE),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // One step for each answer given, as asked: a number for a length, else a point.
        let mut steps: Vec<StepDef> = cx
            .values
            .iter()
            .enumerate()
            .map(|(i, value)| match value {
                Value::Number(_) => StepDef::number(LENGTH_PROMPT),
                _ => StepDef::point(if i == 0 { START } else { NEXT }),
            })
            .collect();
        // Enter has ended the run, or the last point closed it: nothing more is asked.
        let walk = walk(cx);
        if cx.values.last() == Some(&Value::Empty) || closes_on_start(&walk.vertices) {
            return steps;
        }
        let last = walk.vertices.last().copied();
        let arc = cx.mode == Some(ARC);
        let count = walk.vertices.len();
        let step = match walk.pending {
            Pending::Length => StepDef::number(LENGTH_PROMPT),
            Pending::LengthSet(_) => {
                let mut step = StepDef::point(LENGTH_DIRECTION);
                if let Some(last) = last {
                    step = step.from(last);
                }
                step
            }
            Pending::Through | Pending::Centre | Pending::ThroughSet(_) | Pending::CentreSet(_) => {
                arc_point_step(walk.pending, last)
            }
            Pending::Nothing | Pending::Direction => {
                let mut offered = Vec::new();
                if count > 0 {
                    offered.extend([LINE, ARC, "Undo"]);
                    if count >= 3 {
                        offered.push(CLOSE);
                    }
                    if arc {
                        if walk.pending != Pending::Direction {
                            offered.push(DIRECTION);
                        }
                        if walk.pending == Pending::Nothing {
                            offered.extend([THROUGH, CENTRE]);
                        }
                    } else {
                        offered.push(LENGTH);
                    }
                }
                let prompt = if walk.wants_direction(arc) {
                    TANGENT
                } else if count == 0 {
                    START
                } else {
                    NEXT
                };
                let mut step = StepDef::point(prompt).offering(&offered);
                if let Some(last) = last {
                    step = step.from(last);
                }
                if count >= 2 {
                    step = step.optional();
                }
                step
            }
        };
        steps.push(step);
        steps
    }

    /// Ends only with enough points: the command stays open and asks again otherwise.
    fn finish_check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if cx.values.iter().filter_map(Value::point).count() < 2 {
            return Err(Message::new("error.polyline_two_points"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let walk = walk(cx);
        let arcs = walk.segs.iter().any(|seg| matches!(seg, Seg::Arc { .. }));
        let closes = closes_on_start(&walk.vertices);
        let closed = cx.mode == Some(CLOSE) || closes;
        let mut points = walk.vertices.clone();
        if closes && !arcs {
            points.pop();
        }
        if points.len() < 2 {
            return Ok(Made::default());
        }
        let count = if closes && arcs {
            points.len() - 1
        } else {
            points.len()
        };
        let curve = if arcs {
            path_of(&walk, closed)
        } else {
            Curve::polyline(points, closed)
        }
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        Ok(Made {
            add: vec![Shape::Curve(curve)],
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

    #[test]
    fn an_arc_starts_tangent_to_the_line_before_it() {
        // From 10,0 heading along +x, a half circle of radius 5 round 10,5 ends at 10,10.
        let mut doc = Document::default();
        run(&mut doc, &["polyline", "0,0", "10,0", "arc", "10,10", ""]);
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!(
            (length - (10.0 + 5.0 * std::f64::consts::PI)).abs() < 1e-6,
            "{length}"
        );
    }

    #[test]
    fn direction_gives_the_tangent_of_the_first_arc() {
        // From 0,0 heading along +x to 10,10: a quarter circle of radius 10 about 0,10.
        let mut doc = Document::default();
        run(
            &mut doc,
            &["polyline", "0,0", "arc", "direction", "10,0", "10,10", ""],
        );
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!(
            (length - 5.0 * std::f64::consts::PI).abs() < 1e-6,
            "{length}"
        );
    }

    #[test]
    fn a_first_arc_without_a_direction_asks_for_one() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["polyline", "0,0", "arc", "10,10"]);
        assert!(processor.is_running());
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn line_after_an_arc_goes_straight_on_from_its_end() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "polyline", "0,0", "10,0", "arc", "10,10", "line", "10,20", "",
            ],
        );
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!(
            (length - (20.0 + 5.0 * std::f64::consts::PI)).abs() < 1e-6,
            "{length}"
        );
    }

    #[test]
    fn an_arc_after_an_arc_leaves_along_the_tangent_the_first_one_ends_with() {
        // The first arc ends at 10,10 heading along -x; the second, from there, is a quarter
        // circle of radius 10 about 10,20 to 0,20.
        let mut doc = Document::default();
        run(
            &mut doc,
            &["polyline", "0,0", "10,0", "arc", "10,10", "0,20", ""],
        );
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!(
            (length - (10.0 + 10.0 * std::f64::consts::PI)).abs() < 1e-6,
            "{length}"
        );
    }
}

#[cfg(test)]
mod finish_tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn one_point_then_enter_stays_open_with_the_reason() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["polyline", "0,0", ""]);
        assert!(processor.prompt().unwrap().contains("two points"));
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn enter_with_no_point_ends_with_one_line() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["polyline", ""]);
        assert!(processor.prompt().is_none());
        assert!(processor.log().last().is_some());
        assert!(doc.state().objects.is_empty());
    }
}

#[cfg(test)]
mod through_and_centre_tests {
    use crate::commands::run;
    use curva_document::Document;

    fn length(doc: &Document) -> f64 {
        doc.state().objects[0].curve().unwrap().length().unwrap()
    }

    #[test]
    fn through_point_arc_passes_its_through_point_to_the_end() {
        // (0,0) through (5,5) to (10,0): the lower half of a circle of radius 5 about (5,0).
        let mut doc = Document::default();
        run(
            &mut doc,
            &["polyline", "0,0", "arc", "throughpoint", "5,5", "10,0", ""],
        );
        assert!((length(&doc) - 5.0 * std::f64::consts::PI).abs() < 1e-6);
    }

    #[test]
    fn centre_arc_turns_from_the_last_point_about_the_centre() {
        // From (0,0) about (0,5) to (5,5): a quarter turn of radius 5, anticlockwise.
        let mut doc = Document::default();
        run(
            &mut doc,
            &["polyline", "0,0", "arc", "center", "0,5", "5,5", ""],
        );
        assert!((length(&doc) - 5.0 * std::f64::consts::FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn centre_arc_takes_the_shorter_way_the_pointer_turns() {
        // From (0,0) about (0,5) to (-5,5): the pointer turns clockwise, a quarter turn.
        let mut doc = Document::default();
        run(
            &mut doc,
            &["polyline", "0,0", "arc", "center", "0,5", "-5,5", ""],
        );
        assert!((length(&doc) - 5.0 * std::f64::consts::FRAC_PI_2).abs() < 1e-6);
    }
}
