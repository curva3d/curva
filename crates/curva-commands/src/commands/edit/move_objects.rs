//! `Move`, as in Rhino: moves objects, or picked control points, from one point to another. Enter
//! for the point to move from takes the middle of the box around them, as in Rhino 8. With
//! `Vertical`, the move goes straight up or down from the plane being drawn on, following the
//! mouse. Rhino's `Normal` is still to come (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::commands::edit::support::box_centre;
use crate::commands::{Change, changed};
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::builder::{OpeningRefused, openings_after_move};
use curva_kernel::{Point, cross, sub};

const VERTICAL: &str = "Vertical";

/// Where each door or window in `ids` ends after a move by `by`: one that ends in another wall is
/// put into it (one `Rehost` each), and one that ends in no wall is refused, so that nothing moves.
/// The same rule as the gumball's (`openings_after_move`).
fn rehome(cx: &Context<'_>, ids: &[u64], by: Point) -> Result<Vec<Edit>, Message> {
    match openings_after_move(cx.doc, ids, by) {
        Ok(moves) => Ok(moves
            .into_iter()
            .map(|(id, wall, distance)| Edit::Rehost(id, wall, distance))
            .collect()),
        Err(OpeningRefused::NoWall) => Err(Message::new("error.opening.no_wall")),
    }
}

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
        let rehomed = rehome(cx, ids, by)?;
        let mut made = changed(cx, ids, &[Change::Move(by)], false, |_, _| None);
        made.edits.extend(rehomed);
        made.guides.extend::<Vec<_>>(guides);
        made.message = Some(Message::with("done.move", vec![ids.len().to_string()]));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn a_door_moved_onto_another_wall_goes_into_it_and_one_moved_nowhere_stays() {
        use curva_architecture::doors::DOOR_TYPE;
        use curva_architecture::walls::WALL_TYPE;
        use curva_document::opo::{Host, OpoObject, PATH};
        let mut doc = Document::default();
        // Wall A along x from 0 to 5 m; wall B along y at x = 6 m, from -2 m to 2 m.
        let a = doc.add_opo(
            OpoObject::new(WALL_TYPE)
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let b = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(
            PATH,
            vec![[6000.0, -2000.0, 0.0], [6000.0, 2000.0, 0.0]],
        ));
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(a, 2000.0)));
        doc.edit_opo(door, |o| o.placement[3][0] = 2000.0);
        let stray = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(a, 1000.0)));
        doc.edit_opo(stray, |o| o.placement[3][0] = 1000.0);
        // The door moves 4 m along x, from 2 m on wall A to x = 6 m: on wall B, 2 m from its start.
        doc.select(&[door]);
        run(&mut doc, &["move", "2000,0,0", "6000,0,0"]);
        assert_eq!(doc.hosted_by(b), vec![door], "the door is in wall B");
        assert!(!doc.hosted_by(a).contains(&door), "wall A has let it go");
        // The stray door moves to where no wall is near: it is refused and stays on wall A.
        doc.select(&[stray]);
        run(&mut doc, &["move", "1000,0,0", "1000,10000,0"]);
        assert_eq!(
            doc.opo_object(stray).and_then(|o| o.host).map(|h| h.wall),
            Some(a),
            "refused, so it stays in wall A"
        );
    }

    #[test]
    fn a_wall_is_near_to_the_faces_of_its_thickness_plus_fifty_millimetres() {
        use curva_architecture::doors::DOOR_TYPE;
        use curva_architecture::walls::WALL_TYPE;
        use curva_document::opo::{Host, OpoObject, PATH};
        let mut doc = Document::default();
        let a = doc.add_opo(
            OpoObject::new(WALL_TYPE)
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        // A 200 mm wall along y at x = 0: its faces are 100 mm either side, so an opening's centre
        // is near it up to 150 mm off its line.
        let c = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(
            PATH,
            vec![[0.0, -2000.0, 0.0], [0.0, 2000.0, 0.0]],
        ));
        doc.edit_opo(c, |o| {
            o.values.insert(
                "layers".into(),
                serde_json::json!([{ "thickness": 0.2, "function": "", "core": true }]),
            );
        });
        let near = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(a, 2000.0)));
        doc.edit_opo(near, |o| o.placement[3][0] = 2000.0);
        let far = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(a, 1000.0)));
        doc.edit_opo(far, |o| o.placement[3][0] = 1000.0);
        // 140 mm beyond the wall's line on the far side: in it.
        doc.select(&[near]);
        run(&mut doc, &["move", "2000,0,0", "-140,0,0"]);
        assert_eq!(doc.hosted_by(c), vec![near], "140 mm off is in the 200 mm wall");
        // 260 mm off: beyond its faces and the 50 mm, so refused and it stays on wall A.
        doc.select(&[far]);
        run(&mut doc, &["move", "1000,0,0", "-260,0,0"]);
        assert_eq!(
            doc.opo_object(far).and_then(|o| o.host).map(|h| h.wall),
            Some(a),
            "260 mm off is refused"
        );
    }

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
