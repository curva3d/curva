//! Property sets of Boolean flags, written as IFC (Pset_WallCommon, Pset_DoorCommon).

use crate::Ids;
use crate::step::{Arg, Writer};
use std::collections::HashMap;

/// A property set of Boolean flags (IsExternal, LoadBearing), given to the objects
/// (`Pset_WallCommon` for a wall, `Pset_DoorCommon` for a door).
pub(crate) fn property_set(
    w: &mut Writer,
    ids: &mut Ids,
    name: &str,
    flags: &[(&str, bool)],
    objects: &[u32],
) {
    let values: Vec<Arg> = flags
        .iter()
        .map(|(flag_name, on)| {
            let flag = if *on { "T" } else { "F" };
            Arg::Ref(w.add(
                "IFCPROPERTYSINGLEVALUE",
                &[
                    Arg::Text((*flag_name).to_owned()),
                    Arg::Nil,
                    Arg::Typed("IFCBOOLEAN", Box::new(Arg::Enum(flag))),
                    Arg::Nil,
                ],
            ))
        })
        .collect();
    let set_id = ids.next();
    let set = w.add(
        "IFCPROPERTYSET",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text(name.to_owned()),
            Arg::Nil,
            Arg::List(values),
        ],
    );
    let g = ids.next();
    let objects: Vec<Arg> = objects.iter().map(|&id| Arg::Ref(id)).collect();
    w.add(
        "IFCRELDEFINESBYPROPERTIES",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(objects),
            Arg::Ref(set),
        ],
    );
}

/// A value of one of the user's own fields, as IFC writes it. A length is in millimetres and an
/// area in square metres, the units the file declares.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue {
    /// A text value, as IfcText.
    Text(String),
    /// A plain number, as IfcReal.
    Number(f64),
    /// A length in millimetres, as IfcLengthMeasure.
    Length(f64),
    /// An area in square metres, as IfcAreaMeasure.
    Area(f64),
    /// A yes or no, as IfcBoolean.
    YesNo(bool),
    /// The word a choice holds, as IfcLabel.
    Choice(String),
}

impl FieldValue {
    fn typed(&self) -> Arg {
        match self {
            Self::Text(text) => Arg::Typed("IFCTEXT", Box::new(Arg::Text(text.clone()))),
            Self::Number(value) => Arg::Typed("IFCREAL", Box::new(Arg::Real(*value))),
            Self::Length(value) => Arg::Typed("IFCLENGTHMEASURE", Box::new(Arg::Real(*value))),
            Self::Area(value) => Arg::Typed("IFCAREAMEASURE", Box::new(Arg::Real(*value))),
            Self::YesNo(on) => Arg::Typed(
                "IFCBOOLEAN",
                Box::new(Arg::Enum(if *on { "T" } else { "F" })),
            ),
            Self::Choice(word) => Arg::Typed("IFCLABEL", Box::new(Arg::Text(word.clone()))),
        }
    }
}

/// The name of the property set that holds an object's own fields.
pub(crate) const OWN_FIELDS_SET: &str = "Curva_Fields";

/// The own fields of one object, as the property set `Curva_Fields` given to that object. An
/// object with no values gets no set.
pub(crate) fn own_fields_set(
    w: &mut Writer,
    ids: &mut Ids,
    values: &[(String, FieldValue)],
    object: u32,
) {
    if values.is_empty() {
        return;
    }
    let singles: Vec<Arg> = values
        .iter()
        .map(|(name, value)| {
            let single = w.add(
                "IFCPROPERTYSINGLEVALUE",
                &[Arg::Text(name.clone()), Arg::Nil, value.typed(), Arg::Nil],
            );
            Arg::Ref(single)
        })
        .collect();
    let set_id = ids.next();
    let set = w.add(
        "IFCPROPERTYSET",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text(OWN_FIELDS_SET.to_owned()),
            Arg::Nil,
            Arg::List(singles),
        ],
    );
    let g = ids.next();
    w.add(
        "IFCRELDEFINESBYPROPERTIES",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(object)]),
            Arg::Ref(set),
        ],
    );
}

#[cfg(test)]
mod own_set_tests {
    use super::*;

    fn written(values: &[(String, FieldValue)]) -> String {
        let mut w = Writer::default();
        let mut ids = Ids::default();
        let object = w.add("IFCDOOR", &[Arg::Text("door".into())]);
        own_fields_set(&mut w, &mut ids, values, object);
        w.file("")
    }

    #[test]
    fn each_value_is_its_ifc_type_and_the_set_is_named_curva_fields() {
        let text = written(&[
            ("Fire rating".into(), FieldValue::Choice("FD30".into())),
            ("Cost".into(), FieldValue::Number(450.0)),
            ("Width".into(), FieldValue::Length(1200.0)),
            ("Area".into(), FieldValue::Area(2.4)),
            ("Fire door".into(), FieldValue::YesNo(true)),
            ("Note".into(), FieldValue::Text("Brass".into())),
        ]);
        assert!(text.contains("'Curva_Fields'"), "{text}");
        assert!(text.contains("IFCLABEL('FD30')"), "{text}");
        assert!(text.contains("IFCREAL(450"), "{text}");
        assert!(text.contains("IFCLENGTHMEASURE(1200"), "{text}");
        assert!(text.contains("IFCAREAMEASURE(2.4"), "{text}");
        assert!(text.contains("IFCBOOLEAN(.T.)"), "{text}");
        assert!(text.contains("IFCTEXT('Brass')"), "{text}");
        assert!(text.contains("IFCRELDEFINESBYPROPERTIES("), "{text}");
    }

    #[test]
    fn an_object_with_no_values_gets_no_set() {
        let text = written(&[]);
        assert!(!text.contains("IFCPROPERTYSET"), "{text}");
    }
}

/// The own fields of the document's objects, by object id: the values each object is given.
pub type ObjectFields = HashMap<u64, Vec<(String, FieldValue)>>;

/// Gives the own fields of `object` (its document id, when it has one) to the IFC product `product`.
pub(crate) fn own_fields_of(
    w: &mut Writer,
    ids: &mut Ids,
    fields: &ObjectFields,
    object: Option<u64>,
    product: u32,
) {
    if let Some(values) = object.and_then(|id| fields.get(&id)) {
        own_fields_set(w, ids, values, product);
    }
}
