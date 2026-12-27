//! Custom parameters: a named value a user adds to a kind of object or to single objects, with a
//! type and a default. The value is kept in the object's `values` under `custom:<name>`, so it is
//! copied and saved with the object as its other values are. This module checks the type and the
//! name; the Properties rows, table columns, tags, IFC property sets and `.3dm` come on top of it.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// The prefix of a custom parameter's key in an object's `values`.
pub const PREFIX: &str = "custom:";

/// What a custom parameter holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ParamType {
    /// Any text.
    Text,
    /// A number of any sign.
    Number,
    /// A length, zero or more, in the model's unit.
    Length,
    /// An area, zero or more, in the model's unit squared.
    Area,
    /// Yes or no.
    YesNo,
    /// One of these choices, in the order given.
    List(Vec<String>),
}

/// A custom parameter: its name, its type and its default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parameter {
    /// The name shown in Properties and in tables.
    pub name: String,
    /// What the value holds.
    pub kind: ParamType,
    /// The value an object holds until it is set.
    pub default: Value,
}

/// A definition in the file: a parameter and the class of object it is added to (an IFC class
/// or an OPO type, such as `IfcWall`). A new object of that class gets the parameter with its
/// default; the definition is kept with the file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomDef {
    /// The object class the parameter belongs to.
    pub class: String,
    /// The parameter itself.
    pub parameter: Parameter,
}

/// Why a parameter, a name, a choice list or a value is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamError {
    /// The name is empty or contains a colon, which the key prefix needs.
    Name,
    /// The value does not fit the type.
    Value,
    /// A list has no choices, a choice is blank, or a choice is repeated.
    Choices,
}

/// A number, when the text is one and finite.
fn number(text: &str) -> Option<Value> {
    text.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .map(|n| json!(n))
}

impl ParamType {
    /// Reads text the user typed as a value of this type, or `None` when it does not fit. Text
    /// is trimmed; a list picks its choice whatever the case of the text, and gives the choice
    /// as written in the list. The text is read in a metre model, where a typed length is in
    /// metres; see [`ParamType::parse_in`] for other units.
    pub fn parse(&self, text: &str) -> Option<Value> {
        self.parse_in(text, 1.0)
    }

    /// As [`ParamType::parse`], for a model whose unit is `metres_per_unit` metres. A typed length
    /// or area is in the model's unit and is stored in metres and square metres, as the objects'
    /// other values are, so it stays right when the unit changes or the object is pasted into
    /// another file.
    pub fn parse_in(&self, text: &str, metres_per_unit: f64) -> Option<Value> {
        let text = text.trim();
        match self {
            Self::Text => Some(json!(text)),
            Self::Number => number(text),
            Self::Length => number(text)
                .filter(|v| v.as_f64().is_some_and(|n| n >= 0.0))
                .and_then(|v| v.as_f64())
                .map(|n| json!(n * metres_per_unit)),
            Self::Area => number(text)
                .filter(|v| v.as_f64().is_some_and(|n| n >= 0.0))
                .and_then(|v| v.as_f64())
                .map(|n| json!(n * metres_per_unit * metres_per_unit)),
            Self::YesNo => match text.to_lowercase().as_str() {
                "yes" | "y" | "true" => Some(json!(true)),
                "no" | "n" | "false" => Some(json!(false)),
                _ => None,
            },
            Self::List(choices) => choices
                .iter()
                .find(|choice| choice.eq_ignore_ascii_case(text))
                .map(|choice| json!(choice)),
        }
    }
}

impl Parameter {
    /// A parameter, checked. The name is trimmed and may not be empty or hold a colon. A list
    /// needs choices that are not blank and not repeated, ignoring case. The default is read as
    /// the type reads text, so it must fit the type.
    ///
    /// # Errors
    ///
    /// [`ParamError::Name`], [`ParamError::Choices`] or [`ParamError::Value`] for the first thing
    /// that does not hold.
    pub fn new(name: &str, kind: ParamType, default: &str) -> Result<Self, ParamError> {
        Self::new_in(name, kind, default, 1.0)
    }

    /// As [`Parameter::new`], for a model whose unit is `metres_per_unit` metres, so a default
    /// length or area is typed in the model's unit and stored in metres.
    ///
    /// # Errors
    ///
    /// As [`Parameter::new`].
    pub fn new_in(
        name: &str,
        kind: ParamType,
        default: &str,
        metres_per_unit: f64,
    ) -> Result<Self, ParamError> {
        let name = name.trim();
        if name.is_empty() || name.contains(':') {
            return Err(ParamError::Name);
        }
        if let ParamType::List(choices) = &kind {
            let blank = choices.iter().any(|c| c.trim().is_empty());
            let repeated = choices.iter().enumerate().any(|(i, c)| {
                choices[..i]
                    .iter()
                    .any(|earlier| earlier.eq_ignore_ascii_case(c))
            });
            if choices.is_empty() || blank || repeated {
                return Err(ParamError::Choices);
            }
        }
        let default = kind
            .parse_in(default, metres_per_unit)
            .ok_or(ParamError::Value)?;
        Ok(Self {
            name: name.to_owned(),
            kind,
            default,
        })
    }

    /// The key this parameter's value is kept under in an object's `values`.
    pub fn key(&self) -> String {
        format!("{PREFIX}{}", self.name)
    }

    /// Sets the value from text the user typed, in a metre model. A text that does not fit the
    /// type is refused and `values` is left as it was.
    ///
    /// # Errors
    ///
    /// [`ParamError::Value`] when the text does not fit the type.
    pub fn set(&self, values: &mut Map<String, Value>, text: &str) -> Result<(), ParamError> {
        self.set_in(values, text, 1.0)
    }

    /// As [`Parameter::set`], for a model whose unit is `metres_per_unit` metres.
    ///
    /// # Errors
    ///
    /// [`ParamError::Value`] when the text does not fit the type.
    pub fn set_in(
        &self,
        values: &mut Map<String, Value>,
        text: &str,
        metres_per_unit: f64,
    ) -> Result<(), ParamError> {
        let value = self
            .kind
            .parse_in(text, metres_per_unit)
            .ok_or(ParamError::Value)?;
        values.insert(self.key(), value);
        Ok(())
    }

    /// The stored value shown in the model's unit: a length or area in metres is divided back into
    /// the model's unit (and square unit), so the number shown is the one typed. Other types are
    /// shown as stored.
    pub fn shown(&self, values: &Map<String, Value>, metres_per_unit: f64) -> Value {
        let stored = self.value(values);
        match (&self.kind, stored.as_f64()) {
            (ParamType::Length, Some(n)) => json!(tidy(n / metres_per_unit)),
            (ParamType::Area, Some(n)) => json!(tidy(n / (metres_per_unit * metres_per_unit))),
            _ => stored,
        }
    }

    /// The value an object holds for this parameter, or the default while it holds none.
    pub fn value(&self, values: &Map<String, Value>) -> Value {
        values
            .get(&self.key())
            .cloned()
            .unwrap_or_else(|| self.default.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> ParamType {
        ParamType::List(vec!["Glass".into(), "Timber".into()])
    }

    #[test]
    fn a_number_takes_any_sign_and_refuses_what_is_not_finite() {
        assert_eq!(ParamType::Number.parse(" -3.5 "), Some(json!(-3.5)));
        assert_eq!(ParamType::Number.parse("abc"), None);
        assert_eq!(ParamType::Number.parse("inf"), None);
        assert_eq!(ParamType::Number.parse("NaN"), None);
    }

    #[test]
    fn a_length_and_an_area_are_zero_or_more() {
        assert_eq!(ParamType::Length.parse("0"), Some(json!(0.0)));
        assert_eq!(ParamType::Length.parse("2.4"), Some(json!(2.4)));
        assert_eq!(ParamType::Length.parse("-1"), None);
        assert_eq!(ParamType::Area.parse("-0.5"), None);
        assert_eq!(ParamType::Area.parse("12"), Some(json!(12.0)));
    }

    #[test]
    fn yes_and_no_read_in_either_case_and_other_text_is_refused() {
        assert_eq!(ParamType::YesNo.parse("Yes"), Some(json!(true)));
        assert_eq!(ParamType::YesNo.parse("n"), Some(json!(false)));
        assert_eq!(ParamType::YesNo.parse("maybe"), None);
    }

    #[test]
    fn a_list_picks_its_choice_whatever_the_case_and_gives_it_as_written() {
        assert_eq!(list().parse("timber"), Some(json!("Timber")));
        assert_eq!(list().parse(" GLASS "), Some(json!("Glass")));
        assert_eq!(list().parse("Steel"), None);
    }

    #[test]
    fn text_is_trimmed_and_a_name_with_a_colon_or_no_name_is_refused() {
        assert_eq!(
            ParamType::Text.parse("  Fire rated  "),
            Some(json!("Fire rated"))
        );
        assert_eq!(
            Parameter::new("  ", ParamType::Text, ""),
            Err(ParamError::Name)
        );
        assert_eq!(
            Parameter::new("custom:x", ParamType::Text, ""),
            Err(ParamError::Name)
        );
        assert_eq!(
            Parameter::new(" Fire rating ", ParamType::Text, "EI60").map(|p| p.name),
            Ok("Fire rating".to_owned())
        );
    }

    #[test]
    fn a_list_needs_choices_that_are_not_blank_or_repeated() {
        assert_eq!(
            Parameter::new("Finish", ParamType::List(vec![]), ""),
            Err(ParamError::Choices)
        );
        assert_eq!(
            Parameter::new("Finish", ParamType::List(vec!["A".into(), " ".into()]), "A"),
            Err(ParamError::Choices)
        );
        assert_eq!(
            Parameter::new("Finish", ParamType::List(vec!["A".into(), "a".into()]), "A"),
            Err(ParamError::Choices)
        );
    }

    #[test]
    fn a_default_that_does_not_fit_its_type_is_refused() {
        assert_eq!(
            Parameter::new("Area", ParamType::Area, "-4"),
            Err(ParamError::Value)
        );
        let p = Parameter::new("Finish", list(), "timber").unwrap();
        assert_eq!(p.default, json!("Timber"));
    }

    #[test]
    fn a_value_is_the_default_until_it_is_set_and_then_what_was_set() {
        let p = Parameter::new("Fire rating", ParamType::Text, "EI60").unwrap();
        let mut values = Map::new();
        assert_eq!(p.value(&values), json!("EI60"));
        p.set(&mut values, "EI90").unwrap();
        assert_eq!(values.get("custom:Fire rating"), Some(&json!("EI90")));
        assert_eq!(p.value(&values), json!("EI90"));
    }

    #[test]
    fn a_value_that_does_not_fit_is_refused_and_leaves_the_object_as_it_was() {
        let p = Parameter::new("Load bearing", ParamType::YesNo, "no").unwrap();
        let mut values = Map::new();
        p.set(&mut values, "yes").unwrap();
        assert_eq!(p.set(&mut values, "perhaps"), Err(ParamError::Value));
        assert_eq!(p.value(&values), json!(true));
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_length_typed_in_a_millimetre_model_is_stored_in_metres_and_shown_in_millimetres() {
        let p = Parameter::new("Sill height", ParamType::Length, "0").unwrap();
        let mut values = Map::new();
        p.set_in(&mut values, "2400", 0.001).unwrap();
        let stored = values["custom:Sill height"].as_f64().unwrap();
        assert!(close(stored, 2.4), "{stored}");
        let shown = p.shown(&values, 0.001).as_f64().unwrap();
        assert!(close(shown, 2400.0), "{shown}");
    }

    #[test]
    fn an_area_typed_in_a_millimetre_model_is_stored_in_square_metres() {
        // 1 mm2 is 1e-6 m2, so 12 000 000 mm2 is 12 m2.
        let mut values = Map::new();
        let p = Parameter::new("Floor area", ParamType::Area, "0").unwrap();
        p.set_in(&mut values, "12000000", 0.001).unwrap();
        let stored = values["custom:Floor area"].as_f64().unwrap();
        assert!(close(stored, 12.0), "{stored}");
        let shown = p.shown(&values, 0.001).as_f64().unwrap();
        assert!(close(shown, 12_000_000.0), "{shown}");
    }

    #[test]
    fn the_same_length_reads_the_same_in_a_metre_model_and_survives_a_change_of_unit() {
        let p = Parameter::new("Sill height", ParamType::Length, "0").unwrap();
        let mut metres = Map::new();
        p.set_in(&mut metres, "2.4", 1.0).unwrap();
        let mut millimetres = Map::new();
        p.set_in(&mut millimetres, "2400", 0.001).unwrap();
        let (a, b) = (
            metres["custom:Sill height"].as_f64().unwrap(),
            millimetres["custom:Sill height"].as_f64().unwrap(),
        );
        assert!(close(a, b), "{a} {b}");
        // Shown in a millimetre model it reads 2400; in a metre model it reads 2.4.
        assert!(close(p.shown(&metres, 0.001).as_f64().unwrap(), 2400.0));
        assert!(close(p.shown(&metres, 1.0).as_f64().unwrap(), 2.4));
    }

    #[test]
    fn a_number_is_not_converted_by_the_unit() {
        let p = Parameter::new("Count", ParamType::Number, "0").unwrap();
        let mut values = Map::new();
        p.set_in(&mut values, "5", 0.001).unwrap();
        assert_eq!(p.shown(&values, 0.001), json!(5.0));
    }
}

#[cfg(test)]
mod default_unit_tests {
    use super::*;

    #[test]
    fn a_length_default_typed_in_a_millimetre_model_is_stored_in_metres() {
        let p = Parameter::new_in("Sill height", ParamType::Length, "900", 0.001).unwrap();
        let stored = p.default.as_f64().unwrap();
        assert!((stored - 0.9).abs() < 1e-9, "{stored}");
        let shown = p.shown(&Map::new(), 0.001).as_f64().unwrap();
        assert!((shown - 900.0).abs() < 1e-6, "{shown}");
    }
}

/// Adds a definition for `class`, refused when the class already has a parameter of that name
/// (ignoring case). Objects of the class read the default until they set their own value.
///
/// # Errors
///
/// [`ParamError::Name`] when the class already has a parameter of this name.
pub fn define(
    defs: &mut Vec<CustomDef>,
    class: &str,
    parameter: Parameter,
) -> Result<(), ParamError> {
    if defs
        .iter()
        .any(|d| d.class == class && d.parameter.name.eq_ignore_ascii_case(&parameter.name))
    {
        return Err(ParamError::Name);
    }
    defs.push(CustomDef {
        class: class.to_owned(),
        parameter,
    });
    Ok(())
}

/// A number as it is shown: to nine decimals, so that a length stored in metres and shown in
/// millimetres reads 2400 and not 2400.0000000000005.
fn tidy(n: f64) -> f64 {
    (n * 1e9).round() / 1e9
}

/// A definition that came in from a file under another name, because the model already had a
/// parameter of that name with another kind. Its values on the objects follow it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rename {
    /// The class of object it belongs to.
    pub class: String,
    /// The name the file gave it.
    pub from: String,
    /// The name it was given in the model.
    pub to: String,
}

/// Merges the definitions of an imported file into the model's. The same class, name and kind is
/// one definition, and the model's stays. The same name with another kind is a new definition with
/// the next free number after its name ("Fire rating 2"), returned as a [`Rename`]. Any other is
/// added as it is.
pub fn merge(defs: &mut Vec<CustomDef>, incoming: Vec<CustomDef>) -> Vec<Rename> {
    let mut renames = Vec::new();
    for def in incoming {
        let same = defs
            .iter()
            .find(|d| {
                d.class == def.class && d.parameter.name.eq_ignore_ascii_case(&def.parameter.name)
            })
            .map(|d| d.parameter.kind == def.parameter.kind);
        match same {
            Some(true) => {}
            Some(false) => {
                let to = free_name(defs, &def.class, &def.parameter.name);
                renames.push(Rename {
                    class: def.class.clone(),
                    from: def.parameter.name.clone(),
                    to: to.clone(),
                });
                let mut parameter = def.parameter;
                parameter.name = to;
                defs.push(CustomDef {
                    class: def.class,
                    parameter,
                });
            }
            None => defs.push(def),
        }
    }
    renames
}

/// The first `name 2`, `name 3`, … that `class` has no parameter of.
fn free_name(defs: &[CustomDef], class: &str, name: &str) -> String {
    (2..)
        .map(|n| format!("{name} {n}"))
        .find(|candidate| {
            !defs
                .iter()
                .any(|d| d.class == class && d.parameter.name.eq_ignore_ascii_case(candidate))
        })
        .unwrap_or_else(|| name.to_owned())
}

/// Moves the values of renamed parameters to their new names on the objects of their class.
pub fn follow_renames(state: &mut crate::state::State, renames: &[Rename]) {
    for rename in renames {
        let from = format!("{PREFIX}{}", rename.from);
        let to = format!("{PREFIX}{}", rename.to);
        for object in &mut state.objects {
            let holds = matches!(&object.shape, crate::Shape::Opo(o)
                if o.opo_type == rename.class && o.values.contains_key(&from));
            if holds {
                let object = std::sync::Arc::make_mut(object);
                if let crate::Shape::Opo(o) = &mut object.shape
                    && let Some(value) = o.values.remove(&from)
                {
                    o.values.insert(to.clone(), value);
                }
            }
        }
    }
}

/// Removes the definition of `name` for `class`, and tells whether there was one.
pub fn remove(defs: &mut Vec<CustomDef>, class: &str, name: &str) -> bool {
    let before = defs.len();
    defs.retain(|d| !(d.class == class && d.parameter.name.eq_ignore_ascii_case(name)));
    defs.len() != before
}

#[cfg(test)]
mod definition_tests {
    use super::*;

    #[test]
    fn a_class_cannot_have_two_parameters_of_one_name() {
        let mut defs = Vec::new();
        let p = Parameter::new("Fire rating", ParamType::Text, "EI60").unwrap();
        define(&mut defs, "IfcWall", p.clone()).unwrap();
        assert_eq!(
            define(&mut defs, "IfcWall", p.clone()),
            Err(ParamError::Name)
        );
        // Another class may have a parameter of the same name.
        define(&mut defs, "IfcSlab", p).unwrap();
        assert_eq!(defs.len(), 2);
    }

    #[test]
    fn a_definition_is_removed_by_class_and_name() {
        let mut defs = Vec::new();
        let p = Parameter::new("Fire rating", ParamType::Text, "EI60").unwrap();
        define(&mut defs, "IfcWall", p).unwrap();
        assert!(!remove(&mut defs, "IfcSlab", "Fire rating"));
        assert!(remove(&mut defs, "IfcWall", "fire rating"));
        assert!(defs.is_empty());
    }

    #[test]
    fn a_definition_survives_a_save_and_load() {
        let mut defs = Vec::new();
        let p = Parameter::new(
            "Finish",
            ParamType::List(vec!["Glass".into(), "Timber".into()]),
            "timber",
        )
        .unwrap();
        define(&mut defs, "IfcWall", p).unwrap();
        let text = serde_json::to_string(&defs).unwrap();
        let back: Vec<CustomDef> = serde_json::from_str(&text).unwrap();
        assert_eq!(back, defs);
    }

    #[test]
    fn a_new_object_reads_the_default_until_it_sets_its_own_value() {
        let p = Parameter::new("Fire rating", ParamType::Text, "EI60").unwrap();
        let fresh = Map::new();
        assert_eq!(p.value(&fresh), json!("EI60"));
    }

    fn def(class: &str, name: &str, kind: ParamType, default: &str) -> CustomDef {
        CustomDef {
            class: class.to_owned(),
            parameter: Parameter::new(name, kind, default).unwrap(),
        }
    }

    #[test]
    fn merging_keeps_one_definition_for_the_same_class_name_and_kind() {
        let mut defs = vec![def("IfcWall", "Fire rating", ParamType::Text, "A")];
        let renames = merge(
            &mut defs,
            vec![def("IfcWall", "fire RATING", ParamType::Text, "B")],
        );
        assert!(renames.is_empty());
        assert_eq!(defs.len(), 1);
    }

    #[test]
    fn a_parameter_of_another_kind_under_the_same_name_comes_in_numbered() {
        let mut defs = vec![def("IfcWall", "Fire rating", ParamType::Text, "A")];
        let renames = merge(
            &mut defs,
            vec![def("IfcWall", "Fire rating", ParamType::Number, "0")],
        );
        assert_eq!(
            renames,
            vec![Rename {
                class: "IfcWall".to_owned(),
                from: "Fire rating".to_owned(),
                to: "Fire rating 2".to_owned(),
            }]
        );
        assert_eq!(defs.len(), 2);
        assert_eq!(defs[1].parameter.name, "Fire rating 2");
        assert_eq!(defs[1].parameter.kind, ParamType::Number);
        // Another class with the same name is not the same parameter.
        let other = merge(
            &mut defs,
            vec![def("IfcSlab", "Fire rating", ParamType::Number, "0")],
        );
        assert!(other.is_empty());
    }

    #[test]
    fn a_renamed_parameter_keeps_its_value_on_the_objects_of_its_class() {
        let mut doc = crate::Document::default();
        let wall = doc.add_opo(crate::opo::OpoObject::new("IfcWall"));
        doc.edit_opo(wall, |o| {
            o.values.insert("custom:Fire rating".to_owned(), json!("C"));
        });
        doc.follow_parameter_renames(&[Rename {
            class: "IfcWall".to_owned(),
            from: "Fire rating".to_owned(),
            to: "Fire rating 2".to_owned(),
        }]);
        let values = &doc.opo_object(wall).unwrap().values;
        assert_eq!(values.get("custom:Fire rating 2"), Some(&json!("C")));
        assert!(!values.contains_key("custom:Fire rating"));
    }

    #[test]
    fn a_copy_keeps_the_values_of_its_parameters() {
        let mut doc = crate::Document::default();
        let wall = doc.add_opo(crate::opo::OpoObject::new("IfcWall"));
        doc.edit_opo(wall, |o| {
            o.values.insert("custom:Fire rating".to_owned(), json!("C"));
        });
        let copies = doc.copy(&[wall], [5.0, 0.0, 0.0]);
        assert_eq!(copies.len(), 1);
        let copied = doc.opo_object(copies[0]).unwrap();
        assert_eq!(copied.values.get("custom:Fire rating"), Some(&json!("C")));
    }

    /// A length typed in a millimetre model and in a metre model reads back as typed.
    #[test]
    fn a_length_reads_back_as_typed_in_a_millimetre_and_a_metre_model() {
        let sill = Parameter::new("Sill", ParamType::Length, "0").unwrap();
        let mut values = Map::new();
        sill.set_in(&mut values, "2400", 0.001).unwrap();
        assert_eq!(sill.shown(&values, 0.001).as_f64(), Some(2400.0));
        sill.set_in(&mut values, "2.4", 1.0).unwrap();
        assert_eq!(sill.shown(&values, 1.0).as_f64(), Some(2.4));
    }
}

impl crate::Document {
    /// Defines a parameter for `class` in the file, refused when the class already has one of that
    /// name. The definition is part of the file's state, so undo takes it back with the command.
    ///
    /// # Errors
    ///
    /// [`ParamError::Name`] when the class already has a parameter of this name.
    pub fn define_custom_parameter(
        &mut self,
        class: &str,
        parameter: Parameter,
    ) -> Result<(), ParamError> {
        define(&mut self.state.custom_parameters, class, parameter)
    }

    /// Removes the definition of `name` for `class`, and tells whether there was one.
    pub fn remove_custom_parameter(&mut self, class: &str, name: &str) -> bool {
        remove(&mut self.state.custom_parameters, class, name)
    }

    /// Moves the values of renamed parameters to their new names on the objects of their class.
    pub fn follow_parameter_renames(&mut self, renames: &[Rename]) {
        follow_renames(&mut self.state, renames);
    }

    /// The parameters defined for `class`, in the order they were defined.
    pub fn custom_parameters_of(&self, class: &str) -> Vec<&Parameter> {
        self.state
            .custom_parameters
            .iter()
            .filter(|d| d.class == class)
            .map(|d| &d.parameter)
            .collect()
    }
}

impl crate::Document {
    /// The objects of `class` that hold a value for the parameter `name`.
    pub fn custom_parameter_holders(&self, class: &str, name: &str) -> usize {
        let key = format!("{PREFIX}{name}");
        self.state
            .objects
            .iter()
            .filter(|o| {
                matches!(&o.shape, crate::Shape::Opo(op) if op.opo_type == class && op.values.contains_key(&key))
            })
            .count()
    }

    /// Renames the parameter `old` of `class`, and the value key of every object of the class that
    /// holds one, so they keep their values. Refused when the new name is empty, has a colon, or is
    /// taken by another parameter of the class. Returns how many objects were renamed.
    ///
    /// # Errors
    ///
    /// [`ParamError::Name`] for a bad or taken new name, or when `old` is not defined for `class`.
    pub fn rename_custom_parameter(
        &mut self,
        class: &str,
        old: &str,
        new: &str,
    ) -> Result<usize, ParamError> {
        let new = new.trim();
        if new.is_empty() || new.contains(':') {
            return Err(ParamError::Name);
        }
        let index = self
            .state
            .custom_parameters
            .iter()
            .position(|d| d.class == class && d.parameter.name.eq_ignore_ascii_case(old))
            .ok_or(ParamError::Name)?;
        let taken = self
            .state
            .custom_parameters
            .iter()
            .enumerate()
            .any(|(i, d)| {
                i != index && d.class == class && d.parameter.name.eq_ignore_ascii_case(new)
            });
        if taken {
            return Err(ParamError::Name);
        }
        let old_key = format!(
            "{PREFIX}{}",
            self.state.custom_parameters[index].parameter.name
        );
        let new_key = format!("{PREFIX}{new}");
        self.state.custom_parameters[index].parameter.name = new.to_owned();
        let ids: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|o| {
                matches!(&o.shape, crate::Shape::Opo(op) if op.opo_type == class && op.values.contains_key(&old_key))
            })
            .map(|o| o.id)
            .collect();
        for id in &ids {
            self.edit_opo(*id, |o| {
                if let Some(value) = o.values.remove(&old_key) {
                    o.values.insert(new_key.clone(), value);
                }
            });
        }
        Ok(ids.len())
    }

    /// Deletes the parameter `name` of `class`, and the value every object of the class holds for it.
    /// Returns how many objects lost a value.
    pub fn delete_custom_parameter(&mut self, class: &str, name: &str) -> usize {
        let key = format!("{PREFIX}{name}");
        let ids: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|o| {
                matches!(&o.shape, crate::Shape::Opo(op) if op.opo_type == class && op.values.contains_key(&key))
            })
            .map(|o| o.id)
            .collect();
        for id in &ids {
            self.edit_opo(*id, |o| {
                o.values.remove(&key);
            });
        }
        remove(&mut self.state.custom_parameters, class, name);
        ids.len()
    }
}

impl crate::Document {
    /// The words of a custom parameter of `opo` named `name`, in the model's unit, when the object's
    /// class defines one of that name; `None` otherwise, so a tag falls back to the object's own
    /// values. A length or area shows in the model's unit; yes/no shows as yes or no.
    pub fn custom_parameter_words(
        &self,
        opo: &crate::opo::OpoObject,
        name: &str,
    ) -> Option<String> {
        let parameter = self
            .custom_parameters_of(&opo.opo_type)
            .into_iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))?;
        let metres_per_unit = self.state.unit.millimetres() / 1000.0;
        Some(match parameter.shown(&opo.values, metres_per_unit) {
            Value::String(text) => text,
            Value::Bool(yes) => if yes { "yes" } else { "no" }.to_owned(),
            Value::Number(number) => match number.as_f64() {
                // Rounded to a millionth, so a value typed in millimetres shows as typed.
                Some(n) => ((n * 1e6).round() / 1e6).to_string(),
                None => number.to_string(),
            },
            Value::Null => String::new(),
            other => other.to_string(),
        })
    }
}

#[cfg(test)]
mod tag_tests {
    use crate::Document;
    use crate::Unit;
    use crate::opo::OpoObject;
    use crate::parameters::{ParamType, Parameter};
    use crate::tags::TagField;

    #[test]
    fn a_tag_of_a_custom_length_shows_it_in_the_model_unit() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Millimetres, false);
        let p = Parameter::new_in("Sill height", ParamType::Length, "0", 0.001).unwrap();
        doc.define_custom_parameter("IfcWall", p.clone()).unwrap();
        let wall = doc.add_opo(OpoObject::new("IfcWall"));
        doc.edit_opo(wall, |o| {
            p.set_in(&mut o.values, "2400", 0.001).unwrap();
        });
        assert_eq!(
            doc.tag_words(wall, &TagField::Parameter("Sill height".into())),
            "2400"
        );
    }
}
