//! Own fields (note 32): named values the user defines, of a kind they choose, that objects and
//! styles carry. A field's value sits in the object's OPO values, or in its style's values, under
//! the field's name: the same place a tag's parameter reads from, so schedules, tags and the file
//! share one idea of a field. An object's own value wins over its style's, which wins over the
//! field's default.

use crate::{Document, Shape};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The categories a field is shown under when it names none.
pub const GENERAL: &str = "General";

/// The kind of value a field holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Any text.
    Text,
    /// A whole or decimal number.
    Number,
    /// A length, in the document's unit.
    Length,
    /// An area, in the document's unit squared.
    Area,
    /// Yes or no.
    YesNo,
    /// One of the listed options.
    Choice(Vec<String>),
}

impl Kind {
    /// Whether `value` is one this kind holds.
    ///
    /// # Errors
    /// Returns why `value` is not one the kind holds.
    pub fn check(&self, value: &str) -> Result<(), String> {
        match self {
            Self::Text => Ok(()),
            Self::Number | Self::Length | Self::Area => value
                .trim()
                .parse::<f64>()
                .map(|_| ())
                .map_err(|_| format!("{value} is not a number")),
            Self::YesNo if value == "yes" || value == "no" => Ok(()),
            Self::YesNo => Err(format!("{value} is not yes or no")),
            Self::Choice(options) if options.iter().any(|o| o == value) => Ok(()),
            Self::Choice(_) => Err(format!("{value} is not one of the options")),
        }
    }
}

/// A field's definition, kept in the document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldDef {
    /// The name the value is kept under, and the field is called by.
    pub name: String,
    /// The heading it shows under in Properties; empty for General.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
    /// The kind of value it holds.
    pub kind: Kind,
    /// The OPO types it belongs to; empty for every object.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<String>,
    /// The value an object shows when neither it nor its style has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

impl FieldDef {
    /// Whether an object of OPO type `opo_type` has this field.
    #[must_use]
    pub fn applies_to(&self, opo_type: &str) -> bool {
        self.objects.is_empty() || self.objects.iter().any(|t| t == opo_type)
    }
}

/// Checks a definition before it is added to `existing`.
///
/// # Errors
/// Returns why the definition cannot be added: an empty or repeated name, a choice with no
/// options, or a default the kind does not hold.
pub fn validate(existing: &[FieldDef], def: &FieldDef) -> Result<(), String> {
    let name = def.name.trim();
    if name.is_empty() {
        return Err("a field needs a name".into());
    }
    if existing.iter().any(|f| f.name.eq_ignore_ascii_case(name)) {
        return Err(format!("there is already a field called {name}"));
    }
    if let Kind::Choice(options) = &def.kind
        && options.is_empty()
    {
        return Err("a choice field needs at least one option".into());
    }
    match &def.default {
        Some(value) => def.kind.check(value),
        None => Ok(()),
    }
}

/// The text a stored value shows as, or `None` when it holds nothing.
#[must_use]
pub fn value_text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) if text.is_empty() => None,
        Value::String(text) => Some(text.clone()),
        Value::Bool(yes) => Some(if *yes { "yes" } else { "no" }.to_owned()),
        other => Some(other.to_string()),
    }
}

/// The value a field shows for an object: the object's own, else its style's, else the field's
/// default.
#[must_use]
pub fn shown(def: &FieldDef, object: Option<&Value>, style: Option<&Value>) -> Option<String> {
    object
        .and_then(value_text)
        .or_else(|| style.and_then(value_text))
        .or_else(|| def.default.clone())
}

impl Document {
    /// The field definitions, in the order they were added.
    #[must_use]
    pub fn own_fields(&self) -> &[FieldDef] {
        &self.state.own_fields
    }

    /// Adds a field definition.
    ///
    /// # Errors
    /// Returns why the definition is not valid; nothing is added then.
    pub fn add_own_field(&mut self, def: FieldDef) -> Result<(), String> {
        validate(&self.state.own_fields, &def)?;
        self.state.own_fields.push(def);
        Ok(())
    }

    /// Sets (or with `None`, clears) an object's own value for field `name`.
    ///
    /// # Errors
    /// Returns why the value is refused: no such field, a value its kind does not hold, no such
    /// object, or an object the field does not belong to.
    pub fn set_object_field(
        &mut self,
        id: u64,
        name: &str,
        value: Option<&str>,
    ) -> Result<(), String> {
        let def = self.field_named(name)?.clone();
        if let Some(value) = value {
            def.kind.check(value)?;
        }
        let index = self
            .state
            .objects
            .iter()
            .position(|o| o.id == id)
            .ok_or_else(|| format!("there is no object {id}"))?;
        let Shape::Opo(opo) = &mut std::sync::Arc::make_mut(&mut self.state.objects[index]).shape
        else {
            return Err(format!("object {id} has no fields"));
        };
        if !def.applies_to(&opo.opo_type) {
            return Err(format!("{} does not have the field {name}", opo.opo_type));
        }
        match value {
            Some(value) => opo
                .values
                .insert(name.to_owned(), Value::String(value.to_owned())),
            None => opo.values.remove(name),
        };
        Ok(())
    }

    /// Sets (or with `None`, clears) a style's value for field `name`.
    ///
    /// # Errors
    /// Returns why the value is refused: no such field, a value its kind does not hold, or no
    /// style of that kind and name.
    pub fn set_style_field(
        &mut self,
        kind: &str,
        style: &str,
        name: &str,
        value: Option<&str>,
    ) -> Result<(), String> {
        let def = self.field_named(name)?;
        if let Some(value) = value {
            def.kind.check(value)?;
        }
        let stored = self
            .state
            .object_styles
            .iter_mut()
            .find(|s| s.kind == kind && s.name == style)
            .ok_or_else(|| format!("there is no {kind} style called {style}"))?;
        match value {
            Some(value) => stored
                .values
                .insert(name.to_owned(), Value::String(value.to_owned())),
            None => stored.values.remove(name),
        };
        Ok(())
    }

    fn field_named(&self, name: &str) -> Result<&FieldDef, String> {
        self.state
            .own_fields
            .iter()
            .find(|f| f.name == name)
            .ok_or_else(|| format!("there is no field called {name}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object_styles::ObjectStyle;
    use crate::opo::OpoObject;
    use std::collections::BTreeMap;

    fn field(name: &str, kind: Kind) -> FieldDef {
        FieldDef {
            name: name.into(),
            category: String::new(),
            kind,
            objects: Vec::new(),
            default: None,
        }
    }

    #[test]
    fn each_kind_takes_only_the_values_it_holds() {
        assert!(Kind::Number.check("2.5").is_ok());
        assert!(Kind::Length.check("x").is_err());
        assert!(Kind::Area.check("12").is_ok());
        assert!(Kind::YesNo.check("yes").is_ok());
        assert!(Kind::YesNo.check("maybe").is_err());
        let choice = Kind::Choice(vec!["Oak".into(), "Ash".into()]);
        assert!(choice.check("Ash").is_ok());
        assert!(choice.check("Pine").is_err());
        assert!(Kind::Text.check("anything at all").is_ok());
    }

    #[test]
    fn a_definition_needs_a_free_name_options_and_a_valid_default() {
        let existing = vec![field("Finish", Kind::Text)];
        assert!(validate(&existing, &field("", Kind::Text)).is_err());
        assert!(validate(&existing, &field("finish", Kind::Text)).is_err());
        assert!(validate(&existing, &field("Choice", Kind::Choice(Vec::new()))).is_err());
        let mut bad_default = field("Count", Kind::Number);
        bad_default.default = Some("many".into());
        assert!(validate(&existing, &bad_default).is_err());
        let mut good_default = field("Count", Kind::Number);
        good_default.default = Some("3".into());
        assert!(validate(&existing, &good_default).is_ok());
    }

    #[test]
    fn a_field_belongs_to_every_object_unless_it_names_kinds() {
        let mut only_columns = field("Finish", Kind::Text);
        only_columns.objects = vec!["IfcColumn".into()];
        assert!(only_columns.applies_to("IfcColumn"));
        assert!(!only_columns.applies_to("IfcBeam"));
        assert!(field("Note", Kind::Text).applies_to("IfcBeam"));
    }

    #[test]
    fn the_object_value_wins_then_the_style_then_the_default() {
        let mut def = field("Finish", Kind::Text);
        def.default = Some("Paint".into());
        let object = Value::String("Oak".into());
        let style = Value::String("Ash".into());
        assert_eq!(
            shown(&def, Some(&object), Some(&style)).as_deref(),
            Some("Oak")
        );
        assert_eq!(shown(&def, None, Some(&style)).as_deref(), Some("Ash"));
        assert_eq!(shown(&def, None, None).as_deref(), Some("Paint"));
        assert_eq!(shown(&field("Bare", Kind::Text), None, None), None);
    }

    #[test]
    fn an_empty_object_value_falls_through_to_the_style() {
        let def = field("Finish", Kind::Text);
        let empty = Value::String(String::new());
        let style = Value::String("Ash".into());
        assert_eq!(
            shown(&def, Some(&empty), Some(&style)).as_deref(),
            Some("Ash")
        );
    }

    fn column_document() -> (Document, u64) {
        let mut doc = Document::default();
        let mut column = OpoObject::new("IfcColumn");
        column.values.insert("width".into(), Value::from(300.0));
        let id = doc.add_opo(column);
        (doc, id)
    }

    #[test]
    fn a_value_set_on_an_object_is_kept_in_its_opo_values() {
        let (mut doc, id) = column_document();
        doc.add_own_field(field("Finish", Kind::Text)).unwrap();
        doc.set_object_field(id, "Finish", Some("Oak")).unwrap();
        let Shape::Opo(opo) = &doc.state().objects[0].shape else {
            panic!("an OPO object");
        };
        assert_eq!(opo.values.get("Finish"), Some(&Value::String("Oak".into())));
        doc.set_object_field(id, "Finish", None).unwrap();
        let Shape::Opo(opo) = &doc.state().objects[0].shape else {
            panic!("an OPO object");
        };
        assert!(!opo.values.contains_key("Finish"));
    }

    #[test]
    fn a_value_refused_by_its_kind_or_object_is_not_set() {
        let (mut doc, id) = column_document();
        doc.add_own_field(field("Count", Kind::Number)).unwrap();
        assert!(doc.set_object_field(id, "Count", Some("many")).is_err());
        assert!(doc.set_object_field(id, "Missing", Some("1")).is_err());
        assert!(doc.set_object_field(999, "Count", Some("1")).is_err());
        let mut beams_only = field("Span", Kind::Length);
        beams_only.objects = vec!["IfcBeam".into()];
        doc.add_own_field(beams_only).unwrap();
        assert!(doc.set_object_field(id, "Span", Some("4000")).is_err());
    }

    #[test]
    fn a_value_set_on_a_style_is_kept_in_its_values() {
        let (mut doc, _) = column_document();
        doc.add_own_field(field("Finish", Kind::Text)).unwrap();
        doc.add_object_style(ObjectStyle {
            kind: "column".into(),
            name: "Round".into(),
            sizes: Vec::new(),
            layers: Vec::new(),
            next_layer_id: 0,
            values: BTreeMap::new(),
            extra: BTreeMap::new(),
        });
        doc.set_style_field("column", "Round", "Finish", Some("Ash"))
            .unwrap();
        let style = doc
            .object_styles()
            .iter()
            .find(|s| s.name == "Round")
            .unwrap();
        assert_eq!(
            style.values.get("Finish"),
            Some(&Value::String("Ash".into()))
        );
        assert!(
            doc.set_style_field("column", "Square", "Finish", Some("Ash"))
                .is_err()
        );
    }
}
