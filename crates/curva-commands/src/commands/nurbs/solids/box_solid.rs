//! `Box`, as in Rhino: two corners of its base on the plane being drawn on, then a height that
//! follows the mouse, snaps included. Option `Center` takes the base's centre first. At the height,
//! `BothSides` grows the box both ways and Enter uses the base's width. Rhino's `Diagonal`,
//! `3Point` and `Vertical` ways are still to come (`docs/commands/rhino-reference.md`).

use super::box_ways;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Body, Curve, Point, cross, dot, sub};

/// Shortest side treated as real, in millimetres.
const SMALLEST_SIDE: f64 = 1e-9;
const CENTER: &str = "Center";
const BOTH_SIDES: &str = "BothSides";

/// The recipe.
#[derive(Default)]
pub struct BoxSolid;

fn plus(p: Point, direction: Point, amount: f64) -> Point {
    std::array::from_fn(|k| p[k] + direction[k] * amount)
}

/// The base: its first corner and its sides along the plane's X and Y, if it is not flat. The
/// second answer is the other corner, or a typed length followed by the width (Enter: the length),
/// as in Rhino.
pub(crate) fn base(cx: &Context<'_>) -> Option<(Point, [f64; 2])> {
    let first = cx.values.first().and_then(Value::point)?;
    let [x, y] = cx.plane();
    let (corner, sides) = match cx.values.get(1)? {
        Value::Number(length) => {
            let width = match cx.values.get(2) {
                Some(Value::Number(width)) => *width,
                _ => *length,
            };
            let corner = if cx.mode == Some(CENTER) {
                plus(plus(first, x, -length / 2.0), y, -width / 2.0)
            } else {
                first
            };
            (corner, [*length, width])
        }
        other => {
            let other = other.point()?;
            let corner = if cx.mode == Some(CENTER) {
                std::array::from_fn(|i| 2.0 * first[i] - other[i])
            } else {
                first
            };
            let across = sub(other, corner);
            (corner, [dot(across, x), dot(across, y)])
        }
    };
    sides
        .iter()
        .all(|side| side.abs() >= SMALLEST_SIDE)
        .then_some((corner, sides))
}

/// Where the height is among the answers: after the other corner, or after the length and width.
pub(crate) fn height_at(cx: &Context<'_>) -> usize {
    if matches!(cx.values.get(1), Some(Value::Number(_))) {
        3
    } else {
        2
    }
}

fn up(cx: &Context<'_>) -> Point {
    let [x, y] = cx.plane();
    cross(x, y)
}

impl Recipe for BoxSolid {
    const NAME: &'static str = "box";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::mode(CENTER),
        OptionDef::mode(box_ways::DIAGONAL),
        OptionDef::mode(box_ways::CUBE),
        OptionDef::mode(box_ways::THREE_POINT),
        OptionDef::mode(box_ways::VERTICAL),
        OptionDef::mode(box_ways::EDGE_MIDPOINT),
        OptionDef::toggle(BOTH_SIDES, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if let Some(way) = cx.mode.filter(|m| box_ways::is_way(Some(m))) {
            return box_ways::steps(cx, way);
        }
        let mut steps = vec![StepDef::point("prompt.box.first").offering(&[
            CENTER,
            box_ways::DIAGONAL,
            box_ways::THREE_POINT,
            box_ways::VERTICAL,
            box_ways::EDGE_MIDPOINT,
        ])];
        if let Some(first) = cx.values.first().and_then(Value::point) {
            // The other corner, or a typed length, as in Rhino ("Other corner of base or length").
            steps.push(
                StepDef::point_or_number("prompt.box.other")
                    .from(first)
                    .offering(&[])
                    .corner(),
            );
            if let Some(Value::Number(_)) = cx.values.get(1) {
                // "Width. Press Enter to use length".
                let [_, y] = cx.plane();
                steps.push(StepDef::along("prompt.box.width", first, y).optional());
                if cx.values.len() > 2 {
                    steps.push(
                        StepDef::along("prompt.box.height", first, up(cx))
                            .optional()
                            .offering(&[BOTH_SIDES]),
                    );
                }
            } else if let Some(other) = cx.values.get(1).and_then(Value::point) {
                // The height is measured up from the corner just clicked, where the mouse is,
                // as in Rhino (#484).
                steps.push(
                    StepDef::along("prompt.box.height", other, up(cx))
                        .optional()
                        .offering(&[BOTH_SIDES]),
                );
            }
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if box_ways::is_way(cx.mode) {
            return Ok(());
        }
        if cx.values.len() >= 2 && base(cx).is_none() {
            return Err(Message::new("error.flat_rectangle"));
        }
        if let Some(Value::Number(high)) = cx.values.get(height_at(cx))
            && high.abs() < SMALLEST_SIDE
        {
            return Err(Message::new("error.flat_box"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if let Some(way) = cx.mode.filter(|m| box_ways::is_way(Some(m))) {
            return made_by_way(cx, way);
        }
        let Some((corner, [wide, deep])) = base(cx) else {
            return Ok(Made::default());
        };
        let [x, y] = cx.plane();
        let high = match cx.values.get(height_at(cx)) {
            Some(Value::Number(high)) => *high,
            // Enter at the height uses the base's width (its side along Y), as in Rhino.
            Some(Value::Empty) => deep.abs(),
            _ => 0.0,
        };
        if high.abs() < SMALLEST_SIDE {
            // Still choosing the base, or no height yet: show the base flat.
            let ring = [
                corner,
                plus(corner, x, wide),
                plus(plus(corner, x, wide), y, deep),
                plus(corner, y, deep),
            ];
            let guides = (0..4)
                .filter_map(|i| Curve::line(ring[i], ring[(i + 1) % 4]).ok())
                .collect();
            return Ok(Made {
                guides,
                ..Made::default()
            });
        }
        let (start, size) = if cx.toggle(BOTH_SIDES) {
            (plus(corner, up(cx), -high), [wide, deep, 2.0 * high])
        } else {
            (corner, [wide, deep, high])
        };
        let body = Body::cuboid_on(start, x, y, size)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        let frame = curva_document::BoxFrame::new(start, x, y, size);
        Ok(Made {
            add: vec![Shape::Body(body)],
            add_history: Some(curva_document::Recipe::primitive_box(&frame)),
            message: Some(Message::new("done.box")),
            ..Made::default()
        })
    }
}

/// A box made one of Rhino's other ways (`box_ways`); while it is being placed, the points so far
/// joined by lines.
fn made_by_way(cx: &Context<'_>, way: &str) -> Result<Made, Message> {
    let Some((corner, a, b, size)) = box_ways::placed(cx, way) else {
        let points: Vec<Point> = cx.values.iter().filter_map(Value::point).collect();
        let guides = points
            .windows(2)
            .filter_map(|pair| Curve::line(pair[0], pair[1]).ok())
            .collect();
        return Ok(Made {
            guides,
            ..Made::default()
        });
    };
    if size.iter().any(|side| *side < SMALLEST_SIDE) {
        return Err(Message::new("error.flat_box"));
    }
    let body = Body::cuboid_on(corner, a, b, size)
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    let frame = curva_document::BoxFrame::new(corner, a, b, size);
    Ok(Made {
        add: vec![Shape::Body(body)],
        add_history: Some(curva_document::Recipe::primitive_box(&frame)),
        message: Some(Message::new("done.box")),
        ..Made::default()
    })
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-6 * b.abs().max(1.0)
    }

    fn bounds(doc: &Document) -> ([f64; 3], [f64; 3]) {
        doc.state().objects[0]
            .shape
            .body()
            .unwrap()
            .bounds()
            .unwrap()
    }

    #[test]
    fn two_corners_and_a_height_make_a_solid_box() {
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["box", "0,0", "10,20"]);
        assert_eq!(processor.preview(&doc, None, "5").len(), 12);
        processor.submit(&mut doc, "5");
        let body = doc.state().objects[0].shape.body().unwrap();
        assert!(close(body.volume().unwrap(), 1000.0));
        let (low, high) = body.bounds().unwrap();
        assert!(close(low[2], 0.0) && close(high[2], 5.0));
        processor.submit(&mut doc, "undo");
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn the_height_is_measured_up_from_the_corner_just_clicked() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["box", "0,0", "10,20"]);
        let request = processor.current_request().unwrap();
        let (origin, up) = request.along.unwrap();
        assert!(close(origin[0], 10.0) && close(origin[1], 20.0) && close(origin[2], 0.0));
        assert!(close(up[2], 1.0));
    }

    #[test]
    fn a_negative_height_goes_below_the_plane() {
        let mut doc = Document::default();
        run(&mut doc, &["box", "0,0", "2,2", "-3"]);
        let (low, high) = bounds(&doc);
        assert!(close(low[2], -3.0) && close(high[2], 0.0));
    }

    #[test]
    fn a_flat_base_is_refused() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["box", "0,0", "5,0"]);
        assert!(!processor.is_running());
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn a_box_can_be_moved_rotated_and_copied() {
        let mut doc = Document::default();
        run(&mut doc, &["box", "0,0", "2,3", "4"]);
        let id = doc.state().objects[0].id;
        doc.select(&[id]);
        run(&mut doc, &["rotate", "0,0", "30"]);
        run(&mut doc, &["move", "0,0", "10,0"]);
        run(&mut doc, &["copy", "0,0", "0,10", ""]);
        assert_eq!(doc.state().objects.len(), 2);
        for object in &doc.state().objects {
            assert!(close(object.shape.body().unwrap().volume().unwrap(), 24.0));
        }
    }

    /// The figures Rhino 8 gave for `Diagonal` `Cube`: the side is a third of the sum of how far
    /// the second point is along X, Y and Z, and the cube goes the way of that sum.
    #[test]
    fn a_cube_from_two_points_takes_the_side_rhino_takes() {
        for (first, second, low, high) in [
            ("0,0,0", "10,4,7", [0.0; 3], [7.0; 3]),
            ("0,0,0", "-3,0,0", [-1.0; 3], [0.0; 3]),
            ("1,1,0", "-7,-1,-2", [-3.0, -3.0, -4.0], [1.0, 1.0, 0.0]),
        ] {
            let mut doc = Document::default();
            run(&mut doc, &["box", "diagonal", "cube", first, second]);
            let found = bounds(&doc);
            assert!(
                (0..3).all(|i| close(found.0[i], low[i]) && close(found.1[i], high[i])),
                "{second}: {found:?}"
            );
        }
    }

    #[test]
    fn center_takes_the_middle_of_the_base_first() {
        let mut doc = Document::default();
        run(&mut doc, &["box", "center", "0,0", "2,3", "1"]);
        let (low, high) = bounds(&doc);
        assert!(
            close(low[0], -2.0)
                && close(low[1], -3.0)
                && close(high[0], 2.0)
                && close(high[1], 3.0)
        );
    }

    #[test]
    fn both_sides_and_enter_for_the_width() {
        let mut doc = Document::default();
        run(&mut doc, &["box", "0,0", "4,2", "bothsides", ""]);
        let (low, high) = bounds(&doc);
        // Enter: the height is the width, the side along Y (2), grown both ways, as Rhino 8 gives
        // (measured: corners 0,0 and 4,2 then Enter make 4 x 2 x 2).
        assert!(
            close(low[2], -2.0) && close(high[2], 2.0),
            "{low:?} {high:?}"
        );
    }

    #[test]
    fn a_typed_length_then_width_then_height_as_in_rhino() {
        // Measured in Rhino 8 (#526): 10, Enter, Enter gives 10 x 10 x 10; 10, 4, Enter gives
        // 10 x 4 x 4; 10, 4, 7 gives 10 x 4 x 7.
        for (typed, size) in [
            (&["10", "", ""][..], [10.0, 10.0, 10.0]),
            (&["10", "4", ""][..], [10.0, 4.0, 4.0]),
            (&["10", "4", "7"][..], [10.0, 4.0, 7.0]),
        ] {
            let mut doc = Document::default();
            let mut steps = vec!["box", "0,0"];
            steps.extend_from_slice(typed);
            run(&mut doc, &steps);
            let (low, high) = bounds(&doc);
            let found: Vec<f64> = (0..3).map(|i| high[i] - low[i]).collect();
            assert!(
                (0..3).all(|i| close(found[i], size[i])),
                "{typed:?}: {found:?}"
            );
        }
    }

    #[test]
    fn edge_midpoint_centres_the_first_edge_on_its_midpoint() {
        let mut doc = Document::default();
        // the midpoint of the first edge, an end of it, and a point on the opposite side: the
        // edge runs from 0 to 10 along X, its depth is 4, and the height 3
        run(
            &mut doc,
            &["box", "edgemidpoint", "5,0,0", "10,0,0", "5,4,0", "3"],
        );
        let (low, high) = bounds(&doc);
        assert!(
            close(low[0], 0.0) && close(high[0], 10.0),
            "{low:?} {high:?}"
        );
        assert!(
            close(low[1], 0.0) && close(high[1], 4.0),
            "{low:?} {high:?}"
        );
        assert!(close(high[2] - low[2], 3.0));
    }
}

#[cfg(test)]
mod record_tests {
    use crate::commands::run;
    use curva_document::{Document, Unit};

    fn last_box(doc: &Document) -> u64 {
        doc.state().objects.last().expect("a box").id
    }

    fn size_of(doc: &Document, id: u64) -> [f64; 3] {
        let recipe = doc.recipe_of(id).expect("the box has its record");
        let shape = recipe.remade_shape().expect("a box record makes its box");
        let (low, high) = shape.bounds().expect("bounds");
        std::array::from_fn(|k| high[k] - low[k])
    }

    #[test]
    fn a_box_remembers_its_frame_and_a_move_keeps_it() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        run(&mut doc, &["Box", "0,0", "1000,500", "2000"]);
        let id = last_box(&doc);
        assert_eq!(size_of(&doc, id), [1000.0, 500.0, 2000.0]);
        doc.select(&[id]);
        run(&mut doc, &["Move", "0,0", "3000,0"]);
        let id = last_box(&doc);
        assert_eq!(size_of(&doc, id), [1000.0, 500.0, 2000.0]);
        let (low, _) = doc.state().objects.last().unwrap().shape.bounds().unwrap();
        assert!(
            (low[0] - 3000.0).abs() < 1e-6,
            "moved to x 3000, was {low:?}"
        );
    }

    #[test]
    fn a_box_made_by_its_diagonal_remembers_its_frame() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        run(&mut doc, &["Box", "Diagonal", "0,0,0", "1000,500,2000"]);
        let id = last_box(&doc);
        assert_eq!(size_of(&doc, id), [1000.0, 500.0, 2000.0]);
    }

    #[test]
    fn a_copy_changes_its_size_alone_and_both_remember_through_a_save() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        run(&mut doc, &["Box", "0,0", "1000,500", "2000"]);
        let original = last_box(&doc);
        doc.select(&[original]);
        run(&mut doc, &["Copy", "0,0", "3000,0"]);
        let copy = last_box(&doc);
        assert_ne!(copy, original);
        // Properties: the copy's sizes become 2000 x 500 x 2000, as its record is changed.
        let before = doc.state().clone();
        let frame = curva_document::BoxFrame::new(
            [3000.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [2000.0, 500.0, 2000.0],
        );
        assert!(doc.set_primitive_record(copy, curva_document::Recipe::primitive_box(&frame)));
        doc.record_change(before);
        assert_eq!(size_of(&doc, copy), [2000.0, 500.0, 2000.0]);
        assert_eq!(size_of(&doc, original), [1000.0, 500.0, 2000.0]);
        let path =
            std::env::temp_dir().join(format!("curva-box-memory-{}.curva", std::process::id()));
        doc.save(&path).expect("save");
        let mut reopened = Document::open(&path).expect("open");
        let _ = std::fs::remove_file(&path);
        assert_eq!(size_of(&reopened, copy), [2000.0, 500.0, 2000.0]);
        assert_eq!(size_of(&reopened, original), [1000.0, 500.0, 2000.0]);
        // A reopened document starts with no undo history, so nothing comes back from before the save.
        assert!(!reopened.undo());
        assert_eq!(size_of(&reopened, copy), [2000.0, 500.0, 2000.0]);
    }

    #[test]
    fn a_boolean_gives_a_new_object_without_the_boxes_memory() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        run(&mut doc, &["Box", "0,0", "1000,500", "2000"]);
        let first = last_box(&doc);
        run(&mut doc, &["Box", "500,0", "1500,500", "2000"]);
        let second = last_box(&doc);
        doc.select(&[first, second]);
        run(&mut doc, &["BooleanUnion"]);
        let result = doc.state().objects.last().expect("the union");
        assert!(result.recipe.is_none(), "a union is not a box any more");
        assert_ne!(result.id, first);
        assert_ne!(result.id, second);
    }

    #[test]
    fn a_metre_model_remembers_its_box_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        doc.set_recording_history(true);
        run(&mut doc, &["Box", "0,0", "1,0.5", "1"]);
        assert_eq!(size_of(&doc, last_box(&doc)), [1.0, 0.5, 1.0]);
    }
}
