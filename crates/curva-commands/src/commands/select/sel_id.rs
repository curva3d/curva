//! `SelID`: adds the object with a typed id to the selection, as Rhino 8 does (#851, measured 5
//! December 2026): one id, then it ends; one that names nothing selectable adds nothing. Curva's
//! ids are whole numbers, as scripts and agents give them, where Rhino's are GUIDs.

use super::support::adding;
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef, Value};

/// `SelID`.
#[derive(Default)]
pub struct SelId;

impl Recipe for SelId {
    const NAME: &'static str = "SelID";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::text("prompt.selid.id").optional()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let typed = cx.values.first().and_then(Value::text).unwrap_or_default();
        let open = cx.doc.selectable();
        let found = typed
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|id| open.contains(id));
        Ok(adding(cx.doc, found))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn line(doc: &mut Document, y: f64) -> u64 {
        doc.add(Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap())
    }

    #[test]
    fn the_object_with_the_id_is_added_to_the_selection() {
        let mut doc = Document::default();
        let a = line(&mut doc, 0.0);
        let b = line(&mut doc, 1.0);
        doc.select(&[a]);
        run(&mut doc, &["SelID", &b.to_string()]);
        assert_eq!(doc.selection(), vec![a, b]);
    }

    #[test]
    fn enter_ends_it_with_nothing_added() {
        let mut doc = Document::default();
        let a = line(&mut doc, 0.0);
        doc.select(&[a]);
        let processor = run(&mut doc, &["SelID", ""]);
        assert!(!processor.is_running());
        assert_eq!(doc.selection(), vec![a]);
    }

    #[test]
    fn a_hidden_or_locked_object_or_a_bad_id_adds_nothing() {
        // Rhino 8: "No objects added to selection." for each.
        let mut doc = Document::default();
        let hidden = line(&mut doc, 0.0);
        let locked = line(&mut doc, 1.0);
        doc.hide(&[hidden]);
        doc.lock(&[locked]);
        for typed in [
            hidden.to_string(),
            locked.to_string(),
            "not an id".to_owned(),
        ] {
            doc.select(&[]);
            run(&mut doc, &["SelID", &typed]);
            assert!(doc.selection().is_empty(), "{typed}: {:?}", doc.selection());
        }
    }
}
