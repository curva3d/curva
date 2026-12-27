//! Curva's custom parameters of a wall, written as one property set, `Curva_Custom`, with one
//! single value for each parameter, of the IFC type that fits it. The file declares millimetres for
//! length and square metres for area, and a stored length is in metres, so a length is written
//! multiplied by 1000.

use crate::Ids;
use crate::step::{Arg, Writer};

/// The name of the property set custom parameters are written under.
pub const SET: &str = "Curva_Custom";

/// A value of a custom parameter, in the form IFC takes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Nominal {
    /// Text, or a choice of a list, as IFCLABEL.
    Text(String),
    /// A number, as IFCREAL.
    Number(f64),
    /// A length in metres, written in millimetres, as IFCLENGTHMEASURE.
    Length(f64),
    /// An area in square metres, as IFCAREAMEASURE.
    Area(f64),
    /// Yes or no, as IFCBOOLEAN.
    YesNo(bool),
}

/// One custom parameter of an object and its value.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomValue {
    /// The parameter's name, which is the name of its property.
    pub name: String,
    /// Its value.
    pub nominal: Nominal,
}

/// Writes the `Curva_Custom` property set of `objects`, one single value for each parameter. Writes
/// nothing when there are no values.
pub(crate) fn custom_set(w: &mut Writer, ids: &mut Ids, values: &[CustomValue], objects: &[u32]) {
    if values.is_empty() {
        return;
    }
    let props: Vec<Arg> = values
        .iter()
        .map(|v| {
            let nominal = match &v.nominal {
                Nominal::Text(text) => Arg::Typed("IFCLABEL", Box::new(Arg::Text(text.clone()))),
                Nominal::Number(n) => Arg::Typed("IFCREAL", Box::new(Arg::Real(*n))),
                Nominal::Length(metres) => {
                    Arg::Typed("IFCLENGTHMEASURE", Box::new(Arg::Real(*metres * 1000.0)))
                }
                Nominal::Area(square_metres) => {
                    Arg::Typed("IFCAREAMEASURE", Box::new(Arg::Real(*square_metres)))
                }
                Nominal::YesNo(on) => Arg::Typed(
                    "IFCBOOLEAN",
                    Box::new(Arg::Enum(if *on { "T" } else { "F" })),
                ),
            };
            Arg::Ref(w.add(
                "IFCPROPERTYSINGLEVALUE",
                &[Arg::Text(v.name.clone()), Arg::Nil, nominal, Arg::Nil],
            ))
        })
        .collect();
    let set_id = ids.next();
    let set = w.add(
        "IFCPROPERTYSET",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text(SET.to_owned()),
            Arg::Nil,
            Arg::List(props),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_written_in_millimetres_under_the_set_of_the_wall() {
        let mut w = Writer::default();
        let mut ids = Ids { next: 0 };
        let values = [CustomValue {
            name: "Sill height".into(),
            nominal: Nominal::Length(2.4),
        }];
        custom_set(&mut w, &mut ids, &values, &[7]);
        let text = w.file("");
        assert!(text.contains("'Sill height'"), "{text}");
        assert!(text.contains("IFCLENGTHMEASURE(2400.0)"), "{text}");
        assert!(text.contains("'Curva_Custom'"), "{text}");
        assert_eq!(
            text.matches("=IFCRELDEFINESBYPROPERTIES(").count(),
            1,
            "{text}"
        );
    }

    #[test]
    fn no_values_write_no_set() {
        let mut w = Writer::default();
        let mut ids = Ids { next: 0 };
        custom_set(&mut w, &mut ids, &[], &[7]);
        assert!(!w.file("").contains("IFCPROPERTYSET"));
    }
}

#[cfg(test)]
mod area_tests {
    use super::*;

    #[test]
    fn an_area_is_written_in_square_metres_as_it_is_stored() {
        let mut w = Writer::default();
        let mut ids = Ids { next: 0 };
        let values = [CustomValue {
            name: "Floor area".into(),
            nominal: Nominal::Area(12.0),
        }];
        custom_set(&mut w, &mut ids, &values, &[7]);
        assert!(w.file("").contains("IFCAREAMEASURE(12.0)"));
    }
}
