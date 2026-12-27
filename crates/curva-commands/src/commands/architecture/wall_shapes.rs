//! `WallRectangle` and `WallFromCurves` (spec `docs/specs/opo-walls-and-doors.md` §3, after
//! VisualARQ's): four joined walls from two corners, and a wall along each picked line or
//! polyline. Both take `Wall`'s `Height`, `Alignment` and `Flip`, and their previews are the real
//! walls.

use super::wall::{
    ALIGNMENT, BASE_OFFSET, FLIP, HEIGHT, OFFSET, THICKNESS, TO_ABOVE, TYPE, type_names,
    walls_made, with_above,
};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::wall_types::DEFAULT_NAME;
use curva_architecture::walls::Alignment;
use curva_kernel::{Curve, Point};

const DELETE_INPUT: &str = "DeleteInput";

fn alignments() -> Vec<String> {
    Alignment::ALL.iter().map(|a| a.name().to_owned()).collect()
}

/// `WallRectangle`: two opposite corners, in plan at the first corner's height. The walls run
/// counter-clockwise, so the build-up's left side is inside.
#[derive(Default)]
pub struct WallRectangle;

impl Recipe for WallRectangle {
    const NAME: &'static str = "wallrectangle";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::size(HEIGHT, 3000.0, false),
        OptionDef::size(THICKNESS, 200.0, false),
        OptionDef::name(ALIGNMENT, "Centre"),
        OptionDef::toggle(FLIP, false),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::signed_distance(BASE_OFFSET, 0.0),
        OptionDef::name(TYPE, DEFAULT_NAME),
        OptionDef::toggle(TO_ABOVE, true),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == TYPE)
            .then(type_names)
            .or_else(|| (option == ALIGNMENT).then(alignments))
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let offered = &with_above(cx, &[HEIGHT, ALIGNMENT, FLIP, OFFSET, BASE_OFFSET, TYPE]);
        vec![
            StepDef::point("prompt.wallrectangle.first").offering(offered),
            StepDef::point("prompt.wallrectangle.opposite").offering(offered),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(a), Some(b)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
        ) else {
            return Ok(Made::default());
        };
        let Some(run) = rectangle(a, b) else {
            return Ok(Made::default());
        };
        walls_made(cx, vec![run])
    }
}

/// The closed run round the rectangle with corners `a` and `b` in plan, counter-clockwise from
/// its lowest corner; `None` when it has no area.
fn rectangle(a: Point, b: Point) -> Option<Vec<Point>> {
    let (x0, x1) = (a[0].min(b[0]), a[0].max(b[0]));
    let (y0, y1) = (a[1].min(b[1]), a[1].max(b[1]));
    if x1 - x0 <= f64::EPSILON || y1 - y0 <= f64::EPSILON {
        return None;
    }
    let z = a[2];
    Some(vec![
        [x0, y0, z],
        [x1, y0, z],
        [x1, y1, z],
        [x0, y1, z],
        [x0, y0, z],
    ])
}

/// `WallFromCurves`: a wall along each picked line or polyline, a closed polyline making its
/// walls join all round. `DeleteInput` takes the curves away.
#[derive(Default)]
pub struct WallFromCurves;

impl Recipe for WallFromCurves {
    const NAME: &'static str = "wallfromcurves";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::size(HEIGHT, 3000.0, false),
        OptionDef::name(ALIGNMENT, "Centre"),
        OptionDef::toggle(FLIP, false),
        OptionDef::name(TYPE, DEFAULT_NAME),
        OptionDef::toggle(DELETE_INPUT, false),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::signed_distance(BASE_OFFSET, 0.0),
        OptionDef::toggle(TO_ABOVE, true),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == TYPE)
            .then(type_names)
            .or_else(|| (option == ALIGNMENT).then(alignments))
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // The curves answer the first step, then the walls show as a preview with the options
        // offered: Enter makes them, Escape cancels.
        vec![
            StepDef::objects("prompt.wallfromcurves.curves")
                .curves()
                .offering(&[]),
            StepDef::accepting_options("prompt.wallfromcurves.options").offering(&with_above(
                cx,
                &[
                    HEIGHT,
                    ALIGNMENT,
                    FLIP,
                    OFFSET,
                    BASE_OFFSET,
                    TYPE,
                    DELETE_INPUT,
                ],
            )),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut runs = Vec::new();
        let mut used = Vec::new();
        // Curves that cannot be walls are left out; the ones that are not level are counted apart.
        let mut left_out = 0;
        let mut tilted = 0;
        for &id in objects(cx, 0) {
            let curve = cx
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.shape.curve());
            match curve.and_then(straight_run) {
                Some(run) if is_level(&run) => {
                    runs.push(run);
                    used.push(id);
                }
                Some(_) => {
                    tilted += 1;
                    left_out += 1;
                }
                None => left_out += 1,
            }
        }
        if runs.is_empty() {
            return if objects(cx, 0).is_empty() {
                Ok(Made::default())
            } else if tilted > 0 && tilted == left_out {
                Err(Message::new("error.wallfromcurves.not_level"))
            } else {
                Err(Message::new("error.wallfromcurves.straight"))
            };
        }
        let mut made = walls_made(cx, runs)?;
        if left_out > 0 {
            made.message = Some(Message::with(
                "done.wallfromcurves.left_out",
                vec![left_out.to_string()],
            ));
        }
        if cx.toggle(DELETE_INPUT) && !cx.previewing {
            made.remove = used;
        }
        Ok(made)
    }
}

/// Whether every corner of a run lies at the same height: a wall stands on a level curve only.
#[must_use]
pub(super) fn is_level(run: &[Point]) -> bool {
    let Some(first) = run.first() else {
        return true;
    };
    run.iter().all(|p| (p[2] - first[2]).abs() <= 1e-6)
}

/// A line's or polyline's corners as a run, a closed one ending back at its start. Curved walls
/// wait for OPO's (spec §3), so other curves give none.
pub(super) fn straight_run(curve: &Curve) -> Option<Vec<Point>> {
    match curve {
        Curve::Line { start, end } => Some(vec![*start, *end]),
        Curve::Polyline { points, closed } if points.len() >= 2 => {
            let mut run = points.clone();
            if *closed {
                run.push(points[0]);
            }
            Some(run)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn walls(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| doc.opo_object(o.id).is_some())
            .count()
    }

    fn solids(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| o.shape.as_instance())
            .flat_map(|i| doc.instance_shapes(&i))
            .filter(|(s, _)| s.body().is_some())
            .count()
    }

    #[test]
    fn two_corners_make_four_joined_walls() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["wallrectangle", "4000,3000", "0,0"]);
        assert!(!processor.is_running());
        // One wall object for each side (the owner's decision 24).
        assert_eq!(walls(&doc), 4);
        assert_eq!(solids(&doc), 4);
        // Counter-clockwise from the lowest corner, whichever corner came first.
        let id = doc.state().objects[0].id;
        let path = &doc.opo_object(id).unwrap().inputs["path"];
        assert_eq!(path[1], [4000.0, 0.0, 0.0]);
    }

    #[test]
    fn lines_and_closed_polylines_become_walls() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [5000.0, 0.0, 0.0]).unwrap());
        let room = doc.add(
            Curve::polyline(
                vec![
                    [0.0, 6000.0, 0.0],
                    [3000.0, 6000.0, 0.0],
                    [3000.0, 9000.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        let arc = doc.add(Curve::circle([0.0, -9000.0, 0.0], 1000.0).unwrap());
        // The curves picked and Enter; the walls wait as a preview until Enter accepts the options.
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallfromcurves");
        doc.select(&[line, room, arc]);
        processor.submit(&mut doc, "");
        assert!(processor.is_running());
        assert_eq!(walls(&doc), 0);
        // The option, then Enter makes the walls and takes the curves away.
        processor.submit(&mut doc, "DeleteInput=yes");
        processor.submit(&mut doc, "");
        assert_eq!(walls(&doc), 4);
        // A wall for the line, three joined for the closed triangle; the circle is left.
        assert_eq!(solids(&doc), 4);
        let left: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        assert!(left.contains(&arc) && !left.contains(&line) && !left.contains(&room));
    }

    #[test]
    fn a_tilted_line_makes_no_wall_but_a_level_one_at_another_height_does() {
        let mut doc = Document::default();
        let tilted = doc.add(Curve::line([0.0, 0.0, 0.0], [4000.0, 0.0, 500.0]).unwrap());
        doc.select(&[tilted]);
        run(&mut doc, &["wallfromcurves"]);
        assert_eq!(walls(&doc), 0, "a curve that is not level is no wall");
        let mut doc = Document::default();
        let tilted = doc.add(Curve::line([0.0, 0.0, 0.0], [4000.0, 0.0, 500.0]).unwrap());
        let level = doc.add(Curve::line([0.0, 6000.0, 3000.0], [4000.0, 6000.0, 3000.0]).unwrap());
        doc.select(&[tilted, level]);
        run(&mut doc, &["wallfromcurves", ""]);
        assert_eq!(
            walls(&doc),
            1,
            "the level one is a wall, and the tilted one is left out"
        );
    }

    #[test]
    fn selected_curves_show_the_options_and_wait_for_enter() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [5000.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallfromcurves");
        assert!(processor.is_running());
        assert_eq!(walls(&doc), 0);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(walls(&doc), 1);
    }

    #[test]
    fn only_curves_that_cannot_be_walls_is_an_error() {
        let mut doc = Document::default();
        let arc = doc.add(Curve::circle([0.0; 3], 1000.0).unwrap());
        doc.select(&[arc]);
        run(&mut doc, &["wallfromcurves"]);
        assert_eq!(walls(&doc), 0);
    }
    #[test]
    fn a_curve_that_is_no_wall_is_left_out_and_the_message_says_how_many() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [5000.0, 0.0, 0.0]).unwrap());
        let arc = doc.add(Curve::circle([0.0, -9000.0, 0.0], 1000.0).unwrap());
        doc.select(&[line, arc]);
        let processor = run(&mut doc, &["wallfromcurves", ""]);
        assert_eq!(walls(&doc), 1, "the line is a wall");
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("1 curve(s) were left out")),
            "{:?}",
            processor.log()
        );
    }
}
