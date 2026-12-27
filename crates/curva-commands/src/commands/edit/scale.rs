//! `Scale`, as in Rhino: resizes objects evenly about a base point, by a factor typed or by two
//! reference points. Enter for the base point takes the middle of the box around the objects,
//! Rhino's "automatic". `Copy` resizes copies instead; `Rigid` moves each object as its own
//! middle is resized, keeping its shape and size, and is remembered, as in Rhino 8.

use crate::Message;
use crate::commands::edit::parts::{changed_or_parts, of_parts};
use crate::commands::edit::repeat::{Next, Unit, walk};
use crate::commands::edit::support::{bounds_of, box_centre, middle};
use crate::commands::{Change, changed, changed_each};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::{Curve, Point, Similarity, gap, sub};

/// Smallest size change treated as real.
const SMALLEST_FACTOR: f64 = 1e-9;
const COPY: &str = "Copy";
const RIGID: &str = "Rigid";

/// The recipe.
#[derive(Default)]
pub struct Scale;

/// The point resized about: the one given, or with Enter the middle of the box around the
/// objects (measured in Rhino 8).
fn base(cx: &Context<'_>) -> Option<Point> {
    match (cx.values.first()?, cx.values.get(1)?) {
        (_, Value::Point(p)) => Some(*p),
        (Value::Objects(ids), Value::Empty) => box_centre(cx, ids),
        _ => None,
    }
}

/// The factor each copy makes, for the answers after the base point: typed, or how much further its
/// second reference point is from the base than its first.
fn factors_of(cx: &Context<'_>, origin: Point) -> Vec<f64> {
    let walked = walk(cx.values.get(2..).unwrap_or_default(), cx.toggle(COPY));
    walked
        .units
        .into_iter()
        .map(|unit| match unit {
            Unit::Number(factor) => factor,
            Unit::Pair(first, second) => gap(second, origin) / gap(first, origin),
        })
        .collect()
}

/// Each object's move as the middle of its box is resized, keeping its own shape and size, as
/// Rhino's `Rigid` moves them (measured in Rhino 8).
fn rigid_moves(cx: &Context<'_>, ids: &[u64], scaling: &Similarity) -> Vec<(u64, Change)> {
    cx.doc
        .state()
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
        .filter_map(|o| {
            let centre = middle(bounds_of(cx.doc, o)?);
            Some((o.id, Change::Move(sub(scaling.point(centre), centre))))
        })
        .collect()
}

/// Whether object `id` is an architecture object that scaling cannot resize: a door, window, slab
/// or beam. Each follows its wall or its outline, so a scale would leave it wrong. A wall may be
/// scaled, as its length changes and its thickness and height stay.
fn is_fixed_architecture(doc: &curva_document::Document, id: u64) -> bool {
    doc.state()
        .objects
        .iter()
        .find(|object| object.id == id)
        .is_some_and(|object| {
            matches!(&object.shape, curva_document::Shape::Opo(opo)
                if !opo.opo_type.starts_with("IfcWall"))
        })
}

/// The objects a scale moves, and how many of the chosen ones it leaves as they are. Hidden and
/// locked objects, and doors, windows, slabs and beams that are not in a chosen wall, stay. A
/// chosen wall brings its doors and windows with it: their distance along it grows, their size
/// stays.
fn scale_set(doc: &curva_document::Document, ids: &[u64]) -> (Vec<u64>, usize) {
    let (movable_ids, locked_left) = super::support::movable(doc, ids);
    let walls: Vec<u64> = movable_ids
        .iter()
        .copied()
        .filter(|id| {
            doc.opo_object(*id)
                .is_some_and(|object| object.opo_type.starts_with("IfcWall"))
        })
        .collect();
    // A door or window in a chosen wall goes with the wall, so it is not left behind.
    let hosted_by_chosen = |id: u64| {
        doc.opo_object(id)
            .and_then(|object| object.host)
            .is_some_and(|host| walls.contains(&host.wall))
    };
    let stays = |id: u64| is_fixed_architecture(doc, id) && !hosted_by_chosen(id);
    let left = locked_left + movable_ids.iter().filter(|id| stays(**id)).count();
    let mut kept: Vec<u64> = movable_ids
        .iter()
        .copied()
        .filter(|id| !stays(*id))
        .collect();
    for wall in walls {
        for opening in doc.hosted_by(wall) {
            if !kept.contains(&opening) {
                kept.push(opening);
            }
        }
    }
    (kept, left)
}

impl Recipe for Scale {
    const NAME: &'static str = "scale";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(COPY, false),
        OptionDef::toggle(RIGID, false),
    ];
    // Each copy goes in as its factor or second point is given, so Escape keeps those made.
    const PLACES_AS_IT_GOES: bool = true;

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.scale.objects")
                .offering(&[])
                .taking_parts(),
        ];
        if !cx.values.is_empty() {
            steps.push(StepDef::point("prompt.scale.base").optional());
        }
        let Some(origin) = base(cx) else {
            return steps;
        };
        let answers = cx.values.get(2..).unwrap_or_default();
        // With Copy, the factor or first point comes again after each copy, and the second points
        // after each pair, until Enter, as Rhino 8 asks them.
        // One question for each answer given, then the one due, as the framework counts them.
        let walked = walk(answers, cx.toggle(COPY));
        for state in walked.asked.iter().copied().chain([walked.next]) {
            let step = match state {
                Next::Anchor => {
                    let factor = StepDef::point_or_number("prompt.scale.factor").from(origin);
                    if answers.is_empty() {
                        factor
                    } else {
                        factor.optional()
                    }
                }
                Next::Second => StepDef::point("prompt.scale.second").from(origin),
                Next::Again => StepDef::point("prompt.scale.second.again")
                    .from(origin)
                    .optional(),
                Next::Done => break,
            };
            steps.push(step);
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        // Refused only when nothing chosen can be scaled; a mixed selection scales what it can.
        if let Some(Value::Objects(ids)) = cx.values.first()
            && !ids.is_empty()
            && ids.iter().all(|id| is_fixed_architecture(cx.doc, *id))
        {
            return Err(Message::new("error.scale_architecture"));
        }
        let Some(origin) = base(cx) else {
            return Ok(());
        };
        if factors_of(cx, origin)
            .iter()
            .any(|factor| !(factor.is_finite() && *factor >= SMALLEST_FACTOR))
        {
            return Err(Message::new("error.bad_factor"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(ids)), Some(origin)) = (cx.values.first(), base(cx)) else {
            return Ok(Made::default());
        };
        let mut guides: Vec<Curve> = cx.values[2..]
            .iter()
            .filter_map(Value::point)
            .filter_map(|p| Curve::line(origin, p).ok())
            .collect();
        let factors: Vec<f64> = factors_of(cx, origin)
            .into_iter()
            .filter(|factor| factor.is_finite() && *factor >= SMALLEST_FACTOR)
            .collect();
        let Some(&first) = factors.first() else {
            // Still asking for the factor: nothing to make yet. Enter at the factor step itself,
            // with no factor, is the only ending that is an error; Enter at the base point is an
            // answer with its default, and the factor is still to come.
            if cx.previewing || cx.values.len() < 3 || cx.values.last() != Some(&Value::Empty) {
                return Ok(Made {
                    guides,
                    ..Made::default()
                });
            }
            return Err(Message::new("error.scale.nothing"));
        };
        let copy = cx.toggle(COPY);
        // Picked control points and parts resize as usual: each is a point, its own middle.
        let (kept, left) = scale_set(cx.doc, ids);
        let ids: &[u64] = &kept;
        let mut made = if cx.toggle(RIGID) && (copy || !of_parts(cx, ids)) {
            let each: Vec<(u64, Change)> = factors
                .iter()
                .flat_map(|factor| rigid_moves(cx, ids, &Similarity::scaling(origin, *factor)))
                .collect();
            changed_each(cx, &each, copy, |_, _| None)
        } else if copy {
            let changes: Vec<Change> = factors
                .iter()
                .map(|factor| Change::Map(Similarity::scaling(origin, *factor)))
                .collect();
            changed(cx, ids, &changes, true, |_, _| None)
        } else {
            let change = Change::Map(Similarity::scaling(origin, first));
            changed_or_parts(cx, ids, change, false, |_, _| None)?
        };
        // A wall with no height of its own takes the one its type gives, scaled, as its own value.
        // A wall reaching the storey above keeps none: its storeys give its height.
        let effective = |id: u64| -> Option<f64> {
            let object = cx.doc.state().objects.iter().find(|o| o.id == id)?;
            let curva_document::Shape::Opo(opo) = &object.shape else {
                return None;
            };
            let unset = !opo.values.contains_key("unconnected_height");
            let on_storeys = opo.level.is_some_and(|level| level.reaches_above);
            (opo.opo_type.starts_with("IfcWall") && unset && !on_storeys).then(|| {
                curva_architecture::walls::WallSettings::from_values(&opo.values).height
                    / curva_architecture::convert::MM
            })
        };
        for (id, shape) in made.replace.iter_mut() {
            if let curva_document::Shape::Opo(new) = shape
                && let Some(height) = effective(*id)
            {
                new.values
                    .insert("unconnected_height".to_owned(), (height * first).into());
            }
        }
        for derived in made.derived.iter_mut() {
            if let curva_document::Shape::Opo(new) = &mut derived.shape
                && let Some(height) = effective(derived.from)
            {
                new.values
                    .insert("unconnected_height".to_owned(), (height * first).into());
            }
        }
        made.guides.append(&mut guides);
        made.message = Some(done_message(copy, ids.len(), factors.len(), left, &made));
        Ok(made)
    }
}

/// The line the command ends with: copies made, objects left as they are, or the plain count.
fn done_message(copy: bool, ids: usize, factors: usize, left: usize, made: &Made) -> Message {
    if copy {
        Message::with("done.scale_copies", vec![(ids * factors).to_string()])
    } else if left > 0 {
        Message::with(
            "done.scale_skipped",
            vec![made.replace.len().to_string(), left.to_string()],
        )
    } else {
        Message::with("done.scale", vec![ids.to_string()])
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Curve, Point};

    fn selected_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 0.0, 0.0], [3.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    fn ends(doc: &Document) -> Vec<Point> {
        doc.state().objects[0].curve().unwrap().sample().unwrap()
    }

    /// The middle of the box around object `index`.
    fn middle_of(doc: &Document, index: usize) -> Point {
        let (low, high) = doc.state().objects[index].shape.bounds().unwrap();
        std::array::from_fn(|i| f64::midpoint(low[i], high[i]))
    }

    fn close(a: Point, b: Point, within: f64) -> bool {
        (0..3).all(|axis| (a[axis] - b[axis]).abs() < within)
    }

    /// A door cannot be scaled: the command is refused with a reason and the model is unchanged.
    #[test]
    fn a_door_is_refused_by_scale_and_nothing_moves() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        run(&mut doc, &["door", "2500,0"]);
        let door = doc.state().objects.last().unwrap().id;
        doc.select(&[door]);
        let before = doc.state().clone();
        let processor = run(&mut doc, &["scale", "0,0", "2"]);
        let last = processor.log().len() - 1;
        assert!(processor.is_error_line(last), "{:?}", processor.log());
        assert_eq!(doc.state(), &before);
    }

    /// A wall scaled by 2 about the origin: its path and height double, its door moves with it
    /// to the doubled distance and keeps its size, and the wall keeps the thickness of its type
    /// (which is not among its values).
    #[test]
    fn a_wall_scales_its_path_and_height_and_keeps_its_doors_whole() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.last().unwrap().id;
        run(&mut doc, &["door", "2500,0"]);
        let door = doc.state().objects.last().unwrap().id;
        doc.select(&[wall]);
        let height = doc.opo_object(wall).unwrap().values["unconnected_height"].as_f64();
        let processor = run(&mut doc, &["scale", "0,0", "2"]);
        let last = processor.log().len() - 1;
        assert!(!processor.is_error_line(last), "{:?}", processor.log());
        let wall_opo = doc.opo_object(wall).unwrap();
        assert_eq!(
            wall_opo.inputs[curva_document::opo::PATH].last().unwrap(),
            &[10000.0, 0.0, 0.0]
        );
        assert_eq!(
            wall_opo.values["unconnected_height"].as_f64(),
            height.map(|h| h * 2.0)
        );
        let door_opo = doc.opo_object(door).unwrap();
        assert_eq!(door_opo.host.unwrap().distance, 5000.0);
    }

    /// A wall and a door chosen together: the door goes with its wall, so nothing is left.
    #[test]
    fn a_door_chosen_with_its_wall_is_not_left_behind() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.last().unwrap().id;
        run(&mut doc, &["door", "2500,0"]);
        let door = doc.state().objects.last().unwrap().id;
        doc.select(&[wall, door]);
        let processor = run(&mut doc, &["scale", "0,0", "2"]);
        let last = processor.log().len() - 1;
        assert!(!processor.is_error_line(last), "{:?}", processor.log());
        assert_eq!(doc.opo_object(door).unwrap().host.unwrap().distance, 5000.0);
    }

    /// A wall with no height of its own takes the height its type gives, scaled, as its own value.
    #[test]
    fn a_wall_with_no_height_of_its_own_takes_its_type_height_scaled() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.last().unwrap().id;
        let mut opo = doc.opo_object(wall).unwrap().clone();
        opo.values.remove("unconnected_height");
        doc.replace_shape(wall, curva_document::Shape::Opo(opo));
        doc.select(&[wall]);
        run(&mut doc, &["scale", "0,0", "2"]);
        let type_height = curva_architecture::walls::WallSettings::default().height
            / curva_architecture::convert::MM;
        assert_eq!(
            doc.opo_object(wall).unwrap().values["unconnected_height"].as_f64(),
            Some(type_height * 2.0)
        );
    }

    #[test]
    fn a_typed_factor_scales_about_the_origin() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "1,0", "2"]);
        assert_eq!(ends(&doc), [[1.0, 0.0, 0.0], [5.0, 0.0, 0.0]]);
    }

    #[test]
    fn two_reference_points_give_the_ratio_of_their_distances() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "0,0", "2,0", "0,6"]);
        assert_eq!(ends(&doc), [[3.0, 0.0, 0.0], [9.0, 0.0, 0.0]]);
    }

    #[test]
    fn a_circle_stays_a_circle() {
        let mut doc = Document::default();
        let id = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scale", "0,0", "3"]);
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - std::f64::consts::TAU * 6.0).abs() < 1e-9);
    }

    #[test]
    fn a_zero_or_negative_factor_changes_nothing() {
        for factor in ["0", "-2"] {
            let mut doc = selected_line();
            run(&mut doc, &["scale", "0,0", factor]);
            assert_eq!(ends(&doc), [[1.0, 0.0, 0.0], [3.0, 0.0, 0.0]]);
        }
    }

    #[test]
    fn a_reference_point_on_the_origin_changes_nothing() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "0,0", "0,0", "2,0"]);
        assert_eq!(ends(&doc), [[1.0, 0.0, 0.0], [3.0, 0.0, 0.0]]);
    }

    #[test]
    fn a_scaled_copy_of_a_loft_keeps_its_memory() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let a = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        let b = doc.add(Curve::circle([0.0, 0.0, 3.0], 2.0).unwrap());
        doc.select(&[a, b]);
        run(&mut doc, &["loft"]);
        let lofted = doc.state().objects[2].id;
        doc.select(&[lofted]);
        run(&mut doc, &["scale", "copy", "0,0", "2"]);
        let copy = doc.state().objects.last().unwrap().id;
        assert_ne!(copy, lofted);
        assert!(
            doc.recipe_of(copy).is_some(),
            "a scaled copy keeps the loft's memory, as the Copy command does"
        );
        doc.remove(&[a]);
        doc.refresh_history();
        assert!(
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == copy)
                .unwrap()
                .shape
                .body()
                .is_some(),
            "the copy is still a loft after its input is deleted"
        );
    }

    #[test]
    fn copy_resizes_a_copy_and_keeps_the_original() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "copy", "0,0", "2"]);
        assert_eq!(doc.state().objects.len(), 2);
    }

    /// The first and last point of each object.
    fn spans(doc: &Document) -> Vec<(Point, Point)> {
        doc.state()
            .objects
            .iter()
            .map(|object| {
                let points = object.curve().unwrap().sample().unwrap();
                (points[0], *points.last().unwrap())
            })
            .collect()
    }

    /// As Rhino 8 does (measured): with Copy, each typed factor makes a copy of the original, and
    /// Enter ends the copies.
    #[test]
    fn copy_repeats_each_factor_from_the_original_until_enter() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "copy", "0,0", "2", "3", ""]);
        let spans = spans(&doc);
        assert_eq!(spans.len(), 3, "{spans:?}");
        for wanted in [
            ([1.0, 0.0, 0.0], [3.0, 0.0, 0.0]),
            ([2.0, 0.0, 0.0], [6.0, 0.0, 0.0]),
            ([3.0, 0.0, 0.0], [9.0, 0.0, 0.0]),
        ] {
            assert!(spans.contains(&wanted), "{wanted:?} not in {spans:?}");
        }
    }

    /// As Rhino 8 does (measured): later second points turn from the same first reference point.
    #[test]
    fn second_points_repeat_from_the_first_as_rhino_does() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "copy", "0,0", "1,0", "2,0", "3,0", ""]);
        let spans = spans(&doc);
        assert_eq!(spans.len(), 3, "{spans:?}");
        for wanted in [
            ([2.0, 0.0, 0.0], [6.0, 0.0, 0.0]),
            ([3.0, 0.0, 0.0], [9.0, 0.0, 0.0]),
        ] {
            assert!(spans.contains(&wanted), "{wanted:?} not in {spans:?}");
        }
    }

    #[test]
    fn escape_keeps_the_copies_and_one_undo_takes_them_back() {
        let mut doc = selected_line();
        let mut processor = run(&mut doc, &["scale", "copy", "0,0", "2", "3"]);
        processor.cancel(&mut doc);
        assert_eq!(doc.state().objects.len(), 3);
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn enter_resizes_about_the_middle_of_the_box_around_the_objects() {
        let mut doc = selected_line();
        let processor = run(&mut doc, &["scale"]);
        assert!(
            processor
                .prompt()
                .unwrap()
                .contains("Press Enter for automatic")
        );
        run(&mut doc, &["scale", "", "2"]);
        assert_eq!(ends(&doc), [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]);
    }

    #[test]
    fn enter_takes_the_tight_box_of_a_curve_as_rhino_does() {
        // Measured in Rhino 8: the box's middle is (1.5, 0.888889), not the control points'
        // (1.5, 2), so the curve's start goes to minus that when doubled about it.
        let mut doc = Document::default();
        let points = vec![[0.0; 3], [1.0, 4.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0]];
        let id = doc.add(Curve::control_point(points, 3, false).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scale", "", "2"]);
        assert!(
            close(ends(&doc)[0], [-1.5, -0.888_889, 0.0], 1e-3),
            "{:?}",
            ends(&doc)[0]
        );
    }

    #[test]
    fn rigid_moves_each_object_as_its_middle_is_resized() {
        // Measured in Rhino 8: about 0,0,0 by 2, a circle at (2,0) of radius 1 goes to (4,0)
        // and keeps its radius.
        let mut doc = Document::default();
        let circle = doc.add(Curve::circle([2.0, 0.0, 0.0], 1.0).unwrap());
        let line = doc.add(Curve::line([0.0, 5.0, 0.0], [2.0, 5.0, 0.0]).unwrap());
        doc.select(&[circle, line]);
        run(&mut doc, &["scale", "rigid", "0,0", "2"]);
        assert!(close(middle_of(&doc, 0), [4.0, 0.0, 0.0], 1e-9));
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - std::f64::consts::TAU).abs() < 1e-9);
        let line_ends = doc.state().objects[1].curve().unwrap().sample().unwrap();
        assert_eq!(line_ends, [[1.0, 10.0, 0.0], [3.0, 10.0, 0.0]]);
    }

    #[test]
    fn rigid_is_remembered_and_copies_too() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "rigid", "copy", "0,0", "2"]);
        assert_eq!(doc.state().objects.len(), 2);
        assert_eq!(ends(&doc), [[1.0, 0.0, 0.0], [3.0, 0.0, 0.0]]);
        let copy = doc.state().objects[1].curve().unwrap().sample().unwrap();
        assert_eq!(copy, [[3.0, 0.0, 0.0], [5.0, 0.0, 0.0]]);
        doc.select(&[doc.state().objects[0].id]);
        let processor = run(&mut doc, &["scale"]);
        assert!(processor.prompt().unwrap().contains("Rigid=Yes"));
    }
}
