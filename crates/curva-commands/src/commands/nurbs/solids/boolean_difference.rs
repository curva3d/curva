//! `BooleanDifference`, as in Rhino: cuts solids away from others. First the solids to cut from,
//! then the solids to cut with. With `DeleteInput` (on, as in Rhino) the originals and the cutters
//! are used up; with `DeleteCutters` off as well, the cutters stay, as in Rhino 8 (measured).

use crate::Message;
use crate::commands::bodies_of;
use crate::commands::nurbs::solids::boolean_union::{Boxed, DELETE_INPUT, failed, touch, united};
use crate::recipe::{Background, Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Body, Combine, KernelError};

const DELETE_CUTTERS: &str = "DeleteCutters";

/// The recipe.
#[derive(Default)]
pub struct BooleanDifference;

impl Recipe for BooleanDifference {
    const NAME: &'static str = "booleandifference";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(DELETE_INPUT, true),
        OptionDef::toggle(DELETE_CUTTERS, true),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.booleandifference.from").bodies()];
        if !cx.values.is_empty() {
            steps.push(
                StepDef::objects("prompt.booleandifference.with")
                    .bodies()
                    .apart(),
            );
        }
        steps
    }

    /// The boolean runs on its own thread against a copy of the model (see [`Background`]).
    fn background(&self, _cx: &Context<'_>) -> Option<Background> {
        Some(Box::new(
            |cx: &Context<'_>, _stopping: &dyn Fn() -> bool| BooleanDifference.make(cx),
        ))
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(from)), Some(Value::Objects(with))) =
            (cx.values.first(), cx.values.get(1))
        else {
            return Ok(Made::default());
        };
        let cutters = cutter_groups(bodies_of(cx.doc, with)).map_err(|e| failed(&e))?;
        let cutter_ids = || cutters.iter().flat_map(|group| group.ids.iter().copied());
        let mut made = Made::default();
        for (id, body) in bodies_of(cx.doc, from) {
            let boxed = body.bounds().map_err(|e| failed(&e))?;
            let mut left = Some(body);
            // A cutter whose box does not touch this solid's box cannot change it, so it is
            // not run at all.
            for group in &cutters {
                let Some(current) = left.take() else { break };
                left = if touch(&boxed, &group.boxed) {
                    current
                        .combined(&group.body, Combine::Difference)
                        .map_err(|e| failed(&e))?
                } else {
                    Some(current)
                };
            }
            // A solid cut away entirely is gone, as in Rhino.
            made.derived.extend(left.map(|body| Derived {
                shape: Shape::Body(body),
                from: id,
                history: None,
            }));
            made.remove.push(id);
        }
        let delete_input = cx.toggle(DELETE_INPUT);
        let delete_cutters = delete_input && cx.toggle(DELETE_CUTTERS);
        if delete_cutters {
            made.remove.extend(cutter_ids());
        } else if !delete_input {
            made.remove.clear();
        }
        // One solid cut: it and its cutters are kept inside the result, which follows them.
        if delete_cutters && made.derived.len() == 1 && from.len() == 1 {
            made.remove.clear();
            made.live = Some((
                curva_document::LiveHow::Difference,
                from.clone(),
                cutter_ids().collect(),
            ));
        }
        made.message = Some(Message::with(
            "done.booleandifference",
            vec![from.len().to_string()],
        ));
        Ok(made)
    }
}

/// A solid to cut with, and the ids of the inputs it stands for.
struct Group {
    ids: Vec<u64>,
    body: Body,
    boxed: Boxed,
}

/// The cutters, with those that touch each other joined into one solid so that each group is
/// cut once. Cutting by a joined solid is the same as cutting by each in turn, and a cutter that
/// touches nothing stays as it is.
fn cutter_groups(bodies: Vec<(u64, Body)>) -> Result<Vec<Group>, KernelError> {
    let mut boxed = Vec::with_capacity(bodies.len());
    for (_, body) in &bodies {
        boxed.push(body.bounds()?);
    }
    let mut seen = vec![false; bodies.len()];
    let mut groups = Vec::new();
    for start in 0..bodies.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut members = vec![start];
        let mut at = 0;
        while at < members.len() {
            let current = members[at];
            at += 1;
            for other in 0..bodies.len() {
                if !seen[other] && touch(&boxed[current], &boxed[other]) {
                    seen[other] = true;
                    members.push(other);
                }
            }
        }
        let parts: Vec<(u64, Body)> = members.iter().map(|&m| bodies[m].clone()).collect();
        match if parts.len() > 1 {
            united(&parts)?
        } else {
            None
        } {
            Some(body) => groups.push(Group {
                ids: parts.iter().map(|(id, _)| *id).collect(),
                boxed: body.bounds()?,
                body,
            }),
            None => {
                for (id, body) in parts {
                    groups.push(Group {
                        ids: vec![id],
                        boxed: body.bounds()?,
                        body,
                    });
                }
            }
        }
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Body;

    #[test]
    fn delete_cutters_off_keeps_the_cutter_and_uses_up_the_rest() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let b = doc.add_body(Body::cuboid([1.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[a]);
        processor.submit(&mut doc, "booleandifference");
        processor.submit(&mut doc, "deletecutters");
        doc.select(&[b]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        let left: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        assert_eq!(left.len(), 2, "{left:?}");
        assert!(left.contains(&b) && !left.contains(&a), "{left:?}");
    }

    #[test]
    fn a_cube_cut_by_another_loses_the_overlap() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let b = doc.add_body(Body::cuboid([1.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[a]);
        processor.submit(&mut doc, "booleandifference");
        doc.select(&[b]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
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
        assert!((volume - 4.0).abs() < 1e-6);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.iter().filter(|o| !o.hidden).count(), 2);
    }
}

#[cfg(test)]
mod grid_cut_tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Body;

    #[test]
    fn a_base_cut_by_a_grid_of_cutters_loses_each_cutter_volume() {
        let mut doc = Document::default();
        let base = doc.add_body(Body::cuboid([0.0; 3], [40.0, 40.0, 4.0]).unwrap());
        let cutters: Vec<u64> = (0..12)
            .map(|i| {
                let x = (i % 4) as f64 * 2.0 + 0.5;
                let y = (i / 4) as f64 * 4.0 + 0.5;
                doc.add_body(Body::cuboid([x, y, -1.0], [1.0, 1.0, 6.0]).unwrap())
            })
            .collect();
        doc.select(&[base]);
        let mut processor = run(&mut doc, &["booleandifference"]);
        doc.select(&cutters);
        processor.submit(&mut doc, "");
        while processor.working().is_some() {
            processor.poll(&mut doc);
        }
        let live: Vec<_> = doc.state().objects.iter().filter(|o| !o.hidden).collect();
        let volume: f64 = live
            .iter()
            .filter_map(|o| o.shape.body())
            .map(|b| b.volume().unwrap())
            .sum();
        assert!((volume - (6400.0 - 12.0 * 4.0)).abs() < 1e-3, "{volume}");
    }

    #[test]
    fn touching_cutters_are_joined_and_cut_once_with_the_same_volume() {
        let mut doc = Document::default();
        let base = doc.add_body(Body::cuboid([0.0; 3], [10.0, 10.0, 4.0]).unwrap());
        // Two cutters that overlap by 0.5 in x, so they join into one 1.5 x 1 x 6 bar.
        let a = doc.add_body(Body::cuboid([2.0, 2.0, -1.0], [1.0, 1.0, 6.0]).unwrap());
        let b = doc.add_body(Body::cuboid([2.5, 2.0, -1.0], [1.0, 1.0, 6.0]).unwrap());
        doc.select(&[base]);
        let mut processor = run(&mut doc, &["booleandifference"]);
        doc.select(&[a, b]);
        processor.submit(&mut doc, "");
        while processor.working().is_some() {
            processor.poll(&mut doc);
        }
        let volume: f64 = doc
            .state()
            .objects
            .iter()
            .filter(|o| !o.hidden)
            .filter_map(|o| o.shape.body())
            .map(|b| b.volume().unwrap())
            .sum();
        assert!((volume - (400.0 - 1.5 * 4.0)).abs() < 1e-3, "{volume}");
    }
}
