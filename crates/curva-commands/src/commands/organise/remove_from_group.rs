//! `RemoveFromGroup`: takes objects out of their group, which keeps its other members, as Rhino
//! 8's does (#851, measured 5 December 2026). A pick takes one member, not the whole group. With
//! `Copy=Yes` the objects stay in the group and copies of them outside it are added, selected.
//! `Copy` is remembered between runs, as Rhino remembered it.

use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};

/// The option that leaves the objects in their group and takes copies out instead.
const COPY: &str = "Copy";

/// `RemoveFromGroup`.
#[derive(Default)]
pub struct RemoveFromGroup;

impl Recipe for RemoveFromGroup {
    const NAME: &'static str = "RemoveFromGroup";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(COPY, false)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.removefromgroup.objects")
                .grouped()
                .members(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let ids = objects(cx, 0).to_vec();
        if ids.is_empty() {
            return Ok(Made::default());
        }
        let count = ids.len().to_string();
        Ok(if cx.toggle(COPY) {
            Made {
                message: Some(Message::with("done.removefromgroup.copy", vec![count])),
                edits: vec![Edit::CopyOutOfGroups(ids)],
                ..Made::default()
            }
        } else {
            Made {
                message: Some(Message::with("done.removefromgroup", vec![count])),
                edits: vec![Edit::LeaveGroups(ids)],
                ..Made::default()
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn grouped(doc: &mut Document) -> ([u64; 3], u64) {
        let ids =
            [0.0, 1.0, 2.0].map(|y| doc.add(Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap()));
        let group = doc.group(&ids);
        (ids, group)
    }

    fn groups(doc: &Document) -> Vec<Option<u64>> {
        doc.state().objects.iter().map(|o| o.group).collect()
    }

    #[test]
    fn the_objects_leave_their_group_which_keeps_the_rest() {
        let mut doc = Document::default();
        let ([a, ..], group) = grouped(&mut doc);
        doc.select(&[a]);
        run(&mut doc, &["RemoveFromGroup"]);
        assert_eq!(groups(&doc), [None, Some(group), Some(group)]);
        doc.undo();
        assert_eq!(groups(&doc), [Some(group); 3]);
    }

    #[test]
    fn copy_leaves_them_in_and_selects_copies_outside_it_and_is_remembered() {
        let mut doc = Document::default();
        let ([a, ..], group) = grouped(&mut doc);
        doc.select(&[]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "RemoveFromGroup");
        processor.submit(&mut doc, "Copy");
        doc.select(&[a]);
        processor.submit(&mut doc, "");
        assert_eq!(groups(&doc), [Some(group), Some(group), Some(group), None]);
        let copy = doc.state().objects[3].id;
        assert_eq!(doc.selection(), [copy], "{:?}", processor.log());
        // Copy stays on for the next run, as Rhino kept it.
        doc.select(&[a]);
        run(&mut doc, &["RemoveFromGroup"]);
        assert_eq!(doc.state().objects.len(), 5);
    }
}
