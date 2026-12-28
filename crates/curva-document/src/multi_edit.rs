//! Editing several objects at once: the rows the selected objects share, and a value set for all
//! of them in one undo step. A value they differ in shows as [`Shared::Varies`]; a value set on
//! the selection refuses the objects it cannot take, and says why. Objects of different kinds
//! share only what they all have: a key only some hold is left out, and the layer shows only
//! when every object is on the same one.

use crate::Document;
use crate::Shape;
use crate::levels::OnLevel;
use crate::opo::OpoObject;
use serde_json::Value;

/// What a row shows for several objects: the value they share, or that they differ.
#[derive(Clone, Debug, PartialEq)]
pub enum Shared<T> {
    /// Every object has this value.
    Same(T),
    /// The objects have different values.
    Varies,
}

/// The value the items share, or that they vary. `None` for no items.
#[must_use]
pub fn shared<T: PartialEq + Clone>(mut items: impl Iterator<Item = T>) -> Option<Shared<T>> {
    let first = items.next()?;
    for item in items {
        if item != first {
            return Some(Shared::Varies);
        }
    }
    Some(Shared::Same(first))
}

/// The values rows the selected OPO objects share: a key every one of them holds, with the value
/// they share or that they vary in. A key only some hold is left out, as they do not share it.
#[must_use]
pub fn shared_values(objects: &[&OpoObject]) -> Vec<(String, Shared<Value>)> {
    let Some(first) = objects.first() else {
        return Vec::new();
    };
    let mut rows: Vec<(String, Shared<Value>)> = first
        .values
        .keys()
        .filter_map(|key| {
            let all: Option<Vec<&Value>> = objects.iter().map(|o| o.values.get(key)).collect();
            let value = shared(all?.into_iter().cloned())?;
            Some((key.clone(), value))
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows
}

/// The placement rows several objects share. The layer shows when the objects are all on one
/// layer, or vary; the level shows only when every object is an OPO object that stands on one
/// (a line or a solid has none, so it hides the row).
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// The layer they share, or that they vary.
    pub layer: Option<Shared<u64>>,
    /// The level they share, or that they vary; `None` when a selected object has no level.
    pub level: Option<Shared<Option<OnLevel>>>,
}

/// The placement rows of the objects `ids`. Ids that are not objects are left out.
#[must_use]
pub fn placement(doc: &Document, ids: &[u64]) -> Placement {
    let objects: Vec<_> = ids
        .iter()
        .filter_map(|id| doc.state().objects.iter().find(|o| o.id == *id))
        .collect();
    let layer = shared(objects.iter().map(|o| o.layer));
    let opos: Option<Vec<&OpoObject>> = objects
        .iter()
        .map(|o| match &o.shape {
            Shape::Opo(opo) => Some(opo),
            _ => None,
        })
        .collect();
    let level = opos.and_then(|opos| shared(opos.into_iter().map(|opo| opo.level)));
    Placement { layer, level }
}

/// Why an object was not changed by [`Document::set_many_value`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It is not an OPO object (a line, a solid or text), or it is not in the document.
    NotAnOpoObject,
    /// It holds a value of another kind under this key (a number where a yes or no is).
    OtherKind,
    /// Its type does not declare this setting, so it is not written.
    NotDeclared,
}

/// What a set-all does, or would do: how many objects take the value, and which are refused.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The objects that take the value.
    pub changed: usize,
    /// The objects that do not, each with its reason.
    pub refused: Vec<(u64, Refusal)>,
}

impl Report {
    /// How many were refused for each reason: `(not an OPO object, another kind)`.
    #[must_use]
    pub fn refused_counts(&self) -> (usize, usize) {
        let count = |reason| self.refused.iter().filter(|(_, r)| *r == reason).count();
        (count(Refusal::NotAnOpoObject), count(Refusal::OtherKind))
    }

    /// How many were refused because their type does not declare the setting.
    #[must_use]
    pub fn not_declared(&self) -> usize {
        self.refused
            .iter()
            .filter(|(_, r)| *r == Refusal::NotDeclared)
            .count()
    }
}

/// The type's default for a setting of an object, or `None` when the object's type does not
/// declare it. Supplied by the caller, which knows the library.
pub type DefaultOf<'a> = dyn Fn(&OpoObject) -> Option<Value> + 'a;

/// The kind of a JSON value, so a number and a yes-or-no are not mixed under one key.
fn kind(value: &Value) -> u8 {
    match value {
        Value::Null => 0,
        Value::Bool(_) => 1,
        Value::Number(_) => 2,
        Value::String(_) => 3,
        Value::Array(_) => 4,
        Value::Object(_) => 5,
    }
}

impl Document {
    /// What [`Document::set_many_value`] would do, without changing anything. An object takes the
    /// value only when its type declares the setting (`default_of` gives its default); a value
    /// equal to that default is not stored, as the Properties panel stores it.
    #[must_use]
    pub fn plan_many_value(
        &self,
        ids: &[u64],
        key: &str,
        value: &Value,
        default_of: &DefaultOf<'_>,
    ) -> (Report, Vec<(u64, OpoObject)>) {
        let mut report = Report::default();
        let mut changes = Vec::new();
        for &id in ids {
            let Some(object) = self.opo_object(id) else {
                report.refused.push((id, Refusal::NotAnOpoObject));
                continue;
            };
            let Some(default) = default_of(object) else {
                report.refused.push((id, Refusal::NotDeclared));
                continue;
            };
            if object
                .values
                .get(key)
                .is_some_and(|old| kind(old) != kind(value))
            {
                report.refused.push((id, Refusal::OtherKind));
                continue;
            }
            let mut object = object.clone();
            if *value == default {
                object.values.remove(key);
            } else {
                object.values.insert(key.to_owned(), value.clone());
            }
            changes.push((id, object));
        }
        report.changed = changes.len();
        (report, changes)
    }

    /// Sets `key` to `value` on each selected OPO object that declares it, as one undo step. The
    /// others are refused and left as they are, with the reason in the report.
    pub fn set_many_value(
        &mut self,
        ids: &[u64],
        key: &str,
        value: &Value,
        default_of: &DefaultOf<'_>,
    ) -> Report {
        let before = self.state.clone();
        let report = self.apply_many_value(ids, key, value, default_of);
        if self.state != before {
            self.record_change(before);
        }
        report
    }

    /// As [`Document::set_many_value`], without recording an undo step: for a command, whose run
    /// records its own step once it ends.
    pub fn apply_many_value(
        &mut self,
        ids: &[u64],
        key: &str,
        value: &Value,
        default_of: &DefaultOf<'_>,
    ) -> Report {
        let (report, changes) = self.plan_many_value(ids, key, value, default_of);
        for (id, object) in changes {
            self.replace_shape(id, Shape::Opo(object));
        }
        if report.changed > 0 {
            self.refresh_history();
        }
        report
    }
}

/// The value OPO keeps for a typed entry of a setting of `kind`, in the model's `unit`: a length
/// is typed in that unit and kept in metres; an angle is kept in degrees and a number as typed;
/// an integer must be whole; a yes or no becomes a boolean; text is kept as typed. Any other kind
/// is refused, with the reason in words.
pub fn stored_value(
    kind: &str,
    typed: &str,
    unit: crate::Unit,
) -> Result<serde_json::Value, String> {
    let text = typed.trim();
    let number = || {
        text.parse::<f64>()
            .map_err(|_| format!("\"{text}\" is not a number"))
    };
    match kind {
        "length" => Ok(serde_json::json!(number()? * unit.millimetres() / 1000.0)),
        "angle" | "number" => Ok(serde_json::json!(number()?)),
        "integer" => {
            let n = number()?;
            if n.fract() == 0.0 {
                Ok(serde_json::json!(n as i64))
            } else {
                Err(format!("\"{text}\" is not a whole number"))
            }
        }
        "boolean" => match text.to_ascii_lowercase().as_str() {
            "yes" | "true" => Ok(serde_json::json!(true)),
            "no" | "false" => Ok(serde_json::json!(false)),
            _ => Err(format!("\"{text}\" is not yes or no")),
        },
        "text" | "choice" => Ok(serde_json::json!(text)),
        other => Err(format!("a {other} cannot be typed")),
    }
}

#[cfg(test)]
mod tests {
    /// Every object declares every setting, with no default that a value equals.
    fn any_default(_: &crate::opo::OpoObject) -> Option<serde_json::Value> {
        Some(serde_json::Value::Null)
    }

    use super::*;
    use crate::opo::OpoObject;
    use serde_json::json;

    fn wall(values: Value) -> OpoObject {
        let mut object = OpoObject::new("IfcWall");
        object.values = values.as_object().cloned().unwrap_or_default();
        object
    }

    #[test]
    fn a_shared_value_shows_once_and_a_differing_one_varies() {
        let a = wall(json!({"thickness": 200.0, "load_bearing": true}));
        let b = wall(json!({"thickness": 300.0, "load_bearing": true}));
        let rows = shared_values(&[&a, &b]);
        assert_eq!(
            rows,
            vec![
                ("load_bearing".to_owned(), Shared::Same(json!(true))),
                ("thickness".to_owned(), Shared::Varies),
            ]
        );
    }

    #[test]
    fn a_key_only_some_objects_hold_is_left_out() {
        let a = wall(json!({"is_external": true}));
        let b = wall(json!({}));
        assert!(shared_values(&[&a, &b]).is_empty());
    }

    #[test]
    fn no_objects_show_no_rows() {
        assert!(shared_values(&[]).is_empty());
        assert!(shared::<u8>(std::iter::empty()).is_none());
    }

    #[test]
    fn setting_a_value_changes_every_object_in_one_undo_step() {
        let mut doc = Document::default();
        let a = doc.add_opo(wall(json!({"thickness": 200.0})));
        let b = doc.add_opo(wall(json!({"thickness": 300.0})));
        let report = doc.set_many_value(&[a, b], "thickness", &json!(250.0), &any_default);
        assert_eq!(
            report,
            Report {
                changed: 2,
                refused: Vec::new()
            }
        );
        assert_eq!(doc.opo_object(a).unwrap().values["thickness"], json!(250.0));
        assert_eq!(doc.opo_object(b).unwrap().values["thickness"], json!(250.0));
        assert!(doc.undo());
        assert_eq!(doc.opo_object(a).unwrap().values["thickness"], json!(200.0));
        assert_eq!(doc.opo_object(b).unwrap().values["thickness"], json!(300.0));
    }

    #[test]
    fn an_id_that_is_no_opo_object_and_a_value_of_another_kind_are_refused_and_the_rest_change() {
        let mut doc = Document::default();
        let wall_id = doc.add_opo(wall(json!({"load_bearing": true})));
        let other = doc.add_opo(wall(json!({"load_bearing": "yes"})));
        let missing = 999_999;
        let report = doc.set_many_value(
            &[wall_id, other, missing],
            "load_bearing",
            &json!(false),
            &any_default,
        );
        assert_eq!(report.changed, 1);
        assert_eq!(
            report.refused,
            vec![
                (other, Refusal::OtherKind),
                (missing, Refusal::NotAnOpoObject)
            ]
        );
        assert_eq!(report.refused_counts(), (1, 1));
    }

    #[test]
    fn a_plan_changes_nothing() {
        let mut doc = Document::default();
        let a = doc.add_opo(wall(json!({"thickness": 200.0})));
        let (report, changes) = doc.plan_many_value(&[a], "thickness", &json!(250.0), &any_default);
        assert_eq!(report.changed, 1);
        assert_eq!(changes.len(), 1);
        assert_eq!(doc.opo_object(a).unwrap().values["thickness"], json!(200.0));
    }

    #[test]
    fn the_layer_shows_when_every_object_is_on_one_and_varies_otherwise() {
        let mut doc = Document::default();
        let a = doc.add_opo(wall(json!({})));
        let b = doc.add_opo(wall(json!({})));
        let same = placement(&doc, &[a, b]);
        assert_eq!(same.layer, Some(Shared::Same(doc.state().objects[0].layer)));
        // An id that is no object is left out, so the level row still shows for the rest.
        assert!(placement(&doc, &[a, 999_999]).level.is_some());
    }
}
