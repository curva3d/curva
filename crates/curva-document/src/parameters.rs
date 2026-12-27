//! Custom parameters: a named value a user adds to a kind of object or to single objects, with a
//! type and a default. The value is kept in the object's `values` under `custom:<name>`, so it is
//! copied and saved with the object as its other values are. This module checks the type and the
//! name; the Properties rows, table columns, tags, IFC property sets and `.3dm` come on top of it.

use serde_json::{Map, Value, json};

/// The prefix of a custom parameter's key in an object's `values`.
pub const PREFIX: &str = "custom:";

/// What a custom parameter holds.
#[derive(Clone, Debug, PartialEq)]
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
#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    /// The name shown in Properties and in tables.
    pub name: String,
    /// What the value holds.
    pub kind: ParamType,
    /// The value an object holds until it is set.
    pub default: Value,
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
    /// as written in the list.
    pub fn parse(&self, text: &str) -> Option<Value> {
        let text = text.trim();
        match self {
            Self::Text => Some(json!(text)),
            Self::Number => number(text),
            Self::Length | Self::Area => {
                number(text).filter(|v| v.as_f64().is_some_and(|n| n >= 0.0))
            }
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
        let default = kind.parse(default).ok_or(ParamError::Value)?;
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

    /// Sets the value from text the user typed. A text that does not fit the type is refused and
    /// `values` is left as it was.
    ///
    /// # Errors
    ///
    /// [`ParamError::Value`] when the text does not fit the type.
    pub fn set(&self, values: &mut Map<String, Value>, text: &str) -> Result<(), ParamError> {
        let value = self.kind.parse(text).ok_or(ParamError::Value)?;
        values.insert(self.key(), value);
        Ok(())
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
}
