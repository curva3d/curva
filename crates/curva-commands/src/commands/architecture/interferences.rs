//! `AddInterferences` and `RemoveInterferences`, as VisualARQ's Edit tools > Add Interferences and
//! Remove Interferences (help, `docs/commands/visualarq-tests/behaviour/38-rest-of-walls-openings-levels-drawings.md`).
//!
//! A solid that interferes cuts its volume from the wall it crosses, as `SubtractSolids` does, but
//! it stays in the model where it is: it is not taken in and does not move with the wall. The cut
//! is kept with the wall's solids, so `RemoveInterferences` takes it back out by matching the
//! picked solid's box to the recorded cut.
//!
//! The cut is recorded with the role `SolidRole::Interference`, not `Cut`, so `RemoveInterferences`
//! takes back only the cuts it can have made: a cut that `SubtractSolids` kept stays.
//!
//! Only walls take interferences for now: the solids record belongs to a wall (`Edit::WallSolids`).

use super::solid_plan::{NOT_TOUCHING, refuse_locked, touching};
use crate::Message;
use crate::commands::bodies_of;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::walls::WALL_TYPE;
use curva_document::{LoftInput, Recipe as Memory, SolidRole};
use curva_kernel::Body;

/// The walls among `ids`.
fn walls_among(cx: &Context<'_>, ids: &[u64]) -> Vec<u64> {
    ids.iter()
        .copied()
        .filter(|id| {
            cx.doc
                .opo_object(*id)
                .is_some_and(|o| o.opo_type == WALL_TYPE)
        })
        .collect()
}

/// The solids record a wall keeps, as its inputs: its added solids and its cuts.
fn kept_inputs(cx: &Context<'_>, wall: u64) -> Vec<LoftInput> {
    cx.doc
        .recipe_of(wall)
        .filter(Memory::is_solids)
        .map(|record| record.inputs().to_vec())
        .unwrap_or_default()
}

/// Whether a recorded input is a cut of this box, made with `role`.
fn is_cut_by(input: &LoftInput, body: &Body, role: SolidRole) -> bool {
    matches!(
        input,
        LoftInput::Solid { role: kept, body: recorded }
            if *kept == role && recorded.bounds().ok() == body.bounds().ok()
    )
}

/// The recipe: picks walls, then the solids that interfere with them.
#[derive(Default)]
pub struct AddInterferences;

impl Recipe for AddInterferences {
    const NAME: &'static str = "addinterferences";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.addinterferences.walls")];
        if !cx.values.is_empty() {
            steps.push(StepDef::objects("prompt.addinterferences.solids").bodies());
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(walls)), Some(Value::Objects(solids))) =
            (cx.values.first(), cx.values.get(1))
        else {
            return Ok(Made::default());
        };
        let walls = walls_among(cx, walls);
        let bodies = bodies_of(cx.doc, solids);
        let mut made = Made::default();
        if walls.is_empty() || bodies.is_empty() {
            return Ok(made);
        }
        refuse_locked(cx.doc, &walls)?;
        refuse_locked(cx.doc, solids)?;
        // Each solid cuts the picked walls it touches; one that touches none refuses the pick.
        let plan = touching(cx.doc, &walls, &bodies, NOT_TOUCHING)?;
        for (wall, taken) in &plan {
            let mut inputs = kept_inputs(cx, *wall);
            for &k in taken {
                let body = &bodies[k].1;
                // A cut already kept for this box is not kept twice.
                if inputs
                    .iter()
                    .any(|input| is_cut_by(input, body, SolidRole::Interference))
                {
                    continue;
                }
                inputs.push(LoftInput::Solid {
                    role: SolidRole::Interference,
                    body: body.clone(),
                });
            }
            made.edits.push(Edit::WallSolids(*wall, Memory::solids(inputs)));
        }
        made.message = Some(Message::with(
            "done.addinterferences",
            vec![bodies.len().to_string(), plan.len().to_string()],
        ));
        Ok(made)
    }
}

/// The recipe: picks walls, then the interfering solids whose cuts are to go.
#[derive(Default)]
pub struct RemoveInterferences;

impl Recipe for RemoveInterferences {
    const NAME: &'static str = "removeinterferences";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.removeinterferences.walls")];
        if !cx.values.is_empty() {
            steps.push(StepDef::objects("prompt.removeinterferences.solids").bodies());
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(walls)), Some(Value::Objects(solids))) =
            (cx.values.first(), cx.values.get(1))
        else {
            return Ok(Made::default());
        };
        let walls = walls_among(cx, walls);
        let bodies = bodies_of(cx.doc, solids);
        let mut made = Made::default();
        if walls.is_empty() || bodies.is_empty() {
            return Ok(made);
        }
        refuse_locked(cx.doc, &walls)?;
        let mut removed = 0;
        let mut changed = 0;
        for wall in &walls {
            let inputs = kept_inputs(cx, *wall);
            let before = inputs.len();
            let kept: Vec<LoftInput> = inputs
                .into_iter()
                // Only the cuts this command made: a cut from SubtractSolids stays.
                .filter(|input| {
                    !bodies
                        .iter()
                        .any(|(_, body)| is_cut_by(input, body, SolidRole::Interference))
                })
                .collect();
            let gone = before - kept.len();
            if gone == 0 {
                continue;
            }
            removed += gone;
            changed += 1;
            made.edits.push(Edit::WallSolids(*wall, Memory::solids(kept)));
        }
        made.message = Some(Message::with(
            "done.removeinterferences",
            vec![removed.to_string(), changed.to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Processor;
    use crate::commands::run;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_kernel::Body;

    /// A 4000 mm wall from (0, 0) to (4000, 0), 3000 mm high.
    fn a_wall(doc: &mut Document) -> u64 {
        run(doc, &["wall", "height", "3000", "0,0", "4000,0", ""]);
        doc.state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|id| doc.opo_object(*id).is_some_and(|w| w.opo_type == WALL_TYPE))
            .last()
            .expect("a wall was made")
    }

    /// The cuts a wall keeps.
    fn cut_count(doc: &Document, wall: u64) -> usize {
        doc.recipe_of(wall)
            .filter(Memory::is_solids)
            .map(|record| {
                record
                    .inputs()
                    .iter()
                    .filter(|i| matches!(i, LoftInput::Solid { role: SolidRole::Cut | SolidRole::Interference, .. }))
                    .count()
            })
            .unwrap_or(0)
    }

    /// The interference cuts a wall keeps.
    fn interference_count(doc: &Document, wall: u64) -> usize {
        doc.recipe_of(wall)
            .filter(Memory::is_solids)
            .map(|record| {
                record
                    .inputs()
                    .iter()
                    .filter(|i| matches!(i, LoftInput::Solid { role: SolidRole::Interference, .. }))
                    .count()
            })
            .unwrap_or(0)
    }

    fn pick_and_run(doc: &mut Document, command: &str, wall: u64, solids: &[u64]) -> Processor {
        let mut processor = Processor::default();
        doc.select(&[wall]);
        processor.submit(doc, command);
        doc.select(solids);
        processor.submit(doc, "");
        processor
    }

    fn a_cutter(doc: &mut Document) -> u64 {
        doc.add_body(Body::cuboid([500.0, -150.0, 1000.0], [1000.0, 300.0, 1000.0]).unwrap())
    }

    #[test]
    fn an_interfering_solid_cuts_the_wall_and_stays_in_the_model() {
        let mut doc = Document::default();
        let wall = a_wall(&mut doc);
        let cutter = a_cutter(&mut doc);
        let processor = pick_and_run(&mut doc, "addinterferences", wall, &[cutter]);
        assert!(!processor.is_running());
        assert_eq!(cut_count(&doc, wall), 1);
        assert!(doc.state().objects.iter().any(|o| o.id == cutter));
    }

    #[test]
    fn picking_the_same_solid_twice_keeps_one_cut() {
        let mut doc = Document::default();
        let wall = a_wall(&mut doc);
        let cutter = a_cutter(&mut doc);
        pick_and_run(&mut doc, "addinterferences", wall, &[cutter]);
        pick_and_run(&mut doc, "addinterferences", wall, &[cutter]);
        assert_eq!(cut_count(&doc, wall), 1);
    }

    #[test]
    fn remove_takes_the_cut_back_out_and_leaves_the_solid() {
        let mut doc = Document::default();
        let wall = a_wall(&mut doc);
        let cutter = a_cutter(&mut doc);
        pick_and_run(&mut doc, "addinterferences", wall, &[cutter]);
        let processor = pick_and_run(&mut doc, "removeinterferences", wall, &[cutter]);
        assert!(!processor.is_running());
        assert_eq!(cut_count(&doc, wall), 0);
        assert!(doc.state().objects.iter().any(|o| o.id == cutter));
    }

    #[test]
    fn remove_leaves_a_cut_made_by_subtract_solids() {
        let mut doc = Document::default();
        let wall = a_wall(&mut doc);
        let cutter = a_cutter(&mut doc);
        // A cut as SubtractSolids keeps it: role Cut, the same box.
        let body = Body::cuboid([500.0, -150.0, 1000.0], [1000.0, 300.0, 1000.0]).unwrap();
        doc.set_solids(wall, Memory::solids(vec![LoftInput::Solid { role: SolidRole::Cut, body }]));
        pick_and_run(&mut doc, "removeinterferences", wall, &[cutter]);
        assert_eq!(cut_count(&doc, wall), 1);
        assert_eq!(interference_count(&doc, wall), 0);
    }

    #[test]
    fn add_records_its_cut_with_its_own_role() {
        let mut doc = Document::default();
        let wall = a_wall(&mut doc);
        let cutter = a_cutter(&mut doc);
        pick_and_run(&mut doc, "addinterferences", wall, &[cutter]);
        assert_eq!(interference_count(&doc, wall), 1);
    }
}
