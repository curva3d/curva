//! `Move`, as in Rhino: moves objects, or picked control points, from one point to another. Enter
//! for the point to move from takes the middle of the box around them, as in Rhino 8. With
//! `Vertical`, the move goes straight up or down from the plane being drawn on, following the
//! mouse. Rhino's `Normal` is still to come (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::commands::edit::support::box_centre;
use crate::commands::{Change, changed};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::{Point, cross, sub};

const VERTICAL: &str = "Vertical";

/// The recipe.
#[derive(Default)]
pub struct MoveObjects;

/// How many answers come before the point to move from: none when control points or parts
/// (Ctrl+Shift) are picked, which move instead of whole objects, as in Rhino.
fn picked_first(cx: &Context<'_>) -> usize {
    usize::from(!cx.doc.has_picked_parts())
}

/// Where a move or copy starts: the point given as answer `at`, or with Enter the middle of the
/// box around what moves, as in Rhino 8.
pub(super) fn start(cx: &Context<'_>, at: usize) -> Option<Point> {
    match cx.values.get(at)? {
        Value::Point(p) => Some(*p),
        Value::Empty => match cx.values.first() {
            Some(Value::Objects(ids)) if at > 0 => box_centre(cx, ids),
            _ => box_centre(cx, &cx.doc.picked_part_owners()),
        },
        _ => None,
    }
}

/// Where the move ends: the point given, or the height given straight out of the plane.
pub(super) fn end(cx: &Context<'_>, from: Point, value: Option<&Value>) -> Option<Point> {
    match value? {
        Value::Point(p) => Some(*p),
        Value::Number(height) => {
            let [x, y] = cx.plane();
            let up = cross(x, y);
            Some(std::array::from_fn(|i| from[i] + up[i] * height))
        }
        _ => None,
    }
}

/// The step asking where a move ends, straight up with `Vertical`.
pub(super) fn end_step(cx: &Context<'_>, prompt: &'static str, from: Point) -> StepDef {
    if cx.toggle(VERTICAL) {
        let [x, y] = cx.plane();
        StepDef::along("prompt.move.height", from, cross(x, y))
    } else {
        StepDef::point(prompt).from(from)
    }
}

impl Recipe for MoveObjects {
    const NAME: &'static str = "move";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(VERTICAL, false)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let first = picked_first(cx);
        let mut steps = Vec::new();
        if first == 1 {
            steps.push(StepDef::objects("prompt.move.objects").offering(&[]));
        }
        if cx.values.len() >= first {
            steps.push(StepDef::point("prompt.move.from").optional());
        }
        if let Some(from) = start(cx, first) {
            steps.push(end_step(cx, "prompt.move.to", from));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let first = picked_first(cx);
        let Some(from) = start(cx, first) else {
            return Ok(Made::default());
        };
        let Some(to) = end(cx, from, cx.values.get(first + 1)) else {
            return Ok(Made::default());
        };
        let by = sub(to, from);
        let guides = curva_kernel::Curve::line(from, to)
            .ok()
            .into_iter()
            .collect();
        if first == 0 {
            let count = cx.doc.picked_part_points().map_or(0, |points| points.len());
            let moved = cx
                .doc
                .picked_parts_reshaped(|p| std::array::from_fn(|i| p[i] + by[i]))
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            return Ok(Made {
                replace: moved,
                guides,
                message: Some(Message::with("done.move_points", vec![count.to_string()])),
                ..Made::default()
            });
        }
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let mut made = changed(cx, ids, &[Change::Move(by)], false, |_, _| None);
        made.guides.extend::<Vec<_>>(guides);
        // Walls joined to the moved ones follow them at the corner, so the joins hold and the
        // walls keep their direction. The moved walls take the same corners at their own ends.
        let followers = curva_architecture::following_walls(cx.doc, ids, by);
        for (id, path) in followers.walls {
            if let Some(mut object) = cx.doc.opo_object(id).cloned() {
                object
                    .inputs
                    .insert(curva_document::opo::PATH.to_owned(), path);
                made.replace.push((id, curva_document::Shape::Opo(object)));
            }
        }
        for (id, path) in followers.ends {
            if let Some(slot) = made.replace.iter_mut().find(|(rid, _)| *rid == id) {
                if let curva_document::Shape::Opo(object) = &mut slot.1 {
                    object
                        .inputs
                        .insert(curva_document::opo::PATH.to_owned(), path);
                }
            } else if let Some(mut object) = cx.doc.opo_object(id).cloned() {
                object
                    .inputs
                    .insert(curva_document::opo::PATH.to_owned(), path);
                made.replace.push((id, curva_document::Shape::Opo(object)));
            }
        }
        let apart = followers.apart;
        made.message = Some(if apart.is_empty() {
            Message::with("done.move", vec![ids.len().to_string()])
        } else {
            Message::with(
                "done.move.apart",
                vec![ids.len().to_string(), apart.len().to_string()],
            )
        });
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn one_selected_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    #[test]
    fn enter_moves_from_the_middle_of_the_box_around_the_objects() {
        // Measured in Rhino 8: a curve with control points (0,0) (1,4) (2,0) (3,0) and a point
        // at (10,10,4), moved with Enter to 0,0,0, moved by (-5,-5,-2).
        let mut doc = Document::default();
        let points = vec![[0.0; 3], [1.0, 4.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0]];
        let curve = doc.add(Curve::control_point(points, 3, false).unwrap());
        let point = doc.add(Curve::Point {
            at: [10.0, 10.0, 4.0],
        });
        doc.select(&[curve, point]);
        let processor = run(&mut doc, &["move"]);
        assert!(
            processor
                .prompt()
                .unwrap()
                .starts_with("Point to move from. Press Enter to use bounding box center")
        );
        run(&mut doc, &["move", "", "0,0,0"]);
        let start = doc.state().objects[0].curve().unwrap().sample().unwrap()[0];
        assert_eq!(start, [-5.0, -5.0, -2.0]);
        let point = doc.state().objects[1].curve().unwrap().sample().unwrap()[0];
        assert_eq!(point, [5.0, 5.0, 2.0]);
    }

    #[test]
    fn enter_moves_picked_control_points_from_their_own_middle() {
        let mut doc = Document::default();
        let id = doc
            .add(Curve::polyline(vec![[0.0; 3], [2.0, 0.0, 0.0], [4.0, 0.0, 0.0]], false).unwrap());
        doc.select(&[id]);
        doc.points_on(&[id]);
        doc.select_grips(&[(id, 1)]);
        run(&mut doc, &["move", "", "0,3"]);
        let points = doc.state().objects[0]
            .curve()
            .unwrap()
            .control_points()
            .unwrap();
        assert_eq!(points, [[0.0; 3], [0.0, 3.0, 0.0], [4.0, 0.0, 0.0]]);
    }

    /// Two walls meeting at a corner, the first along x and the second going up from its end, in
    /// the model's unit: 5000 mm (or 5 m) and 4000 mm (or 4 m).
    fn corner(doc: &mut Document, far: f64, up: f64) -> (u64, u64) {
        use curva_architecture::walls::WALL_TYPE;
        use curva_document::opo::{OpoObject, PATH};
        let a = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [far, 0.0, 0.0]]),
        );
        let b = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[far, 0.0, 0.0], [far, up, 0.0]]),
        );
        (a, b)
    }

    #[test]
    fn a_wall_moved_takes_the_end_of_the_wall_it_meets_along_in_millimetres() {
        use curva_document::opo::PATH;
        let mut doc = Document::default();
        let (a, b) = corner(&mut doc, 5000.0, 4000.0);
        doc.select(&[a]);
        run(&mut doc, &["move", "0,0", "0,1000"]);
        let moved = &doc.opo_object(a).unwrap().inputs[PATH];
        assert_eq!(moved, &vec![[0.0, 1000.0, 0.0], [5000.0, 1000.0, 0.0]]);
        let joined = &doc.opo_object(b).unwrap().inputs[PATH];
        assert_eq!(joined, &vec![[5000.0, 1000.0, 0.0], [5000.0, 4000.0, 0.0]]);
    }

    #[test]
    fn a_wall_moved_takes_the_end_of_the_wall_it_meets_along_in_metres() {
        use curva_document::opo::PATH;
        let mut doc = Document::default();
        let (a, b) = corner(&mut doc, 5.0, 4.0);
        doc.select(&[a]);
        run(&mut doc, &["move", "0,0", "0,1"]);
        let joined = &doc.opo_object(b).unwrap().inputs[PATH];
        assert_eq!(joined, &vec![[5.0, 1.0, 0.0], [5.0, 4.0, 0.0]]);
        assert_eq!(doc.opo_object(a).unwrap().inputs[PATH][0], [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_joined_wall_that_would_collapse_stays_where_it_is() {
        use curva_document::opo::PATH;
        let mut doc = Document::default();
        // The second wall is 1000 long going up; moving the first up by 1000 would close it.
        let (a, short) = corner(&mut doc, 5000.0, 1000.0);
        doc.select(&[a]);
        run(&mut doc, &["move", "0,0", "0,1000"]);
        let kept = &doc.opo_object(short).unwrap().inputs[PATH];
        assert_eq!(kept, &vec![[5000.0, 0.0, 0.0], [5000.0, 1000.0, 0.0]]);
    }

    #[test]
    fn objects_picked_inside_the_command_are_let_go_of_but_a_selection_before_stays() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let mut processor = run(&mut doc, &["move"]);
        doc.select(&[id]);
        for answer in ["", "0,0", "1,0"] {
            processor.submit(&mut doc, answer);
        }
        assert!(doc.selection().is_empty());
        let mut doc = one_selected_line();
        run(&mut doc, &["move", "0,0", "1,0"]);
        assert_eq!(doc.selection().len(), 1);
    }

    #[test]
    fn picked_control_points_move_instead_of_the_object() {
        let mut doc = Document::default();
        let id = doc
            .add(Curve::polyline(vec![[0.0; 3], [2.0, 0.0, 0.0], [4.0, 0.0, 0.0]], false).unwrap());
        doc.select(&[id]);
        doc.points_on(&[id]);
        doc.select_grips(&[(id, 1)]);
        let mut processor = run(&mut doc, &["move", "0,0", "0,3"]);
        assert_eq!(
            doc.state().objects[0]
                .curve()
                .unwrap()
                .control_points()
                .unwrap(),
            [[0.0; 3], [2.0, 3.0, 0.0], [4.0, 0.0, 0.0]]
        );
        processor.submit(&mut doc, "undo");
        assert_eq!(
            doc.state().objects[0]
                .curve()
                .unwrap()
                .control_points()
                .unwrap()[1],
            [2.0, 0.0, 0.0]
        );
    }

    #[test]
    fn moves_by_the_difference_between_the_points() {
        let mut doc = one_selected_line();
        run(&mut doc, &["move", "1,1,1", "4,5,6"]);
        let expected = Curve::line([3.0, 4.0, 5.0], [4.0, 4.0, 5.0]).unwrap();
        assert_eq!(*doc.state().objects[0].curve().unwrap(), expected);
    }

    #[test]
    fn asks_for_objects_when_nothing_is_selected() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["m"]);
        assert!(processor.prompt().unwrap().contains("Select"));
    }

    /// A wall of the path given, as a document keeps it.
    fn wall_path(doc: &mut Document, path: Vec<[f64; 3]>) -> u64 {
        use curva_document::opo::{OpoObject, PATH};
        let mut object = OpoObject::new(curva_architecture::walls::WALL_TYPE);
        object.inputs.insert(PATH.to_owned(), path);
        doc.add_opo(object)
    }

    /// Checks that each point of `actual` is within a micron of the one in `expected`.
    fn assert_near(actual: &[[f64; 3]], expected: &[[f64; 3]]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?} != {expected:?}");
        for (x, y) in actual.iter().zip(expected) {
            for k in 0..3 {
                assert!((x[k] - y[k]).abs() < 1e-6, "{actual:?} != {expected:?}");
            }
        }
    }

    #[test]
    fn moving_one_side_of_a_rectangle_keeps_it_a_rectangle() {
        use curva_document::opo::PATH;
        let mut doc = Document::default();
        let bottom = wall_path(&mut doc, vec![[0.0; 3], [8000.0, 0.0, 0.0]]);
        let right = wall_path(&mut doc, vec![[8000.0, 0.0, 0.0], [8000.0, 6000.0, 0.0]]);
        let top = wall_path(&mut doc, vec![[8000.0, 6000.0, 0.0], [0.0, 6000.0, 0.0]]);
        let left = wall_path(&mut doc, vec![[0.0, 6000.0, 0.0], [0.0; 3]]);
        doc.select(&[bottom]);
        run(&mut doc, &["move", "0,0", "300,500"]);
        let path = |id: u64| doc.opo_object(id).unwrap().inputs[PATH].clone();
        assert_near(&path(bottom), &[[0.0, 500.0, 0.0], [8000.0, 500.0, 0.0]]);
        assert_near(&path(right), &[[8000.0, 500.0, 0.0], [8000.0, 6000.0, 0.0]]);
        assert_near(&path(left), &[[0.0, 6000.0, 0.0], [0.0, 500.0, 0.0]]);
        // The side that did not move keeps its place.
        assert_eq!(path(top), vec![[8000.0, 6000.0, 0.0], [0.0, 6000.0, 0.0]]);
    }

    #[test]
    fn one_undo_takes_back_a_move_and_the_walls_that_followed() {
        let mut doc = Document::default();
        let (a, _) = corner(&mut doc, 5000.0, 4000.0);
        doc.select(&[a]);
        let before = doc.state().clone();
        run(&mut doc, &["move", "0,0", "0,1000", "undo"]);
        assert_eq!(doc.state(), &before);
    }

    #[test]
    fn undo_puts_it_back() {
        let mut doc = one_selected_line();
        let before = doc.state().clone();
        run(&mut doc, &["move", "0,0", "9,9", "undo"]);
        assert_eq!(doc.state(), &before);
    }

    #[test]
    fn vertical_moves_straight_up_by_a_typed_height() {
        let mut doc = one_selected_line();
        run(&mut doc, &["move", "vertical", "0,0", "7"]);
        let start = doc.state().objects[0].curve().unwrap().sample().unwrap()[0];
        assert_eq!(start, [0.0, 0.0, 7.0]);
    }
}
