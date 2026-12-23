//! The own fields of the document's objects, for the IFC writer to give each product. Each value is
//! typed as its kind says: a length in millimetres and an area in square metres, the units the file
//! declares, whatever unit the document is in.

use curva_document::Document;
use curva_document::Shape;
use curva_document::own_fields::{FieldDef, Kind};
use curva_ifc::{FieldValue, ObjectFields};

/// The own fields that each object of the document has, by object id. An object with none has no
/// entry.
#[must_use]
pub(crate) fn fields_of(doc: &Document) -> ObjectFields {
    let defs = doc.own_fields();
    let mm = doc.state().unit.millimetres();
    let mut all = ObjectFields::new();
    for object in &doc.state().objects {
        let Shape::Opo(o) = &object.shape else {
            continue;
        };
        let values: Vec<(String, FieldValue)> = defs
            .iter()
            .filter(|def| def.applies_to(&o.opo_type))
            .filter_map(|def| {
                let text = doc.own_field_text(object.id, &def.name)?;
                Some((def.name.clone(), typed(def, &text, mm)?))
            })
            .collect();
        if !values.is_empty() {
            all.insert(object.id, values);
        }
    }
    all
}

/// One value as text, typed by its field's kind. `mm` is the millimetres in one unit of the document.
fn typed(def: &FieldDef, text: &str, mm: f64) -> Option<FieldValue> {
    let number = || text.trim().parse::<f64>().ok();
    Some(match &def.kind {
        Kind::Text => FieldValue::Text(text.to_owned()),
        Kind::Number => FieldValue::Number(number()?),
        Kind::Length => FieldValue::Length(number()? * mm),
        // An area is in the unit squared: millimetres squared, then square metres.
        Kind::Area => FieldValue::Area(number()? * mm * mm / 1.0e6),
        Kind::YesNo => FieldValue::YesNo(text == "yes"),
        Kind::Choice(_) => FieldValue::Choice(text.to_owned()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_millimetres_and_an_area_square_metres_in_any_unit() {
        let metres = 1000.0;
        assert_eq!(
            typed(&length(), "1.5", metres),
            Some(FieldValue::Length(1500.0))
        );
        // 2 m² is 2 000 000 mm² in a document in millimetres of 1.0, and 2 in metres.
        assert_eq!(typed(&area(), "2", metres), Some(FieldValue::Area(2.0)));
        assert_eq!(typed(&area(), "2000000", 1.0), Some(FieldValue::Area(2.0)));
    }

    #[test]
    fn yes_and_no_are_booleans_and_a_bad_number_gives_none() {
        assert_eq!(typed(&yes_no(), "yes", 1.0), Some(FieldValue::YesNo(true)));
        assert_eq!(typed(&yes_no(), "no", 1.0), Some(FieldValue::YesNo(false)));
        assert_eq!(typed(&length(), "x", 1.0), None);
    }

    fn def(kind: Kind) -> FieldDef {
        FieldDef {
            id: 1,
            name: "F".into(),
            category: String::new(),
            kind,
            objects: Vec::new(),
            default: None,
        }
    }

    fn length() -> FieldDef {
        def(Kind::Length)
    }

    fn area() -> FieldDef {
        def(Kind::Area)
    }

    fn yes_no() -> FieldDef {
        def(Kind::YesNo)
    }
}
