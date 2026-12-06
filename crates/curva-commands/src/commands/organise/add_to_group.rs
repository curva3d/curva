//! `AddToGroup`: puts objects in a group, as Rhino 8's does (#851, measured 5 December 2026).
//! "Select group" takes a member of the group or its name typed; a new name makes a new group
//! ("Making a new group called …" in Rhino). Curva keeps one group to an object, so the objects
//! leave any group they were in, where Rhino let them be in both.

use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef, Value};

/// `AddToGroup`.
#[derive(Default)]
pub struct AddToGroup;

impl Recipe for AddToGroup {
    const NAME: &'static str = "AddToGroup";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.addtogroup.objects"),
            StepDef::objects("prompt.addtogroup.group")
                .grouped()
                .or_words(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let ids = objects(cx, 0).to_vec();
        let state = cx.doc.state();
        let name = match cx.values.get(1) {
            Some(Value::Text(typed)) => typed.trim().to_owned(),
            Some(Value::Objects(picked)) => state
                .objects
                .iter()
                .find(|o| picked.contains(&o.id))
                .and_then(|o| o.group)
                .map(|group| state.group_name(group))
                .unwrap_or_default(),
            _ => String::new(),
        };
        if ids.is_empty() || name.is_empty() {
            return Ok(Made::default());
        }
        let message = if state.group_named(&name).is_some() {
            Message::with("done.addtogroup", vec![ids.len().to_string(), name.clone()])
        } else {
            Message::with("done.addtogroup.new", vec![name.clone()])
        };
        Ok(Made {
            message: Some(message),
            edits: vec![Edit::AddToGroup(ids, name)],
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn lines(doc: &mut Document) -> [u64; 3] {
        [0.0, 1.0, 2.0].map(|y| doc.add(Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap()))
    }

    #[test]
    fn a_typed_name_adds_to_that_group_or_makes_it() {
        let mut doc = Document::default();
        let [a, b, c] = lines(&mut doc);
        let group = doc.group(&[a]);
        doc.select(&[b]);
        let processor = run(&mut doc, &["AddToGroup", "Group01"]);
        assert_eq!(
            doc.state().objects[1].group,
            Some(group),
            "{:?}",
            processor.log()
        );
        doc.select(&[c]);
        let processor = run(&mut doc, &["AddToGroup", "x"]);
        let made = doc.state().objects[2].group.unwrap();
        assert_eq!(doc.state().group_name(made), "x");
        assert!(
            processor.log().last().unwrap().contains('x'),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn a_picked_member_names_its_group() {
        let mut doc = Document::default();
        let [a, b, _] = lines(&mut doc);
        let group = doc.group(&[a]);
        doc.select(&[b]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "AddToGroup");
        doc.select(&[a]);
        processor.submit(&mut doc, "");
        assert_eq!(
            doc.state().objects[1].group,
            Some(group),
            "{:?}",
            processor.log()
        );
    }
}
