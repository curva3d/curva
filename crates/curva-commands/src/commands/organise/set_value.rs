//! `SetValue`: sets one value on the objects picked, as the Properties rows do for several at
//! once. The typed value is converted by the setting's kind, as the object's definition gives it:
//! a length is typed in the model's unit and kept in metres, so a 3000 typed in a millimetre model
//! is 3 m, not 3000 m. A key that no picked object declares, or that the objects declare with
//! different kinds, is refused with the reason. An object that cannot take the value is left as it
//! is, and the done message says how many were refused and why.

use std::collections::BTreeSet;

use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef, Value};
use curva_document::multi_edit::stored_value;
use curva_document::opo::OpoObject;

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
        let unit = cx.doc.state().unit;
        let kinds: BTreeSet<String> = ids
            .iter()
            .filter_map(|id| cx.doc.opo_object(*id))
            .flat_map(|object| curva_architecture::settings::declared(object))
            .filter(|parameter| parameter.name == key)
            .map(|parameter| parameter.kind)
            .collect();
        let kind = match kinds.len() {
            0 => {
                return Err(Message::with(
                    "error.setvalue.no_kind",
                    vec![key.to_owned()],
                ));
            }
            1 => kinds.into_iter().next().unwrap_or_default(),
            _ => {
                return Err(Message::with(
                    "error.setvalue.mixed_kinds",
                    vec![key.to_owned()],
                ));
            }
        };
        let value = stored_value(&kind, typed, unit)
            .map_err(|why| Message::with("error.setvalue.bad_value", vec![why]))?;
        let default_of = |opo: &OpoObject| curva_architecture::settings::default_of(opo, key);
        let (report, _) = cx.doc.plan_many_value(&ids, key, &value, &default_of);
        let (not_objects, other_kind) = report.refused_counts();
        Ok(Made {
            message: Some(Message::with(
                "done.setvalue",
                vec![
                    report.changed.to_string(),
                    ids.len().to_string(),
                    not_objects.to_string(),
                    other_kind.to_string(),
                    report.not_declared().to_string(),
                ],
            )),
            edits: vec![Edit::SetValues(ids, key.to_owned(), value)],
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::Unit;
    use curva_document::multi_edit::stored_value;
    use curva_document::opo::OpoObject;
    use serde_json::json;

    /// A wall with its height in metres, as a wall object keeps it.
    fn wall(height_m: f64) -> OpoObject {
        let mut object = OpoObject::new("IfcWall");
        object
            .values
            .insert("unconnected_height".into(), json!(height_m));
        object
    }

    #[test]
    fn a_height_typed_in_the_model_unit_is_kept_in_metres_and_undo_takes_it_back() {
        let mut doc = Document::default();
        let a = doc.add_opo(wall(2.7));
        let b = doc.add_opo(wall(2.7));
        doc.select(&[a, b]);
        let unit = doc.state().unit;
        run(&mut doc, &["SetValue", "unconnected_height", "2500"]);
        // Typed 2500 in the model's unit: 2500 mm is 2.5 m, and 2500 m is 2500 m; the stored metres
        // follow the model's unit, never the typed number alone. (2500 is not the 3 m default, so
        // it is stored.)
        let expected = 2500.0 * unit.millimetres() / 1000.0;
        assert_eq!(
            doc.opo_object(a).unwrap().values["unconnected_height"],
            json!(expected)
        );
        assert_eq!(
            doc.opo_object(b).unwrap().values["unconnected_height"],
            json!(expected)
        );
        doc.undo();
        assert_eq!(
            doc.opo_object(a).unwrap().values["unconnected_height"],
            json!(2.7)
        );
    }

    #[test]
    fn a_length_in_millimetres_and_in_metres_is_kept_in_metres() {
        assert_eq!(
            stored_value("length", "3000", Unit::Millimetres).unwrap(),
            json!(3.0)
        );
        assert_eq!(
            stored_value("length", "3", Unit::Metres).unwrap(),
            json!(3.0)
        );
        assert_eq!(
            stored_value("length", "200", Unit::Millimetres).unwrap(),
            json!(0.2)
        );
    }

    #[test]
    fn an_angle_is_kept_in_degrees_and_a_number_as_typed() {
        assert_eq!(
            stored_value("angle", "60", Unit::Millimetres).unwrap(),
            json!(60.0)
        );
        assert_eq!(
            stored_value("number", "2.5", Unit::Metres).unwrap(),
            json!(2.5)
        );
    }

    #[test]
    fn an_integer_must_be_whole_and_a_yes_or_no_is_a_boolean() {
        assert_eq!(
            stored_value("integer", "4", Unit::Metres).unwrap(),
            json!(4)
        );
        assert!(stored_value("integer", "2.5", Unit::Metres).is_err());
        assert_eq!(
            stored_value("boolean", "Yes", Unit::Metres).unwrap(),
            json!(true)
        );
        assert!(stored_value("boolean", "maybe", Unit::Metres).is_err());
        assert!(stored_value("curve_loop", "1", Unit::Metres).is_err());
    }

    #[test]
    fn two_walls_take_a_height_and_a_door_does_not_and_one_undo_takes_both_back() {
        let mut doc = Document::default();
        let a = doc.add_opo(wall(0.2));
        let b = doc.add_opo(wall(0.3));
        let door = doc.add_opo(OpoObject::new(curva_architecture::doors::DOOR_TYPE));
        doc.select(&[a, b, door]);
        let unit = doc.state().unit;
        run(&mut doc, &["SetValue", "unconnected_height", "2800"]);
        let expected = 2800.0 * unit.millimetres() / 1000.0;
        assert_eq!(
            doc.opo_object(a).unwrap().values["unconnected_height"],
            json!(expected)
        );
        assert_eq!(
            doc.opo_object(b).unwrap().values["unconnected_height"],
            json!(expected)
        );
        assert!(
            !doc.opo_object(door)
                .unwrap()
                .values
                .contains_key("unconnected_height")
        );
        doc.undo();
        assert_eq!(
            doc.opo_object(a).unwrap().values["unconnected_height"],
            json!(0.2)
        );
        assert_eq!(
            doc.opo_object(b).unwrap().values["unconnected_height"],
            json!(0.3)
        );
    }

    #[test]
    fn a_key_no_object_declares_is_refused_and_nothing_changes() {
        let mut doc = Document::default();
        let a = doc.add_opo(wall(2.7));
        doc.select(&[a]);
        run(&mut doc, &["SetValue", "no_such_setting", "3"]);
        assert_eq!(
            doc.opo_object(a).unwrap().values["unconnected_height"],
            json!(2.7)
        );
    }
}
