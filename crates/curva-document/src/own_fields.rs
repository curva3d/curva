//! Own fields (note 32): named values the user defines, of a kind they choose, that objects and
//! styles carry. A field gets a fixed id when it is defined, and its value is kept under the key
//! `field:<id>` in the object's OPO values, or in its style's values. The key cannot clash with an
//! object's own inputs, and renaming a field keeps its values. Tags and schedules find the value by
//! that key and show the name. An object's own value wins over its style's, which wins over the
//! field's default. The definitions are kept as document text, as other document data is.

use crate::{Document, Shape};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The document text key the field definitions are kept under, as JSON.
pub const FIELDS_KEY: &str = ".curva.va.fields";
/// The start of the key a field's value is kept under.
pub const KEY_PREFIX: &str = "field:";

/// The key a field with `id` keeps its value under in OPO values and style values.
#[must_use]
pub fn key(id: u64) -> String {
    format!("{KEY_PREFIX}{id}")
}

/// Whether an OPO values key is a field's value rather than one of the object's own.
#[must_use]
pub fn is_field_key(key: &str) -> bool {
    key.starts_with(KEY_PREFIX)
}

/// The values without the fields' keys: what the object's geometry depends on, so a field's value
/// changing does not rebuild the object.
#[must_use]
pub fn without_fields(values: &Map<String, Value>) -> Map<String, Value> {
    values
        .iter()
        .filter(|(k, _)| !is_field_key(k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// The kind of style an OPO object takes its section from, by its OPO type; `None` for a type
/// with no style list. Each kind has its own list, so a wall and a column can share a name.
#[must_use]
pub fn style_kind_of(opo_type: &str) -> Option<&'static str> {
    match opo_type {
        "IfcColumn" => Some("column"),
        "IfcBeam" => Some("beam"),
        "IfcRoof" => Some("roof"),
        "IfcWall" => Some("wall"),
        "IfcSlab" => Some("slab"),
        _ => None,
    }
}

/// The style an OPO object takes, from its own list: the style named by its style reference, of
/// the kind its type takes.
#[must_use]
pub fn style_of<'a>(
    styles: &'a [crate::ObjectStyle],
    opo: &crate::opo::OpoObject,
) -> Option<&'a crate::ObjectStyle> {
    let name = opo.style.as_ref()?.name.as_str();
    let kind = style_kind_of(&opo.opo_type)?;
    styles.iter().find(|s| s.kind == kind && s.name == name)
}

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
    /// The id the value is kept under; fixed when the field is defined.
    pub id: u64,
    /// The name the field is called by.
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

/// The definitions as the document keeps them: the fields, and the id the next one gets.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stored {
    /// The id the next field receives.
    pub next: u64,
    /// The fields, in the order they were defined.
    pub fields: Vec<FieldDef>,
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

/// The id an own field's key stands for, if `key` is one (`field:<id>`).
#[must_use]
pub fn own_id(key: &str) -> Option<u64> {
    key.strip_prefix(KEY_PREFIX)?.parse().ok()
}

/// The value a field shows for an object: the object's own, else its style's, else the default.
#[must_use]
pub fn shown(def: &FieldDef, object: Option<&Value>, style: Option<&Value>) -> Option<String> {
    object
        .and_then(value_text)
        .or_else(|| style.and_then(value_text))
        .or_else(|| def.default.clone())
}

impl Document {
    /// The field definitions, in the order they were defined.
    #[must_use]
    pub fn own_fields(&self) -> Vec<FieldDef> {
        self.stored_fields().fields
    }

    fn stored_fields(&self) -> Stored {
        self.state()
            .document_text
            .get(FIELDS_KEY)
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default()
    }

    /// Adds a field definition and returns its id.
    ///
    /// # Errors
    /// Returns why the definition is not valid; nothing is added then.
    pub fn add_own_field(&mut self, mut def: FieldDef) -> Result<u64, String> {
        let mut stored = self.stored_fields();
        validate(&stored.fields, &def)?;
        def.id = stored.next;
        stored.next += 1;
        let id = def.id;
        stored.fields.push(def);
        let before = self.state.clone();
        self.write_fields(&stored);
        self.record_change(before);
        Ok(id)
    }

    /// Writes the definitions as they are, without recording an undo step.
    fn write_fields(&mut self, stored: &Stored) {
        let text = serde_json::to_string(stored).unwrap_or_default();
        self.set_document_text(FIELDS_KEY, &text);
    }

    /// Renames field `old` to `new`, as one undo step. Its values stay where they are, since they
    /// are kept under its id.
    ///
    /// # Errors
    /// Returns why the rename is refused: no such field, or the new name is not a free one.
    pub fn rename_own_field(&mut self, old: &str, new: &str) -> Result<(), String> {
        let mut stored = self.stored_fields();
        let at = stored
            .fields
            .iter()
            .position(|f| f.name == old)
            .ok_or_else(|| format!("there is no field called {old}"))?;
        let mut others = stored.fields.clone();
        others.remove(at);
        let mut def = stored.fields[at].clone();
        def.name = new.trim().to_owned();
        validate(&others, &def)?;
        stored.fields[at] = def;
        let before = self.state.clone();
        self.write_fields(&stored);
        self.record_change(before);
        Ok(())
    }

    /// Deletes field `name` and its values on every object and style, as one undo step.
    ///
    /// # Errors
    /// Returns why nothing is deleted: there is no field called `name`.
    pub fn remove_own_field(&mut self, name: &str) -> Result<(), String> {
        let mut stored = self.stored_fields();
        let at = stored
            .fields
            .iter()
            .position(|f| f.name == name)
            .ok_or_else(|| format!("there is no field called {name}"))?;
        let k = key(stored.fields.remove(at).id);
        let before = self.state.clone();
        for index in 0..self.state.objects.len() {
            let holds = matches!(&self.state.objects[index].shape, Shape::Opo(o) if o.values.contains_key(&k));
            if holds
                && let Shape::Opo(opo) =
                    &mut std::sync::Arc::make_mut(&mut self.state.objects[index]).shape
            {
                opo.values.remove(&k);
            }
        }
        for style in &mut self.state.object_styles {
            style.values.remove(&k);
        }
        self.write_fields(&stored);
        self.record_change(before);
        Ok(())
    }

    /// Sets (or with `None`, clears) the value of field `name` on each of `ids`, as one undo step.
    /// Objects the field does not belong to are left as they are and listed in the error.
    ///
    /// # Errors
    /// Returns why the value is refused: no such field or a value its kind does not hold. Nothing
    /// is changed then.
    pub fn set_object_fields(
        &mut self,
        ids: &[u64],
        name: &str,
        value: Option<&str>,
    ) -> Result<(), String> {
        let def = self.field_named(name)?;
        if let Some(value) = value {
            def.kind.check(value)?;
        }
        let before = self.state.clone();
        let mut refused = Vec::new();
        for &id in ids {
            let Some(index) = self.state.objects.iter().position(|o| o.id == id) else {
                refused.push(format!("object {id}"));
                continue;
            };
            let Shape::Opo(opo) =
                &mut std::sync::Arc::make_mut(&mut self.state.objects[index]).shape
            else {
                refused.push(format!("object {id}"));
                continue;
            };
            if !def.applies_to(&opo.opo_type) {
                refused.push(format!("object {id}"));
                continue;
            }
            put(&mut opo.values, &def, value);
        }
        self.record_change_with(before, ids);
        if refused.is_empty() {
            Ok(())
        } else {
            Err(format!("{name} is not set on {}", refused.join(", ")))
        }
    }

    /// Sets (or with `None`, clears) the value of field `name` on a style, as one undo step.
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
        let at = self
            .state
            .object_styles
            .iter()
            .position(|s| s.kind == kind && s.name == style)
            .ok_or_else(|| format!("there is no {kind} style called {style}"))?;
        let before = self.state.clone();
        put(&mut self.state.object_styles[at].values, &def, value);
        self.record_change(before);
        Ok(())
    }

    /// The text a `%<name>%` in a note shows for an object's own field `name`: the object's value,
    /// else its style's, else the field's default. `None` when there is no such field, or the
    /// object is not an OPO object, or nothing is set. The style is found by its name.
    #[must_use]
    pub fn own_field_text(&self, object: u64, name: &str) -> Option<String> {
        let def = self.own_fields().into_iter().find(|f| f.name == name)?;
        self.own_key_text(object, &key(def.id))
    }

    /// The text of the own field whose key is `key` (`field:<id>`) for an object, as a column of a
    /// schedule shows it: blank when the object does not have the field. `None` when `key` is not
    /// an own field key.
    #[must_use]
    pub fn own_key_text(&self, object: u64, key_text: &str) -> Option<String> {
        let id = own_id(key_text)?;
        let def = self.own_fields().into_iter().find(|f| f.id == id)?;
        let k = key(id);
        let opo = self
            .state()
            .objects
            .iter()
            .find(|o| o.id == object)
            .and_then(|o| match &o.shape {
                Shape::Opo(x) => Some(x),
                _ => None,
            })?;
        if !def.applies_to(&opo.opo_type) {
            return Some(String::new());
        }
        let style = style_of(&self.state().object_styles, opo);
        shown(
            &def,
            opo.values.get(&k),
            style.and_then(|s| s.values.get(&k)),
        )
    }

    fn field_named(&self, name: &str) -> Result<FieldDef, String> {
        self.own_fields()
            .into_iter()
            .find(|f| f.name == name)
            .ok_or_else(|| format!("there is no field called {name}"))
    }
}

/// Puts the value under the field's key, or takes it away when there is none.
fn put(values: &mut Map<String, Value>, def: &FieldDef, value: Option<&str>) {
    match value {
        Some(value) => values.insert(key(def.id), Value::String(value.to_owned())),
        None => values.remove(&key(def.id)),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object_styles::ObjectStyle;
    use crate::opo::OpoObject;
    use std::collections::BTreeMap;

    fn field(name: &str, kind: Kind) -> FieldDef {
        FieldDef {
            id: 0,
            name: name.into(),
            category: String::new(),
            kind,
            objects: Vec::new(),
            default: None,
        }
    }

    fn column_document() -> (Document, u64) {
        let mut doc = Document::default();
        let mut column = OpoObject::new("IfcColumn");
        column.values.insert("width".into(), Value::from(300.0));
        let id = doc.add_opo(column);
        (doc, id)
    }

    fn values_of(doc: &Document, id: u64) -> Map<String, Value> {
        match &doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
        {
            Shape::Opo(opo) => opo.values.clone(),
            _ => panic!("an OPO object"),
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
        let empty = Value::String(String::new());
        assert_eq!(
            shown(&def, Some(&empty), Some(&style)).as_deref(),
            Some("Ash")
        );
    }

    #[test]
    fn definitions_get_fixed_ids_and_renaming_keeps_the_value_key() {
        let (mut doc, _) = column_document();
        let first = doc.add_own_field(field("Finish", Kind::Text)).unwrap();
        let second = doc.add_own_field(field("Count", Kind::Number)).unwrap();
        assert_ne!(first, second);
        assert_eq!(doc.own_fields()[0].name, "Finish");
        assert_eq!(key(first), format!("field:{first}"));
        assert!(doc.add_own_field(field("finish", Kind::Text)).is_err());
    }

    #[test]
    fn a_field_named_like_an_input_is_harmless() {
        let (mut doc, id) = column_document();
        doc.add_own_field(field("width", Kind::Number)).unwrap();
        doc.set_object_fields(&[id], "width", Some("9")).unwrap();
        let values = values_of(&doc, id);
        assert_eq!(values.get("width"), Some(&Value::from(300.0)));
    }

    #[test]
    fn a_value_is_kept_under_the_field_key_and_cleared_again() {
        let (mut doc, id) = column_document();
        let fid = doc.add_own_field(field("Finish", Kind::Text)).unwrap();
        doc.set_object_fields(&[id], "Finish", Some("Oak")).unwrap();
        assert_eq!(
            values_of(&doc, id).get(&key(fid)),
            Some(&Value::String("Oak".into()))
        );
        doc.set_object_fields(&[id], "Finish", None).unwrap();
        assert!(!values_of(&doc, id).contains_key(&key(fid)));
    }

    #[test]
    fn a_field_value_does_not_change_the_fingerprint_that_drives_rebuilds() {
        let (mut doc, id) = column_document();
        doc.add_own_field(field("Finish", Kind::Text)).unwrap();
        let before = doc.opo_fingerprint(id);
        doc.set_object_fields(&[id], "Finish", Some("Oak")).unwrap();
        assert_eq!(doc.opo_fingerprint(id), before);
    }

    #[test]
    fn several_objects_take_a_value_in_one_undo_step() {
        let (mut doc, a) = column_document();
        let b = doc.add_opo(OpoObject::new("IfcColumn"));
        doc.add_own_field(field("Finish", Kind::Text)).unwrap();
        let steps = doc.undo_mark();
        doc.set_object_fields(&[a, b], "Finish", Some("Oak"))
            .unwrap();
        assert_eq!(doc.undo_mark(), steps + 1);
        assert!(
            values_of(&doc, b)
                .values()
                .any(|v| *v == Value::String("Oak".into()))
        );
    }

    #[test]
    fn a_kind_or_object_refused_changes_nothing() {
        let (mut doc, id) = column_document();
        doc.add_own_field(field("Count", Kind::Number)).unwrap();
        assert!(doc.set_object_fields(&[id], "Count", Some("many")).is_err());
        assert!(doc.set_object_fields(&[id], "Missing", Some("1")).is_err());
        let mut beams_only = field("Span", Kind::Length);
        beams_only.objects = vec!["IfcBeam".into()];
        doc.add_own_field(beams_only).unwrap();
        assert!(doc.set_object_fields(&[id], "Span", Some("4000")).is_err());
        assert!(!values_of(&doc, id).keys().any(|k| is_field_key(k)));
    }

    #[test]
    fn a_style_value_is_kept_under_its_key() {
        let (mut doc, _) = column_document();
        let fid = doc.add_own_field(field("Finish", Kind::Text)).unwrap();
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
            style.values.get(&key(fid)),
            Some(&Value::String("Ash".into()))
        );
        assert!(
            doc.set_style_field("column", "Square", "Finish", Some("Ash"))
                .is_err()
        );
    }
}

#[cfg(test)]
mod change_tests {
    use super::*;
    use crate::opo::OpoObject;

    fn text_field(name: &str) -> FieldDef {
        FieldDef {
            id: 0,
            name: name.into(),
            category: String::new(),
            kind: Kind::Text,
            objects: Vec::new(),
            default: None,
        }
    }

    #[test]
    fn renaming_a_field_keeps_its_value_and_is_one_undo_step() {
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new("IfcColumn"));
        doc.add_own_field(text_field("Finish")).unwrap();
        doc.set_object_fields(&[id], "Finish", Some("Oak")).unwrap();
        doc.rename_own_field("Finish", "Surface").unwrap();
        assert_eq!(doc.own_field_text(id, "Surface").as_deref(), Some("Oak"));
        assert_eq!(doc.own_field_text(id, "Finish"), None);
        assert!(doc.undo());
        assert_eq!(doc.own_field_text(id, "Finish").as_deref(), Some("Oak"));
    }

    #[test]
    fn a_rename_to_a_taken_name_is_refused() {
        let mut doc = Document::default();
        doc.add_own_field(text_field("Finish")).unwrap();
        doc.add_own_field(text_field("Surface")).unwrap();
        assert!(doc.rename_own_field("Finish", "surface").is_err());
        assert_eq!(doc.own_fields().len(), 2);
    }

    #[test]
    fn deleting_a_field_removes_its_values_and_undo_brings_them_back() {
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new("IfcColumn"));
        doc.add_own_field(text_field("Finish")).unwrap();
        doc.set_object_fields(&[id], "Finish", Some("Oak")).unwrap();
        doc.remove_own_field("Finish").unwrap();
        assert!(doc.own_fields().is_empty());
        assert_eq!(doc.own_field_text(id, "Finish"), None);
        assert!(doc.undo());
        assert_eq!(doc.own_fields().len(), 1);
        assert_eq!(doc.own_field_text(id, "Finish").as_deref(), Some("Oak"));
    }

    #[test]
    fn defining_a_field_is_an_undo_step() {
        let mut doc = Document::default();
        doc.add_own_field(text_field("Finish")).unwrap();
        assert!(doc.undo());
        assert!(doc.own_fields().is_empty());
    }

    #[test]
    fn a_note_text_finds_an_object_value_then_the_default() {
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new("IfcColumn"));
        let mut with_default = text_field("Finish");
        with_default.default = Some("Paint".into());
        doc.add_own_field(with_default).unwrap();
        assert_eq!(doc.own_field_text(id, "Finish").as_deref(), Some("Paint"));
        doc.set_object_fields(&[id], "Finish", Some("Oak")).unwrap();
        assert_eq!(doc.own_field_text(id, "Finish").as_deref(), Some("Oak"));
        assert_eq!(doc.own_field_text(id, "Missing"), None);
    }
}

#[cfg(test)]
mod kind_and_unit_tests {
    use super::*;
    use crate::object_styles::ObjectStyle;
    use crate::opo::{OpoObject, StyleRef};
    use crate::units::{Unit, format_area, parse_area};
    use std::collections::BTreeMap;

    fn style(kind: &str, name: &str, value: &str, field: u64) -> ObjectStyle {
        let mut values = BTreeMap::new();
        values.insert(key(field), Value::String(value.into()));
        ObjectStyle {
            kind: kind.into(),
            name: name.into(),
            sizes: Vec::new(),
            layers: Vec::new(),
            next_layer_id: 0,
            values,
            extra: BTreeMap::new(),
        }
    }

    #[test]
    fn a_wall_and_a_column_with_the_same_style_name_keep_their_own_values() {
        let mut doc = Document::default();
        let fid = doc
            .add_own_field(FieldDef {
                id: 0,
                name: "Finish".into(),
                category: String::new(),
                kind: Kind::Text,
                objects: Vec::new(),
                default: None,
            })
            .unwrap();
        doc.add_object_style(style("wall", "Std", "Brick", fid));
        doc.add_object_style(style("column", "Std", "Steel", fid));
        let mut wall = OpoObject::new("IfcWall");
        wall.style = Some(StyleRef {
            name: "Std".into(),
            size: None,
        });
        let mut column = OpoObject::new("IfcColumn");
        column.style = Some(StyleRef {
            name: "Std".into(),
            size: None,
        });
        let wall = doc.add_opo(wall);
        let column = doc.add_opo(column);
        assert_eq!(doc.own_field_text(wall, "Finish").as_deref(), Some("Brick"));
        assert_eq!(
            doc.own_field_text(column, "Finish").as_deref(),
            Some("Steel")
        );
    }

    #[test]
    fn style_kinds_follow_the_opo_type() {
        assert_eq!(style_kind_of("IfcColumn"), Some("column"));
        assert_eq!(style_kind_of("IfcBeam"), Some("beam"));
        assert_eq!(style_kind_of("IfcDoor"), None);
    }

    #[test]
    fn an_area_reads_back_in_the_document_unit_it_was_shown_in() {
        for unit in [Unit::Millimetres, Unit::Metres] {
            let text = format_area(12.5, unit);
            assert_eq!(parse_area(&text, unit), Some(12.5), "{text}");
        }
        assert_eq!(parse_area("12.5", Unit::Metres), Some(12.5));
        assert_eq!(parse_area("12.5 m²", Unit::Metres), Some(12.5));
        assert_eq!(parse_area("many m2", Unit::Metres), None);
    }
}
