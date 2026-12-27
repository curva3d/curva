//! Editing several objects at once: the rows the selected objects share, and a value set for all
//! of them in one undo step. A value they differ in shows as [`Shared::Varies`]; a value set on
//! the selection refuses the objects it cannot take, and says why.

use crate::Document;
use crate::Shape;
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
    first
        .values
        .keys()
        .filter_map(|key| {
            let all: Option<Vec<&Value>> = objects.iter().map(|o| o.values.get(key)).collect();
            let value = shared(all?.into_iter().cloned())?;
            Some((key.clone(), value))
        })
        .collect()
}

/// Why an object was not changed by [`Document::set_many_value`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It is not an OPO object (a line, a solid or text), so it has no values to set.
    NotAnOpoObject,
    /// It holds a value of another kind under this key (a number where a yes or no is).
    OtherKind,
}

/// What [`Document::set_many_value`] did: how many objects changed, and which were refused.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The objects that took the value.
    pub changed: usize,
    /// The objects that did not, each with its reason.
    pub refused: Vec<(u64, Refusal)>,
}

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
    /// Sets `key` to `value` on each selected OPO object, as one undo step. An object is refused,
    /// and left as it is, when it is not an OPO object, or when it already holds a value of
    /// another kind under `key`. A number is given in the model's unit already, as the single
    /// object's row gives it. Nothing changes when nothing is accepted.
    pub fn set_many_value(&mut self, ids: &[u64], key: &str, value: Value) -> Report {
        let before = self.state.clone();
        let mut report = Report::default();
        let mut changes: Vec<(u64, OpoObject)> = Vec::new();
        for &id in ids {
            match self.opo_object(id) {
                None => report.refused.push((id, Refusal::NotAnOpoObject)),
                Some(object)
                    if object
                        .values
                        .get(key)
                        .is_some_and(|old| kind(old) != kind(&value)) =>
                {
                    report.refused.push((id, Refusal::OtherKind));
                }
                Some(object) => {
                    let mut object = object.clone();
                    object.values.insert(key.to_owned(), value.clone());
                    changes.push((id, object));
                }
            }
        }
        for (id, object) in changes {
            self.replace_shape(id, Shape::Opo(object));
            report.changed += 1;
        }
        if report.changed > 0 {
            self.refresh_history();
            if self.state != before {
                self.record_change(before);
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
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
        let report = doc.set_many_value(&[a, b], "thickness", json!(250.0));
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
    fn an_id_that_is_no_opo_object_and_a_value_of_another_kind_are_refused() {
        let mut doc = Document::default();
        let wall_id = doc.add_opo(wall(json!({"load_bearing": true})));
        let other = doc.add_opo(wall(json!({"load_bearing": "yes"})));
        let missing = 999_999;
        let report = doc.set_many_value(&[wall_id, other, missing], "load_bearing", json!(false));
        assert_eq!(report.changed, 1);
        assert_eq!(
            report.refused,
            vec![
                (other, Refusal::OtherKind),
                (missing, Refusal::NotAnOpoObject)
            ]
        );
    }
}
