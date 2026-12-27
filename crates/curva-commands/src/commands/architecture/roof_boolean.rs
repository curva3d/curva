//! `RoofSubtract` and `RoofAdd` (VisualARQ `vaRoofSubtract`, `vaRoofAdd`): a roof already made is cut
//! with solids, or joined to them. The result is plain solids on the roof's layer, not a roof, since
//! OPO cannot yet hold added or subtracted solids (open issue #276); see
//! `docs/design/roof-subtract-and-add.md`. The picked solids are used up, as the boolean commands use
//! them by default. One undo step.

use crate::Message;
use crate::commands::arguments::refuse_locked;
use crate::commands::bodies_of;
use crate::recipe::{Context, Derived, Made, Recipe, StepDef, Value};
use curva_architecture::roofs::ROOF_TYPE;
use curva_document::{Document, Shape, blocks};
use curva_kernel::{Body, Combine, KernelError};

/// The message for a kernel failure in a boolean.
fn failed(error: &KernelError) -> Message {
    Message::with("error.geometry", vec![error.to_string()])
}

/// The solids a roof is built from, placed where it stands: its built copy's bodies. `None` for
/// anything that is not a roof, or a roof not yet built.
fn roof_solids(doc: &Document, id: u64) -> Option<Vec<Body>> {
    let roof = doc.opo_object(id)?;
    if roof.opo_type != ROOF_TYPE {
        return None;
    }
    let built = roof.built?;
    let definition = doc.definitions().iter().find(|d| d.id == built)?;
    Some(
        definition
            .objects
            .iter()
            .filter_map(
                |part| match blocks::shape_placed(&part.shape, &roof.placement)? {
                    Shape::Body(body) => Some(body),
                    _ => None,
                },
            )
            .collect(),
    )
}

/// The solids joined into one; `None` when there are none.
fn united(solids: Vec<Body>) -> Result<Option<Body>, Message> {
    let mut parts = solids.into_iter();
    let Some(mut joined) = parts.next() else {
        return Ok(None);
    };
    for part in parts {
        match joined
            .combined(&part, Combine::Union)
            .map_err(|e| failed(&e))?
        {
            Some(next) => joined = next,
            None => return Ok(None),
        }
    }
    Ok(Some(joined))
}

/// The picked roofs and the picked solids, from the answers so far.
fn picks(values: &[Value]) -> Option<(&[u64], &[u64])> {
    match (values.first(), values.get(1)) {
        (Some(Value::Objects(roofs)), Some(Value::Objects(others))) => {
            Some((roofs.as_slice(), others.as_slice()))
        }
        _ => None,
    }
}

/// The recipe that cuts a roof with solids.
#[derive(Default)]
pub struct RoofSubtract;

impl Recipe for RoofSubtract {
    const NAME: &'static str = "roofsubtract";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.roofsubtract.roof")];
        if !cx.values.is_empty() {
            steps.push(
                StepDef::objects("prompt.roofsubtract.cutters")
                    .bodies()
                    .apart(),
            );
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let Some((roofs, cutters)) = picks(cx.values) else {
            return Ok(Made::default());
        };
        refuse_locked(cx, &roofs)?;
        let cutters = bodies_of(cx.doc, cutters);
        let mut made = Made::default();
        for &id in roofs {
            let Some(solids) = roof_solids(cx.doc, id) else {
                continue;
            };
            let Some(mut body) = united(solids)? else {
                continue;
            };
            let mut gone = false;
            for (_, cutter) in &cutters {
                match body
                    .combined(cutter, Combine::Difference)
                    .map_err(|e| failed(&e))?
                {
                    Some(next) => body = next,
                    None => {
                        gone = true;
                        break;
                    }
                }
            }
            made.remove.push(id);
            if !gone {
                made.derived.push(Derived {
                    shape: Shape::Body(body),
                    from: id,
                    history: None,
                });
            }
        }
        if made.remove.is_empty() {
            return Err(Message::new("error.roofboolean.noroof"));
        }
        made.remove.extend(cutters.iter().map(|(id, _)| *id));
        made.message = Some(Message::with(
            "done.roofsubtract",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

/// The recipe that joins solids to a roof.
#[derive(Default)]
pub struct RoofAdd;

impl Recipe for RoofAdd {
    const NAME: &'static str = "roofadd";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.roofadd.roof")];
        if !cx.values.is_empty() {
            steps.push(StepDef::objects("prompt.roofadd.solids").bodies().apart());
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let Some((roofs, added)) = picks(cx.values) else {
            return Ok(Made::default());
        };
        refuse_locked(cx, &roofs)?;
        let added = bodies_of(cx.doc, added);
        let mut made = Made::default();
        for &id in roofs {
            let Some(mut solids) = roof_solids(cx.doc, id) else {
                continue;
            };
            solids.extend(added.iter().map(|(_, body)| body.clone()));
            let Some(joined) = united(solids)? else {
                continue;
            };
            made.remove.push(id);
            made.derived.push(Derived {
                shape: Shape::Body(joined),
                from: id,
                history: None,
            });
        }
        if made.remove.is_empty() {
            return Err(Message::new("error.roofboolean.noroof"));
        }
        made.remove.extend(added.iter().map(|(id, _)| *id));
        made.message = Some(Message::with(
            "done.roofadd",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_architecture::roofs::ROOF_TYPE;
    use curva_document::{Document, Shape};
    use curva_kernel::Body;

    fn a_roof(doc: &mut Document) -> u64 {
        crate::commands::run(
            doc,
            &[
                "roof",
                "type",
                "gable",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
        doc.state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == ROOF_TYPE))
            .expect("the roof was made")
    }

    fn roofs(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| {
                doc.opo_object(o.id)
                    .is_some_and(|r| r.opo_type == ROOF_TYPE)
            })
            .count()
    }

    fn bodies(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Body(_)))
            .count()
    }

    /// A roof and a box, the roof picked first and then the box, with Enter.
    fn pick_then_solid(doc: &mut Document, command: &str, solid: u64, roof: u64) {
        let mut processor = Processor::default();
        doc.select(&[roof]);
        processor.submit(doc, command);
        doc.select(&[solid]);
        processor.submit(doc, "");
        assert!(!processor.is_running());
    }

    #[test]
    fn a_box_cut_from_a_roof_leaves_plain_solids_and_no_roof() {
        let mut doc = Document::default();
        let roof = a_roof(&mut doc);
        let cutter =
            doc.add_body(Body::cuboid([2000.0, 1000.0, -100.0], [2000.0, 2000.0, 8000.0]).unwrap());
        pick_then_solid(&mut doc, "roofsubtract", cutter, roof);
        assert_eq!(roofs(&doc), 0);
        assert!(bodies(&doc) >= 1);
    }

    #[test]
    fn a_subtract_is_one_undo_step_that_brings_the_roof_and_box_back() {
        let mut doc = Document::default();
        let roof = a_roof(&mut doc);
        let cutter =
            doc.add_body(Body::cuboid([2000.0, 1000.0, -100.0], [2000.0, 2000.0, 8000.0]).unwrap());
        pick_then_solid(&mut doc, "roofsubtract", cutter, roof);
        assert!(doc.undo());
        assert_eq!(roofs(&doc), 1);
        assert_eq!(bodies(&doc), 1);
    }

    #[test]
    fn a_box_joined_to_a_roof_leaves_one_solid_and_no_roof() {
        let mut doc = Document::default();
        let roof = a_roof(&mut doc);
        let added =
            doc.add_body(Body::cuboid([6000.0, 0.0, 0.0], [2000.0, 4000.0, 2000.0]).unwrap());
        pick_then_solid(&mut doc, "roofadd", added, roof);
        assert_eq!(roofs(&doc), 0);
        assert_eq!(bodies(&doc), 1);
    }

    #[test]
    fn an_add_is_one_undo_step_that_brings_the_roof_and_box_back() {
        let mut doc = Document::default();
        let roof = a_roof(&mut doc);
        let added =
            doc.add_body(Body::cuboid([6000.0, 0.0, 0.0], [2000.0, 4000.0, 2000.0]).unwrap());
        pick_then_solid(&mut doc, "roofadd", added, roof);
        assert!(doc.undo());
        assert_eq!(roofs(&doc), 1);
        assert_eq!(bodies(&doc), 1);
    }
}
