//! `BooleanUnion`, as in Rhino: joins solids into one. With `DeleteInput` (on, as in Rhino) the
//! originals are replaced by the result. Rhino's `MergeCoplanarFaces` is still to come
//! (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::commands::bodies_of;
use crate::recipe::{Background, Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Body, Combine, KernelError};

pub(super) const DELETE_INPUT: &str = "DeleteInput";

/// The recipe.
#[derive(Default)]
pub struct BooleanUnion;

/// The solids joined into one, or `None` if nothing is left.
/// The box around a solid: lowest and highest corner.
pub(super) type Boxed = ([f64; 3], [f64; 3]);

/// Whether two boxes overlap or touch. Solids whose boxes do not touch cannot join or cut.
pub(super) fn touch(a: &Boxed, b: &Boxed) -> bool {
    const EPS: f64 = 1e-9;
    (0..3).all(|k| a.0[k] <= b.1[k] + EPS && b.0[k] <= a.1[k] + EPS)
}

/// The bodies joined into one, or `None` when they do not all touch in one group.
///
/// Joins go in rounds: each round pairs every piece with the next touching piece, so solids stay
/// as small as they can and no piece grows onto one ever larger solid. Pieces whose boxes do not
/// touch are never combined.
pub(super) fn united(bodies: &[(u64, Body)]) -> Result<Option<Body>, KernelError> {
    let mut slots = Vec::with_capacity(bodies.len());
    for (_, body) in bodies {
        slots.push(Some((body.clone(), body.bounds()?)));
    }
    if slots.is_empty() {
        return Ok(None);
    }
    while slots.iter().flatten().count() > 1 {
        let mut next = Vec::new();
        let mut joined = false;
        for i in 0..slots.len() {
            let Some(a) = slots[i].take() else { continue };
            let partner = (i + 1..slots.len()).find(|&j| {
                slots[j]
                    .as_ref()
                    .is_some_and(|b: &(Body, Boxed)| touch(&a.1, &b.1))
            });
            let Some(j) = partner else {
                next.push(Some(a));
                continue;
            };
            let Some((b, _)) = slots[j].take() else {
                continue;
            };
            let Some(made) = a.0.combined(&b, Combine::Union)? else {
                return Ok(None);
            };
            let bounds = made.bounds()?;
            next.push(Some((made, bounds)));
            joined = true;
        }
        if !joined {
            return Ok(None);
        }
        slots = next;
    }
    Ok(slots.into_iter().flatten().next().map(|(body, _)| body))
}

/// The result of a Boolean command: `body` on the layer of `from`, with the inputs `used` taken
/// away when `DeleteInput` is on.
pub(super) fn result(
    cx: &Context<'_>,
    body: Option<Body>,
    from: u64,
    (how, first, second): (curva_document::LiveHow, Vec<u64>, Vec<u64>),
    message: Message,
) -> Made {
    // With `DeleteInput` the inputs are kept inside the result, which follows them (live
    // booleans, spec `live-booleans.md`); without it they stay as they are.
    let live = (cx.toggle(DELETE_INPUT) && body.is_some()).then_some((how, first, second));
    Made {
        live,
        derived: body
            .map(|body| Derived {
                shape: Shape::Body(body),
                from,
                history: None,
            })
            .into_iter()
            .collect(),
        message: Some(message),
        ..Made::default()
    }
}

/// An engine failure as a message.
pub(super) fn failed(error: &KernelError) -> Message {
    Message::with("error.geometry", vec![error.to_string()])
}

impl Recipe for BooleanUnion {
    const NAME: &'static str = "booleanunion";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(DELETE_INPUT, true)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.booleanunion.objects")
                .bodies()
                .at_least(2),
        ]
    }

    /// The boolean runs on its own thread against a copy of the model (see [`Background`]).
    fn background(&self, _cx: &Context<'_>) -> Option<Background> {
        Some(Box::new(
            |cx: &Context<'_>, _stopping: &dyn Fn() -> bool| BooleanUnion.make(cx),
        ))
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(chosen)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let bodies = bodies_of(cx.doc, chosen);
        let Some(whole) = united(&bodies).map_err(|e| failed(&e))? else {
            // Nothing joins: say why. Solids whose boxes never touch are disjoint; otherwise the kernel
            // could not combine two that touch.
            let mut boxes = Vec::new();
            for (_, body) in &bodies {
                boxes.push(body.bounds().map_err(|e| failed(&e))?);
            }
            let any_touch = boxes
                .iter()
                .enumerate()
                .any(|(i, a)| boxes[i + 1..].iter().any(|b| touch(a, b)));
            return Err(Message::new(if any_touch {
                "error.boolean.union_failed"
            } else {
                "error.boolean.disjoint"
            }));
        };
        let ids: Vec<u64> = bodies.iter().map(|(id, _)| *id).collect();
        let left_out = chosen.len() - ids.len();
        let message = if left_out == 0 {
            Message::with("done.booleanunion", vec![ids.len().to_string()])
        } else {
            Message::with(
                "done.booleanunion_left_out",
                vec![ids.len().to_string(), left_out.to_string()],
            )
        };
        Ok(result(
            cx,
            Some(whole),
            ids[0],
            (curva_document::LiveHow::Union, ids, Vec::new()),
            message,
        ))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Body;

    #[test]
    fn overlapping_cubes_become_one_solid() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let b = doc.add_body(Body::cuboid([1.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        doc.select(&[a, b]);
        let mut processor = run(&mut doc, &["booleanunion"]);
        assert_eq!(doc.state().objects.iter().filter(|o| !o.hidden).count(), 1);
        let volume = doc
            .state()
            .objects
            .iter()
            .find(|o| !o.hidden)
            .unwrap()
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((volume - 12.0).abs() < 1e-6);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.iter().filter(|o| !o.hidden).count(), 2);
    }

    #[test]
    fn delete_input_off_keeps_the_originals() {
        let mut doc = Document::default();
        doc.remember("booleanunion.deleteinput", 0.0);
        let a = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let b = doc.add_body(Body::cuboid([1.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        doc.select(&[a, b]);
        run(&mut doc, &["booleanunion"]);
        assert_eq!(doc.state().objects.iter().filter(|o| !o.hidden).count(), 3);
    }
}

#[cfg(test)]
mod live_tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Body;

    fn visible_volume(doc: &Document) -> f64 {
        doc.state()
            .objects
            .iter()
            .find(|o| !o.hidden)
            .unwrap()
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap()
    }

    #[test]
    fn a_union_follows_its_inputs_and_moves_with_them() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let b = doc.add_body(Body::cuboid([1.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        doc.select(&[a, b]);
        run(&mut doc, &["booleanunion"]);
        let result = doc.state().objects.iter().find(|o| !o.hidden).unwrap().id;
        assert!((visible_volume(&doc) - 12.0).abs() < 1e-6);
        // EditBoolean shows the inputs; moving one remakes the union.
        doc.select(&[result]);
        run(&mut doc, &["editboolean"]);
        doc.select(&[b]);
        run(&mut doc, &["move", "0,0", "1,0"]);
        // The union remakes in the background: wait for it before reading the result.
        doc.finish_remakes(true);
        let union = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == result)
            .unwrap()
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((union - 16.0).abs() < 1e-6, "{union}");
        // Moving the result moves its inputs, so it stays live.
        doc.select(&[result]);
        run(&mut doc, &["editboolean"]);
        doc.select(&[result]);
        run(&mut doc, &["move", "0,0", "0,5"]);
        doc.finish_remakes(true);
        assert!(
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == result)
                .unwrap()
                .live
                .is_some()
        );
        // BreakBoolean leaves a plain solid.
        doc.select(&[result]);
        run(&mut doc, &["breakboolean"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(doc.state().objects[0].live.is_none());
    }

    #[test]
    fn breaking_the_link_is_one_undo_step_that_brings_the_inputs_back() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        run(&mut doc, &["box", "0,0", "2,2", "2"]);
        run(&mut doc, &["box", "1,0", "3,2", "2"]);
        let inputs: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        doc.select(&inputs);
        run(&mut doc, &["booleanunion"]);
        let result = doc.state().objects.last().unwrap().id;
        doc.select(&[result]);
        run(&mut doc, &["breakboolean"]);
        assert!(doc.state().objects.iter().all(|o| o.live.is_none()));
        assert!(doc.undo());
        assert!(doc.state().objects.iter().any(|o| o.live.is_some()));
        assert_eq!(doc.state().objects.len(), 3);
    }
}

#[cfg(test)]
mod background_tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Body;

    #[test]
    fn a_background_union_is_one_undo_step_and_escape_leaves_the_model() {
        let mut doc = Document::default();
        doc.set_formats(curva_formats::all());
        let a = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let b = doc.add_body(Body::cuboid([1.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        doc.select(&[a, b]);
        let before = doc.state().clone();
        let mut processor = Processor::default();
        processor.use_file_dialogs(true);
        processor.submit(&mut doc, "booleanunion");
        assert!(processor.working().is_some(), "the union is running");
        assert_eq!(doc.state(), &before, "nothing is put in while it runs");
        processor.cancel(&mut doc);
        assert_eq!(doc.state(), &before, "Escape leaves the model as it was");

        let mut doc = Document::default();
        doc.set_formats(curva_formats::all());
        let a = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let b = doc.add_body(Body::cuboid([1.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        doc.select(&[a, b]);
        let mut processor = Processor::default();
        processor.use_file_dialogs(true);
        processor.submit(&mut doc, "booleanunion");
        while processor.poll(&mut doc) {}
        assert_eq!(doc.state().objects.iter().filter(|o| !o.hidden).count(), 1);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.iter().filter(|o| !o.hidden).count(), 2);
    }
}

#[cfg(test)]
mod united_tests {
    use super::united;
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Body;

    fn bodies(doc: &mut Document, boxes: &[([f64; 3], [f64; 3])]) -> Vec<(u64, Body)> {
        boxes
            .iter()
            .map(|(at, size)| {
                let body = Body::cuboid(*at, *size).unwrap();
                (doc.add_body(body.clone()), body)
            })
            .collect()
    }

    #[test]
    fn a_grid_of_overlapping_boxes_joins_to_one_solid_with_the_right_volume() {
        let mut doc = Document::default();
        // 10 x 10 boxes of 2.5 on a pitch of 2.0 cover the square 0..20.5 with no gaps.
        let boxes: Vec<_> = (0..100)
            .map(|i| {
                let (x, y) = ((i % 10) as f64 * 2.0, (i / 10) as f64 * 2.0);
                ([x, y, 0.0], [2.5, 2.5, 2.0])
            })
            .collect();
        let made = bodies(&mut doc, &boxes);
        let whole = united(&made).unwrap().unwrap();
        let expected = 20.5 * 20.5 * 2.0;
        assert!((whole.volume().unwrap() - expected).abs() < 1e-3);
    }

    #[test]
    fn the_command_joins_a_twenty_by_ten_grid_of_boxes() {
        let mut doc = Document::default();
        let ids: Vec<u64> = (0..200)
            .map(|i| {
                let (x, y) = ((i % 20) as f64 * 2.0, (i / 20) as f64 * 2.0);
                doc.add_body(Body::cuboid([x, y, 0.0], [2.5, 2.5, 2.0]).unwrap())
            })
            .collect();
        doc.select(&ids);
        let mut processor = crate::commands::run(&mut doc, &["booleanunion"]);
        while processor.working().is_some() {
            processor.poll(&mut doc);
        }
        assert_eq!(doc.state().objects.iter().filter(|o| !o.hidden).count(), 1);
    }

    #[test]
    fn bodies_that_do_not_all_touch_are_refused() {
        let mut doc = Document::default();
        let made = bodies(
            &mut doc,
            &[
                ([0.0; 3], [2.0, 2.0, 2.0]),
                ([1.0, 0.0, 0.0], [2.0, 2.0, 2.0]),
                ([10.0, 0.0, 0.0], [2.0, 2.0, 2.0]),
            ],
        );
        assert!(united(&made).unwrap().is_none());
    }

    #[test]
    fn touching_faces_join_as_before() {
        let mut doc = Document::default();
        let made = bodies(
            &mut doc,
            &[
                ([0.0; 3], [2.0, 2.0, 2.0]),
                ([2.0, 0.0, 0.0], [2.0, 2.0, 2.0]),
            ],
        );
        let whole = united(&made).unwrap().unwrap();
        assert!((whole.volume().unwrap() - 16.0).abs() < 1e-6);
    }

    /// Two solids that do not touch are refused with that reason, not with "nothing would be left".
    #[test]
    fn disjoint_solids_are_refused_as_not_touching() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let b = doc.add_body(Body::cuboid([10.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        doc.select(&[a, b]);
        let processor = run(&mut doc, &["booleanunion"]);
        let last = processor.log().last().cloned().unwrap_or_default();
        assert!(last.contains("do not touch"), "{last}");
        assert!(!last.contains("Nothing would be left"), "{last}");
    }
}
