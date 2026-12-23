//! `SlabSubtract` and `SlabAdd`: a closed curve cuts slabs, or joins them. Inside a slab it is a
//! hole (subtract); across the edge the slab's outline changes, and a slab cut in two becomes two.

use super::slab_cut::{Cut, Keep, cut_slab};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_kernel::Point;

/// The slabs to cut, then the closed curves that cut them.
#[derive(Default)]
pub struct SlabSubtract;

impl Recipe for SlabSubtract {
    const NAME: &'static str = "slabsubtract";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.slabsubtract.slab"),
            StepDef::objects("prompt.slabsubtract.curve").curves(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        cut_made(cx, Keep::Subtract)
    }
}

/// `SlabAdd`: a closed curve that overlaps a slab joins it, and the slab grows by that area.
#[derive(Default)]
pub struct SlabAdd;

impl Recipe for SlabAdd {
    const NAME: &'static str = "slabadd";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.slabadd.slab"),
            StepDef::objects("prompt.slabadd.curve").curves(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        cut_made(cx, Keep::Add)
    }
}

/// The result of cutting each picked slab by each picked curve, in one undo step.
fn cut_made(cx: &Context<'_>, keep: Keep) -> Result<Made, Message> {
    if objects(cx, 0).is_empty() || objects(cx, 1).is_empty() {
        return Ok(Made::default());
    }
    let mut cutters: Vec<Vec<Point>> = Vec::new();
    for &id in objects(cx, 1) {
        let ring = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
            .and_then(|c| match c.is_closed() {
                Ok(true) => c.sample().ok(),
                _ => None,
            })
            .ok_or_else(|| Message::new("error.slabsubtract.closed"))?;
        cutters.push(ring);
    }
    let mut made = Made::default();
    let (mut holes, mut replaced, mut added) = (0, 0, 0);
    for &slab in objects(cx, 0) {
        for cutter in &cutters {
            match cut_slab(cx.doc, slab, cutter, keep)? {
                None => {}
                Some(Cut::Hole(ring)) => {
                    holes += 1;
                    made.edits.push(Edit::SlabHole(slab, ring));
                }
                Some(Cut::Replace { remove, add }) => {
                    replaced += 1;
                    added += add.len();
                    made.remove.push(remove);
                    made.add.extend(add);
                }
            }
        }
    }
    if holes + replaced == 0 {
        return Err(Message::new(match keep {
            Keep::Subtract => "error.slabsubtract.outside",
            Keep::Add => "error.slabadd.nothing",
        }));
    }
    made.message = Some(match keep {
        Keep::Subtract if replaced == 0 => {
            Message::with("done.slabsubtract.holes", vec![holes.to_string()])
        }
        Keep::Subtract if added == 0 => Message::new("done.slabsubtract.used_up"),
        Keep::Subtract => Message::with("done.slabsubtract.cut", vec![added.to_string()]),
        Keep::Add => Message::new("done.slabadd.joined"),
    });
    Ok(made)
}
