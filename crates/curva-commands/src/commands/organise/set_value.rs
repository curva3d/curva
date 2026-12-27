//! `SetValue`: sets one value on the objects picked, as the Properties rows do for several at
//! once. An object that cannot take it is left as it is, and the done message says how many were
//! refused and why. Typed words become a number or a yes or no when they read as one, else text.

use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef, Value};

/// `SetValue`: one value on several objects, in one undo step.
#[derive(Default)]
pub struct SetValue;

impl Recipe for SetValue {
    const NAME: &'static str = "SetValue";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.setvalue.objects"),
            StepDef::text("prompt.setvalue.key"),
            StepDef::text("prompt.setvalue.value"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let ids = objects(cx, 0).to_vec();
        let key = cx.values.get(1).and_then(Value::text).map_or("", str::trim);
        let typed = cx.values.get(2).and_then(Value::text).map_or("", str::trim);
        if ids.is_empty() || key.is_empty() {
            return Ok(Made::default());
        }
        let value = typed_value(typed);
        let (report, _) = cx.doc.plan_many_value(&ids, key, &value);
        let (not_objects, other_kind) = report.refused_counts();
        Ok(Made {
            message: Some(Message::with(
                "done.setvalue",
                vec![
                    report.changed.to_string(),
                    ids.len().to_string(),
                    not_objects.to_string(),
                    other_kind.to_string(),
                ],
            )),
            edits: vec![Edit::SetValues(ids, key.to_owned(), value)],
            ..Made::default()
        })
    }
}

/// The typed words as a value: a number, a yes or no, or else the words themselves.
fn typed_value(text: &str) -> serde_json::Value {
    if let Ok(n) = text.parse::<f64>() {
        return serde_json::Value::from(n);
    }
    match text.to_ascii_lowercase().as_str() {
        "yes" | "true" => serde_json::Value::Bool(true),
        "no" | "false" => serde_json::Value::Bool(false),
        _ => serde_json::Value::String(text.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;
    use serde_json::json;

    fn wall(thickness: f64) -> OpoObject {
        let mut object = OpoObject::new("IfcWall");
        object.values.insert("thickness".into(), json!(thickness));
        object
    }

    #[test]
    fn a_value_is_set_on_every_object_picked_and_undo_takes_it_back() {
        let mut doc = Document::default();
        let a = doc.add_opo(wall(200.0));
        let b = doc.add_opo(wall(300.0));
        doc.select(&[a, b]);
        run(&mut doc, &["SetValue", "thickness", "250"]);
        assert_eq!(doc.opo_object(a).unwrap().values["thickness"], json!(250.0));
        assert_eq!(doc.opo_object(b).unwrap().values["thickness"], json!(250.0));
        doc.undo();
        assert_eq!(doc.opo_object(a).unwrap().values["thickness"], json!(200.0));
        assert_eq!(doc.opo_object(b).unwrap().values["thickness"], json!(300.0));
    }

    #[test]
    fn typed_words_become_a_yes_or_no_or_text() {
        assert_eq!(super::typed_value("yes"), json!(true));
        assert_eq!(super::typed_value("No"), json!(false));
        assert_eq!(super::typed_value("FD30"), json!("FD30"));
        assert_eq!(super::typed_value("2.4"), json!(2.4));
    }
}
