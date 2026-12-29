//! `AddParameter`: adds a custom parameter to the class of the architecture object picked. The
//! definition is kept in the file, so every object of that class reads the default until it sets
//! its own value. The prompts ask for the name, the type (Text, Number, Length, Area, YesNo or
//! List), the default (the type's own when left empty), the choices of a List, and the object
//! whose class it is. A length or area is typed in the model's unit and stored in metres.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef, Value};
use curva_document::parameters::{CustomDef, ParamError, ParamType, Parameter, define};

/// `AddParameter`.
#[derive(Default)]
pub struct AddParameter;

/// The type a word names; a List takes its choices, separated by commas.
fn kind_of(word: &str, choices: &str) -> Option<ParamType> {
    match word.trim().to_lowercase().as_str() {
        "text" => Some(ParamType::Text),
        "number" => Some(ParamType::Number),
        "length" => Some(ParamType::Length),
        "area" => Some(ParamType::Area),
        "yes/no" | "yesno" | "yes no" => Some(ParamType::YesNo),
        "list" => Some(ParamType::List(
            choices.split(',').map(|c| c.trim().to_owned()).collect(),
        )),
        _ => None,
    }
}

/// The default a type takes when none is typed: empty text, zero, no, or a List's first choice.
fn default_of(kind: &ParamType) -> String {
    match kind {
        ParamType::Text => String::new(),
        ParamType::Number | ParamType::Length | ParamType::Area => "0".to_owned(),
        ParamType::YesNo => "no".to_owned(),
        ParamType::List(choices) => choices.first().cloned().unwrap_or_default(),
    }
}

/// The message a refused parameter gives.
fn refusal(error: ParamError) -> Message {
    Message::new(match error {
        ParamError::Name => "error.parameter.name",
        ParamError::Value => "error.parameter.value",
        ParamError::Choices => "error.parameter.choices",
    })
}

impl Recipe for AddParameter {
    const NAME: &'static str = "AddParameter";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::text("prompt.parameter.name"),
            StepDef::text("prompt.parameter.type"),
            StepDef::text("prompt.parameter.default").optional(),
            StepDef::text("prompt.parameter.choices").optional(),
            StepDef::objects("prompt.parameter.objects"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let text = |i: usize| cx.values.get(i).and_then(Value::text).map_or("", str::trim);
        let name = text(0);
        let picked = objects(cx, 4);
        if name.is_empty() || picked.is_empty() {
            return Ok(Made::default());
        }
        let Some(class) = picked
            .iter()
            .find_map(|&id| cx.doc.opo_object(id))
            .map(|o| o.opo_type.clone())
        else {
            return Err(Message::new("error.parameter.class"));
        };
        let Some(kind) = kind_of(text(1), text(3)) else {
            return Err(Message::new("error.parameter.type"));
        };
        // Lengths and areas are typed in the model's unit; OPO values are kept in metres.
        let metres_per_unit = cx.doc.state().unit.millimetres() / 1000.0;
        let typed = text(2);
        let default = if typed.is_empty() {
            default_of(&kind)
        } else {
            typed.to_owned()
        };
        let parameter =
            Parameter::new_in(name, kind, &default, metres_per_unit).map_err(refusal)?;
        let mut defs = cx.doc.state().custom_parameters.clone();
        define(&mut defs, &class, parameter.clone())
            .map_err(|_| Message::new("error.parameter.exists"))?;
        Ok(Made {
            message: Some(Message::new("done.parameter")),
            edits: vec![Edit::DefineParameter(CustomDef { class, parameter })],
            ..Made::default()
        })
    }
}

/// `DeleteParameter`: deletes a custom parameter of the class of the object picked, with the value
/// every object of the class holds for it. The message says how many objects lost a value.
#[derive(Default)]
pub struct DeleteParameter;

impl Recipe for DeleteParameter {
    const NAME: &'static str = "DeleteParameter";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::text("prompt.parameter.delete.name"),
            StepDef::objects("prompt.parameter.delete.objects"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let name = cx
            .values
            .first()
            .and_then(Value::text)
            .map_or("", str::trim);
        let picked = objects(cx, 1);
        if name.is_empty() || picked.is_empty() {
            return Ok(Made::default());
        }
        let Some(class) = picked
            .iter()
            .find_map(|&id| cx.doc.opo_object(id))
            .map(|o| o.opo_type.clone())
        else {
            return Err(Message::new("error.parameter.class"));
        };
        // The stored name, so a typed case that differs does not leave values behind.
        let Some(stored) = cx
            .doc
            .custom_parameters_of(&class)
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .map(|p| p.name.clone())
        else {
            return Err(Message::new("error.parameter.unknown"));
        };
        let holders = cx.doc.custom_parameter_holders(&class, &stored);
        Ok(Made {
            message: Some(Message::with(
                "done.parameter.deleted",
                vec![stored.clone(), holders.to_string()],
            )),
            edits: vec![Edit::DeleteParameter(class, stored)],
            ..Made::default()
        })
    }
}

/// `RenameParameter`: renames a custom parameter of the class of the object picked. Every object of
/// the class keeps its value under the new name.
#[derive(Default)]
pub struct RenameParameter;

impl Recipe for RenameParameter {
    const NAME: &'static str = "RenameParameter";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::text("prompt.parameter.rename.old"),
            StepDef::text("prompt.parameter.rename.new"),
            StepDef::objects("prompt.parameter.rename.objects"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let text = |i: usize| cx.values.get(i).and_then(Value::text).map_or("", str::trim);
        let (old, new) = (text(0), text(1));
        let picked = objects(cx, 2);
        if old.is_empty() || new.is_empty() || picked.is_empty() {
            return Ok(Made::default());
        }
        let Some(class) = picked
            .iter()
            .find_map(|&id| cx.doc.opo_object(id))
            .map(|o| o.opo_type.clone())
        else {
            return Err(Message::new("error.parameter.class"));
        };
        let defined = cx.doc.custom_parameters_of(&class);
        let Some(stored) = defined
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(old))
            .map(|p| p.name.clone())
        else {
            return Err(Message::new("error.parameter.unknown"));
        };
        if new.contains(':') {
            return Err(Message::new("error.parameter.name"));
        }
        if defined
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(new) && !p.name.eq_ignore_ascii_case(&stored))
        {
            return Err(Message::new("error.parameter.exists"));
        }
        let holders = cx.doc.custom_parameter_holders(&class, &stored);
        Ok(Made {
            message: Some(Message::with(
                "done.parameter.renamed",
                vec![new.to_owned(), holders.to_string()],
            )),
            edits: vec![Edit::RenameParameter(class, stored, new.to_owned())],
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_document::opo::OpoObject;
    use serde_json::{Map, json};

    /// Runs `AddParameter` for a text parameter and picks `object`.
    fn add_text(doc: &mut Document, object: u64, name: &str, default: &str) {
        let mut processor = Processor::default();
        processor.submit(doc, "AddParameter");
        processor.submit(doc, name);
        processor.submit(doc, "text");
        processor.submit(doc, default);
        processor.submit(doc, "");
        doc.select(&[object]);
        processor.submit(doc, "");
    }

    #[test]
    fn a_parameter_is_defined_for_the_class_of_the_object_picked() {
        let mut doc = Document::default();
        let wall = doc.add_opo(OpoObject::new("IfcWall"));
        add_text(&mut doc, wall, "Fire rating", "EI60");
        let defs = doc.custom_parameters_of("IfcWall");
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].value(&Map::new()), json!("EI60"));
        // Another class does not get it.
        assert!(doc.custom_parameters_of("IfcSlab").is_empty());
    }

    #[test]
    fn a_second_parameter_of_the_same_name_on_the_class_is_refused() {
        let mut doc = Document::default();
        let wall = doc.add_opo(OpoObject::new("IfcWall"));
        add_text(&mut doc, wall, "Fire rating", "EI60");
        add_text(&mut doc, wall, "fire rating", "EI90");
        assert_eq!(doc.custom_parameters_of("IfcWall").len(), 1);
    }
}

#[cfg(test)]
mod rename_delete_tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_document::opo::OpoObject;
    use serde_json::json;

    fn wall_with_rating(doc: &mut Document) -> u64 {
        let wall = doc.add_opo(OpoObject::new("IfcWall"));
        let mut processor = Processor::default();
        processor.submit(doc, "AddParameter");
        processor.submit(doc, "Fire rating");
        processor.submit(doc, "text");
        processor.submit(doc, "EI60");
        processor.submit(doc, "");
        doc.select(&[wall]);
        processor.submit(doc, "");
        doc.edit_opo(wall, |o| {
            o.values
                .insert("custom:Fire rating".to_owned(), json!("EI90"));
        });
        wall
    }

    #[test]
    fn renaming_keeps_each_objects_value_under_the_new_name() {
        let mut doc = Document::default();
        let wall = wall_with_rating(&mut doc);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "RenameParameter");
        processor.submit(&mut doc, "Fire rating");
        processor.submit(&mut doc, "Fire class");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        let defs = doc.custom_parameters_of("IfcWall");
        assert_eq!(defs[0].name, "Fire class");
        let values = &doc.opo_object(wall).unwrap().values;
        assert_eq!(values.get("custom:Fire class"), Some(&json!("EI90")));
        assert!(!values.contains_key("custom:Fire rating"));
    }

    #[test]
    fn deleting_removes_the_definition_and_each_objects_value() {
        let mut doc = Document::default();
        let wall = wall_with_rating(&mut doc);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "DeleteParameter");
        processor.submit(&mut doc, "Fire rating");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        assert!(doc.custom_parameters_of("IfcWall").is_empty());
        assert!(
            !doc.opo_object(wall)
                .unwrap()
                .values
                .contains_key("custom:Fire rating")
        );
    }
}
