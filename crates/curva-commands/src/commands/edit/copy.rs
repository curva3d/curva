//! `Copy`, as in Rhino: places copies of objects at each point given, until Enter. Enter for the
//! point to copy from takes the middle of the box around them, as in Rhino 8. `InPlace` adds a
//! copy where the objects are and ends; `Vertical` places copies straight up or down from the
//! plane being drawn on. `FromLastPoint` measures the next copy from the point the last copy went
//! to; `UseLastDistance` and `UseLastDirection` keep the last copy's length and direction from that
//! origin, as measured in Rhino 8, 13 December (#849). Each copy moves its objects by where it lands
//! from the base point. Their prompts are to confirm on screen.

use crate::Message;
use crate::commands::edit::move_objects::{end, end_step, start};
use crate::commands::{Change, changed};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::{Point, sub};

const VERTICAL: &str = "Vertical";
const IN_PLACE: &str = "InPlace";
const FROM_LAST_POINT: &str = "FromLastPoint";
const USE_LAST_DISTANCE: &str = "UseLastDistance";
const USE_LAST_DIRECTION: &str = "UseLastDirection";

/// The length of a vector.
fn length(v: Point) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// `v` scaled to length `len`, or `None` when `v` has no direction.
fn along(v: Point, len: f64) -> Option<Point> {
    let n = length(v);
    (n > 1e-12).then(|| v.map(|c| c / n * len))
}

/// The dot product of two vectors.
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `a` moved by `b`.
fn plus(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The recipe.
#[derive(Default)]
pub struct CopyObjects;

impl Recipe for CopyObjects {
    const NAME: &'static str = "copy";
    const PLACES_AS_IT_GOES: bool = true;
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(VERTICAL, false),
        OptionDef::finish(IN_PLACE),
        // Read fresh each time Copy runs, as Rhino 8 does: the next Copy starts with them off.
        OptionDef::this_run(FROM_LAST_POINT, false),
        OptionDef::this_run(USE_LAST_DISTANCE, false),
        OptionDef::this_run(USE_LAST_DIRECTION, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.copy.objects").offering(&[])];
        if cx.values.is_empty() {
            return steps;
        }
        steps.push(
            StepDef::point("prompt.copy.from")
                .offering(&[IN_PLACE])
                .optional(),
        );
        let Some(from) = start(cx, 1) else {
            return steps;
        };
        // One step per copy placed, then one more, which Enter answers to end.
        let to_options = [
            VERTICAL,
            FROM_LAST_POINT,
            USE_LAST_DISTANCE,
            USE_LAST_DIRECTION,
        ];
        for _ in 2..cx.values.len() {
            steps.push(end_step(cx, "prompt.copy.to", from).offering(&to_options));
        }
        // Enter for the point to copy from does not end the copies.
        if cx.values.len() == 2 || cx.values.last() != Some(&Value::Empty) {
            steps.push(
                end_step(cx, "prompt.copy.to", from)
                    .offering(&to_options)
                    .optional(),
            );
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let mut changes: Vec<Change> = Vec::new();
        let mut guides = Vec::new();
        if let Some(from) = start(cx, 1) {
            // Where the last copy landed, and the vector it was placed along from its own origin.
            let mut last: Option<(Point, Point)> = None;
            for value in &cx.values[2..] {
                let Some(aimed) = end(cx, from, Some(value)) else {
                    continue;
                };
                // FromLastPoint measures from the point the last copy landed at, else from the base.
                let origin = match last {
                    Some((landed, _)) if cx.toggle(FROM_LAST_POINT) => landed,
                    _ => from,
                };
                // Without a last copy, or with neither option on, the copy lands where it was aimed.
                let landed = match last {
                    Some((_, along_last))
                        if cx.toggle(USE_LAST_DISTANCE) || cx.toggle(USE_LAST_DIRECTION) =>
                    {
                        let mut offset = sub(aimed, origin);
                        // UseLastDirection keeps the part of the aim along the last copy's
                        // direction, which may run back the other way.
                        if cx.toggle(USE_LAST_DIRECTION)
                            && let Some(unit) = along(along_last, 1.0)
                        {
                            offset = along(unit, dot(offset, unit)).unwrap_or([0.0; 3]);
                        }
                        // UseLastDistance gives the offset the last copy's length, keeping its
                        // direction or sign.
                        if cx.toggle(USE_LAST_DISTANCE) {
                            offset = along(offset, length(along_last)).unwrap_or([0.0; 3]);
                        }
                        plus(origin, offset)
                    }
                    _ => aimed,
                };
                // Each copy moves its objects by where it lands from the base point.
                changes.push(Change::Move(sub(landed, from)));
                guides.extend(curva_kernel::Curve::line(origin, landed).ok());
                last = Some((landed, sub(landed, origin)));
            }
        }
        if cx.mode == Some(IN_PLACE) {
            changes.push(Change::Move([0.0; 3]));
        }
        let mut made = changed(cx, ids, &changes, true, |_, _| None);
        let count = made.derived.len();
        made.guides.extend(guides);
        made.message = Some(Message::with("done.copy", vec![count.to_string()]));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Curve, Point};

    fn one_selected_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    #[test]
    fn enter_copies_from_the_middle_of_the_box_and_goes_on_placing() {
        let mut doc = one_selected_line();
        let processor = run(&mut doc, &["copy"]);
        assert!(
            processor
                .prompt()
                .unwrap()
                .starts_with("Point to copy from. Press Enter to use bounding box center")
        );
        let processor = run(&mut doc, &["copy", "", "5,0", "0,5"]);
        assert!(processor.is_running(), "Enter for the start ends nothing");
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 3);
        assert_eq!(
            *objects[1].curve().unwrap(),
            Curve::line([4.5, 0.0, 0.0], [5.5, 0.0, 0.0]).unwrap()
        );
        assert_eq!(
            *objects[2].curve().unwrap(),
            Curve::line([-0.5, 5.0, 0.0], [0.5, 5.0, 0.0]).unwrap()
        );
    }

    #[test]
    fn places_a_copy_at_each_point_and_keeps_the_original() {
        let mut doc = one_selected_line();
        run(&mut doc, &["copy", "0,0", "5,0", "0,5", ""]);
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 3);
        assert_eq!(
            *objects[0].curve().unwrap(),
            Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap()
        );
        assert_eq!(
            *objects[1].curve().unwrap(),
            Curve::line([5.0, 0.0, 0.0], [6.0, 0.0, 0.0]).unwrap()
        );
        assert_eq!(
            *objects[2].curve().unwrap(),
            Curve::line([0.0, 5.0, 0.0], [1.0, 5.0, 0.0]).unwrap()
        );
    }

    #[test]
    fn a_solid_being_copied_shows_where_the_copy_goes() {
        let mut doc = Document::default();
        let id = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.select(&[id]);
        let processor = run(&mut doc, &["copy", "0,0"]);
        let bodies = processor.preview_bodies(&doc, Some([5.0, 0.0, 0.0]), "");
        assert_eq!(bodies.len(), 1, "the copy follows the pointer");
        let (low, _) = bodies[0].bounds().unwrap();
        assert!((low[0] - 5.0).abs() < 1e-9, "{low:?}");
    }

    #[test]
    fn a_block_being_copied_shows_its_lines_and_solids() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let cube = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        let (_, instance) = doc.define_block("Chair".to_owned(), [0.0; 3], &[line, cube]);
        doc.select(&[instance]);
        let processor = run(&mut doc, &["copy", "0,0"]);
        let at = Some([5.0, 0.0, 0.0]);
        assert_eq!(processor.preview_bodies(&doc, at, "").len(), 1, "its solid");
        assert!(processor.preview(&doc, at, "").len() > 1, "its lines");
    }

    #[test]
    fn undo_removes_all_the_copies_at_once() {
        let mut doc = one_selected_line();
        let before = doc.state().clone();
        run(&mut doc, &["cp", "0,0", "5,0", "9,0", "", "undo"]);
        assert_eq!(doc.state(), &before);
    }

    #[test]
    fn in_place_adds_a_copy_where_the_objects_are() {
        let mut doc = one_selected_line();
        run(&mut doc, &["copy", "inplace"]);
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 2);
        assert_eq!(objects[0].shape, objects[1].shape);
    }

    /// Measured in Rhino 8, 13 December: FromLastPoint measures the next copy from the last copy,
    /// and the copy lands at the point aimed at.
    #[test]
    fn from_last_point_uses_the_last_copy_as_the_base() {
        let mut doc = one_selected_line();
        run(
            &mut doc,
            &["copy", "0,0", "5,0", "fromlastpoint", "0,5", ""],
        );
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 3);
        assert_eq!(
            *objects[2].curve().unwrap(),
            Curve::line([0.0, 5.0, 0.0], [1.0, 5.0, 0.0]).unwrap()
        );
    }

    /// Measured in Rhino 8, 13 December: UseLastDistance gives the next copy the last copy's
    /// length, in the direction aimed.
    #[test]
    fn use_last_distance_keeps_the_last_distance_from_the_base() {
        let mut doc = one_selected_line();
        run(
            &mut doc,
            &["copy", "0,0", "5,0", "uselastdistance", "0,3", ""],
        );
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 3);
        assert_eq!(
            *objects[2].curve().unwrap(),
            Curve::line([0.0, 5.0, 0.0], [1.0, 5.0, 0.0]).unwrap()
        );
    }

    /// Measured in Rhino 8, 13 December: UseLastDirection keeps the part of the aim along the last
    /// copy's direction, so an aim square to it lands the copy on the original.
    #[test]
    fn use_last_direction_keeps_the_last_angle_from_the_base() {
        let mut doc = one_selected_line();
        run(
            &mut doc,
            &["copy", "0,0", "5,0", "uselastdirection", "0,3", ""],
        );
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 3);
        assert_eq!(
            *objects[2].curve().unwrap(),
            Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap()
        );
    }

    fn one_selected_point() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::Point { at: [0.0; 3] });
        doc.select(&[id]);
        doc
    }

    /// Where each object sits, in the order they were made: the original, then each copy.
    fn points(doc: &Document) -> Vec<Point> {
        doc.state()
            .objects
            .iter()
            .map(|object| match object.curve() {
                Some(Curve::Point { at }) => *at,
                other => panic!("expected a point, got {other:?}"),
            })
            .collect()
    }

    /// Equal to within the six decimal places Rhino 8 shows.
    fn close(a: Point, b: Point) -> bool {
        a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    /// One row of the table: the options on, the first copy's point, the points aimed at, and where
    /// each copy lands.
    type Case = (
        &'static [&'static str],
        &'static str,
        &'static [&'static str],
        &'static [Point],
    );

    /// One point object at 0,0,0, as measured in Rhino 8 on 13 December 2026. Each case gives the
    /// options on, the first copy's point, the points aimed at, and where each copy lands.
    #[test]
    fn the_copies_land_where_rhino_8_puts_them() {
        let cases: &[Case] = &[
            (
                &[],
                "10,0,0",
                &["30,0,0", "35,7,0"],
                &[[30.0, 0.0, 0.0], [35.0, 7.0, 0.0]],
            ),
            (
                &["fromlastpoint"],
                "10,0,0",
                &["30,0,0", "35,7,0"],
                &[[30.0, 0.0, 0.0], [35.0, 7.0, 0.0]],
            ),
            (
                &["uselastdistance"],
                "10,0,0",
                &["30,0,0", "35,7,0"],
                &[[10.0, 0.0, 0.0], [9.805807, 1.961161, 0.0]],
            ),
            (
                &["uselastdirection"],
                "10,0,0",
                &["30,0,0", "35,7,0"],
                &[[30.0, 0.0, 0.0], [35.0, 0.0, 0.0]],
            ),
            (
                &["fromlastpoint", "uselastdistance"],
                "10,0,0",
                &["30,0,0", "35,7,0"],
                &[[20.0, 0.0, 0.0], [29.061831, 4.228855, 0.0]],
            ),
            (
                &["fromlastpoint", "uselastdirection"],
                "10,0,0",
                &["30,0,0", "35,7,0"],
                &[[30.0, 0.0, 0.0], [35.0, 0.0, 0.0]],
            ),
            (
                &["uselastdistance", "uselastdirection"],
                "10,0,0",
                &["30,0,0", "35,7,0"],
                &[[10.0, 0.0, 0.0], [10.0, 0.0, 0.0]],
            ),
            (
                &["fromlastpoint", "uselastdistance", "uselastdirection"],
                "10,0,0",
                &["30,0,0", "35,7,0"],
                &[[20.0, 0.0, 0.0], [30.0, 0.0, 0.0]],
            ),
            (
                &["uselastdirection"],
                "10,0,0",
                &["-20,5,0"],
                &[[-20.0, 0.0, 0.0]],
            ),
            (
                &["uselastdirection"],
                "10,0,0",
                &["0,3,0"],
                &[[0.0, 0.0, 0.0]],
            ),
            (
                &["fromlastpoint", "uselastdirection"],
                "10,0,0",
                &["5,4,0"],
                &[[5.0, 0.0, 0.0]],
            ),
            (
                &["fromlastpoint", "uselastdirection"],
                "10,0,0",
                &["30,2,0", "12,1,0"],
                &[[30.0, 0.0, 0.0], [12.0, 0.0, 0.0]],
            ),
            (
                &["uselastdistance"],
                "10,0,0",
                &["0,0,0"],
                &[[0.0, 0.0, 0.0]],
            ),
            (
                &["uselastdistance", "uselastdirection"],
                "10,0,0",
                &["-20,5,0"],
                &[[-10.0, 0.0, 0.0]],
            ),
            (
                &["uselastdirection"],
                "3,4,0",
                &["10,0,5"],
                &[[3.6, 4.8, 0.0]],
            ),
        ];
        for &(options, first, aims, lands) in cases {
            let mut doc = one_selected_point();
            let mut args = vec!["copy", "0,0", first];
            args.extend_from_slice(options);
            args.extend_from_slice(aims);
            args.push("");
            run(&mut doc, &args);
            let at = points(&doc);
            assert_eq!(
                at.len(),
                2 + lands.len(),
                "options {options:?}, aimed at {aims:?}"
            );
            for (got, want) in at[2..].iter().zip(lands) {
                assert!(
                    close(*got, *want),
                    "options {options:?}, aimed at {aims:?}: {got:?} is not {want:?}"
                );
            }
        }
    }

    /// The options are read fresh each time Copy runs, as Rhino 8 does: the next Copy starts off.
    #[test]
    fn the_options_are_not_remembered_by_the_next_copy() {
        let mut doc = Document::default();
        let id = doc.add(Curve::Point { at: [0.0; 3] });
        doc.select(&[id]);
        run(
            &mut doc,
            &["copy", "0,0", "10,0,0", "uselastdirection", "30,0,0", ""],
        );
        doc.select(&[id]);
        run(&mut doc, &["copy", "0,0", "10,0,0", "35,7,0", ""]);
        assert!(
            close(points(&doc)[4], [35.0, 7.0, 0.0]),
            "the second Copy aims as it is: {:?}",
            points(&doc)[4]
        );
    }
}
