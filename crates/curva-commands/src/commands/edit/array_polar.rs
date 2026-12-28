//! `ArrayPolar`: copies objects around a centre, on the plane being drawn on. At the angle prompt,
//! as in Rhino 8 (measured, 14 December): `StepAngle` takes the angle from one item to the next
//! instead of the angle to fill; `Rotate=No` moves the copies round without turning them, by the
//! middle of the whole selection; `ZOffset` raises each item by that much more than the last.

use crate::commands::edit::support::{bounds_of, middle};
use crate::commands::{
    ask_objects, ask_point, ghost_bodies, ghosts, objects_or_selection, plane_normal, unexpected,
};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_kernel::{Curve, Point, Similarity, sub};

/// Most items in a polar array.
const MOST_ITEMS: usize = 10_000;
/// Most items previewed, so that a large array does not stall the window.
const MOST_PREVIEWED: usize = 200;
const FULL_TURN: f64 = 360.0;
const ROTATE: &str = "Rotate";
const Z_OFFSET: &str = "ZOffset";
const STEP_ANGLE: &str = "StepAngle";
/// Where `Rotate=No` and `ZOffset` are remembered in the document.
const NO_ROTATE_KEY: &str = "arraypolar.no_rotate";
const Z_OFFSET_KEY: &str = "arraypolar.zoffset";

/// The running command.
#[derive(Default)]
pub struct ArrayPolar {
    ids: Option<Vec<u64>>,
    centre: Option<Point>,
    items: Option<usize>,
    /// Whether the angle asked for is the one from each item to the next.
    by_step: bool,
    /// Whether the number that comes next is the `ZOffset`.
    offsetting: bool,
}

fn valid_items(typed: f64) -> Option<usize> {
    (typed >= 2.0 && typed.fract() == 0.0 && typed <= MOST_ITEMS as f64).then_some(typed as usize)
}

/// Whether `angle` can be filled, or stepped by.
fn valid_angle(angle: f64) -> bool {
    angle != 0.0 && angle.is_finite() && angle.abs() <= FULL_TURN
}

fn turns_objects(doc: &Document) -> bool {
    doc.remembered(NO_ROTATE_KEY).is_none_or(|v| v == 0.0)
}

fn rise_of(doc: &Document) -> f64 {
    doc.remembered_length(Z_OFFSET_KEY).unwrap_or(0.0)
}

/// The turn from one item to the next, in degrees. A full circle does not repeat its first item.
fn step_of(items: usize, fill: f64) -> f64 {
    if fill.abs() >= FULL_TURN {
        fill / items as f64
    } else {
        fill / (items - 1) as f64
    }
}

/// Where one copy goes: turned about the centre, or only moved round with `Rotate=No`, and then
/// raised.
struct Place {
    turn: Option<Similarity>,
    by: Point,
}

impl Place {
    fn curve(&self, curve: &Curve) -> Curve {
        match &self.turn {
            Some(turn) => curve.mapped(turn).translated(self.by),
            None => curve.translated(self.by),
        }
    }

    fn body(&self, body: &curva_kernel::Body) -> curva_kernel::Body {
        match &self.turn {
            Some(turn) => body.mapped(turn).translated(self.by),
            None => body.translated(self.by),
        }
    }

    /// Copies the objects `ids` to this place, and returns how many were made.
    fn copy(&self, doc: &mut Document, ids: &[u64]) -> usize {
        match &self.turn {
            Some(turn) => {
                let made = doc.copy_transformed(ids, turn);
                if self.by != [0.0; 3] {
                    doc.translate(&made, self.by);
                }
                made.len()
            }
            None => doc.copy(ids, self.by).len(),
        }
    }
}

/// The middle of the box round the objects `ids`.
fn middle_of(doc: &Document, ids: &[u64]) -> Option<Point> {
    doc.state()
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
        .filter_map(|o| bounds_of(doc, o))
        .reduce(|a, b| {
            (
                std::array::from_fn(|i| a.0[i].min(b.0[i])),
                std::array::from_fn(|i| a.1[i].max(b.1[i])),
            )
        })
        .map(middle)
}

/// The places of the copies of `ids`, `step` degrees apart about `centre`.
fn places(
    doc: &Document,
    ids: &[u64],
    centre: Point,
    items: usize,
    step: f64,
) -> impl Iterator<Item = Place> + use<> {
    let axis = plane_normal(doc);
    let rise = rise_of(doc);
    let handle = (!turns_objects(doc)).then(|| middle_of(doc, ids)).flatten();
    (1..items).map(move |item| {
        let turn = Similarity::rotation(centre, axis, (step * item as f64).to_radians());
        let up: Point = std::array::from_fn(|i| axis[i] * rise * item as f64);
        match handle {
            Some(at) => {
                let round = sub(turn.point(at), at);
                Place {
                    turn: None,
                    by: std::array::from_fn(|i| round[i] + up[i]),
                }
            }
            None => Place {
                turn: Some(turn),
                by: up,
            },
        }
    })
}

impl ArrayPolar {
    /// The angle question, to fill or to step by, with its options as they stand.
    fn ask_angle(&self, doc: &Document) -> Step {
        let key = if self.by_step {
            "prompt.arraypolar.step"
        } else {
            "prompt.arraypolar.fill"
        };
        let rotate = if turns_objects(doc) { "Yes" } else { "No" };
        let mut options = vec![ROTATE, Z_OFFSET];
        // Each value in its label, for `Name=Value` typed in one go (#1282).
        let mut option_labels = vec![
            format!("{ROTATE}={rotate}"),
            format!("{Z_OFFSET}={}", rise_of(doc)),
        ];
        if !self.by_step {
            options.insert(0, STEP_ANGLE);
            option_labels.insert(0, STEP_ANGLE.to_owned());
        }
        Step::Ask(Request {
            options,
            option_labels,
            allow_empty: true,
            ..Request::new(key, Kind::Number)
        })
    }

    /// The answer to the angle question, or to one of its options.
    fn angle(
        &mut self,
        doc: &mut Document,
        ids: &[u64],
        centre: Point,
        items: usize,
        answer: Answer,
    ) -> Step {
        if self.offsetting {
            let Answer::Number(rise) = answer else {
                return unexpected();
            };
            self.offsetting = false;
            doc.remember_length(Z_OFFSET_KEY, rise);
            return self.ask_angle(doc);
        }
        let typed = match answer {
            Answer::Option(ROTATE) => {
                let off = turns_objects(doc);
                doc.remember(NO_ROTATE_KEY, f64::from(u8::from(off)));
                return self.ask_angle(doc);
            }
            Answer::Option(STEP_ANGLE) => {
                self.by_step = true;
                return self.ask_angle(doc);
            }
            Answer::Option(Z_OFFSET) => {
                self.offsetting = true;
                return Step::Ask(Request::new("prompt.option.zoffset", Kind::Number));
            }
            Answer::Number(angle) => Some(angle),
            Answer::Empty => None,
            _ => return unexpected(),
        };
        // Enter fills the whole circle, or steps as far as that would.
        let step = match typed {
            Some(angle) if !valid_angle(angle) => {
                return Step::Failed(Message::new("error.bad_fill"));
            }
            Some(angle) if self.by_step => angle,
            Some(angle) => step_of(items, angle),
            None => step_of(items, FULL_TURN),
        };
        // Hidden objects and those on locked layers never move; the line says how many were left.
        let (kept, left) = super::support::movable(doc, ids);
        let mut made = 0;
        for place in places(doc, &kept, centre, items, step) {
            made += place.copy(doc, &kept);
        }
        if left > 0 {
            return Step::Done(Some(Message::with(
                "done.array_left",
                vec![made.to_string(), left.to_string()],
            )));
        }
        Step::Done(Some(Message::with("done.array", vec![made.to_string()])))
    }

    /// The places the preview shows, if it shows any, with the objects arrayed.
    fn previewed(
        &self,
        doc: &Document,
        live: &Live,
    ) -> Option<(&[u64], impl Iterator<Item = Place> + use<>)> {
        let (Some(ids), Some(centre), false) = (&self.ids, self.centre, self.offsetting) else {
            return None;
        };
        let (items, angle) = match self.items {
            Some(items) => (Some(items), live.number),
            None => (live.number.and_then(valid_items), None),
        };
        let items = items?;
        let step = match angle {
            Some(angle) if !valid_angle(angle) => return None,
            Some(angle) if self.by_step => angle,
            Some(angle) => step_of(items, angle),
            None => step_of(items, FULL_TURN),
        };
        let places = places(doc, ids, centre, items.min(MOST_PREVIEWED), step);
        Some((ids.as_slice(), places))
    }
}

impl Command for ArrayPolar {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(ids) = self.ids.clone() else {
            let Some(chosen) = objects_or_selection(doc, answer) else {
                return ask_objects("prompt.arraypolar.objects");
            };
            self.ids = Some(chosen);
            return ask_point("prompt.arraypolar.centre", Vec::new());
        };
        match (self.centre, self.items, answer) {
            (None, None, Some(Answer::Point(centre))) => {
                self.centre = Some(centre);
                Step::Ask(Request::new("prompt.arraypolar.items", Kind::Number))
            }
            (Some(_), None, Some(Answer::Number(typed))) => {
                let Some(items) = valid_items(typed) else {
                    return Step::Failed(Message::new("error.bad_items"));
                };
                self.items = Some(items);
                self.ask_angle(doc)
            }
            (Some(centre), Some(items), Some(answer)) => {
                self.angle(doc, &ids, centre, items, answer)
            }
            _ => unexpected(),
        }
    }

    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let Some((ids, places)) = self.previewed(doc, live) else {
            return Vec::new();
        };
        places
            .flat_map(|place| ghosts(doc, ids, |curve| place.curve(curve)))
            .collect()
    }

    fn preview_bodies(&self, doc: &Document, live: &Live) -> Vec<curva_kernel::Body> {
        let Some((ids, places)) = self.previewed(doc, live) else {
            return Vec::new();
        };
        places
            .flat_map(|place| ghost_bodies(doc, ids, |body| place.body(body)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Curve, Point};

    fn selected_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([5.0, 0.0, 0.0], [6.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    fn starts(doc: &Document) -> Vec<Point> {
        doc.state()
            .objects
            .iter()
            .map(|object| object.curve().unwrap().sample().unwrap()[0])
            .collect()
    }

    fn has(points: &[Point], wanted: Point) -> bool {
        points
            .iter()
            .any(|p| (0..3).all(|axis| (p[axis] - wanted[axis]).abs() < 1e-9))
    }

    #[test]
    fn enter_fills_a_full_circle_without_repeating_the_first() {
        let mut doc = selected_line();
        run(&mut doc, &["arraypolar", "0,0", "4", ""]);
        let found = starts(&doc);
        assert_eq!(found.len(), 4);
        assert!(has(&found, [0.0, 5.0, 0.0]));
        assert!(has(&found, [-5.0, 0.0, 0.0]));
        assert!(has(&found, [0.0, -5.0, 0.0]));
    }

    /// A wall with its door, turned four times round the origin: each turned copy of the door sits
    /// in its own turned copy of the wall, so four doors are hosted by four different walls.
    #[test]
    fn a_wall_with_its_door_turns_with_a_door_in_each_copy() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.last().unwrap().id;
        run(&mut doc, &["door", "2500,0"]);
        let door = doc.state().objects.last().unwrap().id;
        doc.select(&[wall, door]);
        run(&mut doc, &["arraypolar", "0,0", "4", ""]);
        let doors: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .filter(|object| {
                doc.opo_object(object.id)
                    .is_some_and(|opo| opo.opo_type.starts_with("door"))
            })
            .map(|object| object.id)
            .collect();
        assert_eq!(doors.len(), 4);
        let hosts: std::collections::HashSet<u64> = doors
            .iter()
            .map(|id| doc.opo_object(*id).unwrap().host.unwrap().wall)
            .collect();
        assert_eq!(hosts.len(), 4);
        assert!(hosts.contains(&wall));
    }

    #[test]
    fn a_partial_fill_reaches_its_last_angle() {
        let mut doc = selected_line();
        run(&mut doc, &["arraypolar", "0,0", "3", "90"]);
        let found = starts(&doc);
        assert_eq!(found.len(), 3);
        assert!(has(&found, [0.0, 5.0, 0.0]));
    }

    #[test]
    fn it_is_one_undo_step() {
        let mut doc = selected_line();
        run(&mut doc, &["arraypolar", "0,0", "4", "", "undo"]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn bad_counts_and_fills_make_nothing() {
        for steps in [
            ["arraypolar", "0,0", "1", ""],
            ["arraypolar", "0,0", "2.5", ""],
            ["arraypolar", "0,0", "3", "0"],
            ["arraypolar", "0,0", "3", "400"],
        ] {
            let mut doc = selected_line();
            run(&mut doc, &steps);
            assert_eq!(doc.state().objects.len(), 1, "{steps:?}");
        }
    }

    /// The figures Rhino 8 gave: `StepAngle` takes the angle between items, either way round.
    #[test]
    fn step_angle_turns_each_item_on_from_the_last() {
        for (angle, side) in [("90", 5.0), ("-90", -5.0)] {
            let mut doc = selected_line();
            run(&mut doc, &["arraypolar", "0,0", "3", "stepangle", angle]);
            let found = starts(&doc);
            assert_eq!(found.len(), 3, "{found:?}");
            assert!(has(&found, [0.0, side, 0.0]), "{found:?}");
            assert!(has(&found, [-5.0, 0.0, 0.0]), "{found:?}");
        }
    }

    #[test]
    fn rotate_and_zoffset_are_set_in_one_go() {
        // Typed as `_ArrayPolar 0,0,0 4 _Rotate=_No _ZOffset 2 360` is in Rhino 8 (#1282).
        let made = |typed: &[&str]| {
            let mut doc = Document::default();
            let id = doc.add(Curve::line([5.0, 0.0, 0.0], [7.0, 0.0, 0.0]).unwrap());
            doc.select(&[id]);
            run(&mut doc, typed);
            let objects = &doc.state().objects;
            let boxes = objects.iter().map(|o| o.shape.bounds());
            format!("{:?}", boxes.collect::<Vec<_>>())
        };
        let apart = ["arraypolar", "0,0", "4", "rotate", "zoffset", "2", "360"];
        let in_one = ["arraypolar", "0,0", "4", "_Rotate=_No", "ZOffset=2", "360"];
        assert_eq!(made(&in_one), made(&apart));
    }

    /// With `Rotate=No` the copies keep their direction, moved as far as the middle of the
    /// selection goes round; `ZOffset` raises each by that much more than the last.
    #[test]
    fn rotate_no_moves_without_turning_and_zoffset_raises_each_item() {
        let mut doc = selected_line();
        run(
            &mut doc,
            &["arraypolar", "0,0", "4", "rotate", "zoffset", "2", ""],
        );
        let found = starts(&doc);
        // The middle, (5.5, 0), goes to (0, 5.5): the start at (5, 0) goes by (-5.5, 5.5).
        assert!(has(&found, [-0.5, 5.5, 2.0]), "{found:?}");
        assert!(has(&found, [-6.0, 0.0, 4.0]), "{found:?}");
        assert!(has(&found, [-0.5, -5.5, 6.0]), "{found:?}");
    }

    #[test]
    fn the_preview_follows_a_typed_number_of_items() {
        let mut doc = selected_line();
        let mut processor = crate::Processor::default();
        for typed in ["arraypolar", "0,0"] {
            processor.submit(&mut doc, typed);
        }
        assert_eq!(processor.preview(&doc, None, "4").len(), 3);
        assert_eq!(doc.state().objects.len(), 1);
    }
}
