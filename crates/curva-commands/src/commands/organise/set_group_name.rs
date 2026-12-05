//! `SetGroupName`: names the groups picked, as Rhino 8's does (#851, measured 5 December 2026).
//! Two groups picked become one group with the name, and a name another group already has puts
//! the picked groups in that group.

use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef, Value};

/// `SetGroupName`.
#[derive(Default)]
pub struct SetGroupName;

impl Recipe for SetGroupName {
    const NAME: &'static str = "SetGroupName";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.setgroupname.groups").grouped(),
            StepDef::text("prompt.setgroupname.name"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let ids = objects(cx, 0).to_vec();
        let name = cx.values.get(1).and_then(Value::text).map_or("", str::trim);
        if ids.is_empty() || name.is_empty() {
            return Ok(Made::default());
        }
        Ok(Made {
            message: Some(Message::with("done.setgroupname", vec![name.to_owned()])),
            edits: vec![Edit::NameGroups(ids, name.to_owned())],
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn the_groups_picked_become_one_named_group() {
        let mut doc = Document::default();
        let ids =
            [0.0, 1.0, 2.0].map(|y| doc.add(Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap()));
        let first = doc.group(&ids[..1]);
        doc.group(&ids[1..2]);
        doc.select(&ids[..2]);
        run(&mut doc, &["SetGroupName", "Pair"]);
        assert_eq!(doc.state().group_named("Pair"), Some(first));
        assert_eq!(doc.state().groups().len(), 1);
        // Undo takes the name back with the groups.
        doc.undo();
        assert_eq!(doc.state().group_named("Pair"), None);
        assert_eq!(doc.state().groups().len(), 2);
    }

    #[test]
    fn an_object_in_no_group_is_not_taken() {
        let mut doc = Document::default();
        let lone = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[lone]);
        let processor = run(&mut doc, &["SetGroupName"]);
        // The selection does not answer the step; it is still asked.
        assert!(processor.is_running(), "{:?}", processor.log());
    }
}
