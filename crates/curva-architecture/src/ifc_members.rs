//! Columns and beams for the IFC export: each one's section, ends, type, material, load-bearing
//! flag and quantities, read the way the members are built.

use crate::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_document::opo::{OpoObject, PATH};
use curva_document::quantities::{member_volume_m3, path_length_units, profile_area_m2};
use curva_document::spaces::metres;
use curva_ifc::{Member, MemberKind, Quantities, Section};
use serde_json::{Map, Value};

/// The column or beam `o`, which is object `id`, as an IFC member; or why it cannot be written.
/// `unit_mm` is the model's unit, in millimetres.
pub(crate) fn member_of(o: &OpoObject, id: u64, unit_mm: f64) -> Result<Member, String> {
    let kind = if o.opo_type == COLUMN_TYPE {
        MemberKind::Column
    } else if o.opo_type == BEAM_TYPE {
        MemberKind::Beam
    } else {
        return Err("it is not a column or a beam".into());
    };
    let path = o
        .inputs
        .get(PATH)
        .filter(|p| p.len() >= 2)
        .ok_or_else(|| "it has no path".to_owned())?;
    let section = section_of(&o.values)?;
    let quantities = Quantities {
        length_m: metres(path_length_units(path), unit_mm),
        area_m2: profile_area_m2(&o.values).ok_or_else(|| "it has no size".to_owned())?,
        volume_m3: member_volume_m3(&o.values, path, unit_mm)
            .ok_or_else(|| "it has no size".to_owned())?,
    };
    let (name, default_type) = match kind {
        MemberKind::Column => (format!("Column {id}"), "Column"),
        MemberKind::Beam => (format!("Beam {id}"), "Beam"),
    };
    Ok(Member {
        kind,
        name,
        type_name: text(&o.values, "style").unwrap_or_else(|| default_type.into()),
        start: path[0].map(|c| c * unit_mm),
        end: path[path.len() - 1].map(|c| c * unit_mm),
        section,
        material: text(&o.values, "material"),
        load_bearing: o.values.get("load_bearing").and_then(Value::as_bool),
        quantities,
    })
}

/// The section of a member from its values. Sizes and thicknesses are kept in metres, and the IFC
/// section is in millimetres.
fn section_of(values: &Map<String, Value>) -> Result<Section, String> {
    let need = |key: &str| {
        values
            .get(key)
            .and_then(Value::as_f64)
            .map(|m| m * 1000.0)
            .ok_or_else(|| format!("its {key} is not set"))
    };
    let profile = text(values, "profile_kind").unwrap_or_else(|| "rectangle".into());
    match profile.as_str() {
        "rectangle" => Ok(Section::Rectangle {
            width: need("width")?,
            depth: need("depth")?,
        }),
        "rect_hollow" => Ok(Section::RectangleHollow {
            width: need("width")?,
            depth: need("depth")?,
            wall: need("wall_thickness")?,
        }),
        "circle" => Ok(Section::Circle {
            diameter: need("width")?,
        }),
        "circ_hollow" => Ok(Section::CircleHollow {
            diameter: need("width")?,
            wall: need("wall_thickness")?,
        }),
        "i_section" => Ok(Section::IShape {
            width: need("width")?,
            depth: need("depth")?,
            web: need("web_thickness")?,
            flange: need("flange_thickness")?,
        }),
        // A profile with no IFC shape of its own: its width and depth as an outline, since the
        // object does not keep its own outline.
        _ => {
            let (w, d) = (need("width")?, need("depth")?);
            Ok(Section::Outline {
                outer: vec![
                    [-w / 2.0, -d / 2.0],
                    [w / 2.0, -d / 2.0],
                    [w / 2.0, d / 2.0],
                    [-w / 2.0, d / 2.0],
                ],
                holes: Vec::new(),
            })
        }
    }
}

/// A non-empty text value.
fn text(values: &Map<String, Value>, key: &str) -> Option<String> {
    values
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use crate::ifc::export;
    use crate::members::{BEAM_TYPE, COLUMN_TYPE};
    use curva_document::opo::{OpoObject, PATH};
    use curva_document::{Document, Unit};
    use serde_json::json;

    /// A column 0.3 by 0.2 m, from `bottom` to `top` at (2, 1) in the model's unit.
    fn column(doc: &mut Document, bottom: f64, top: f64) -> u64 {
        let object = OpoObject::new(COLUMN_TYPE)
            .with_input(
                PATH,
                vec![
                    [2.0 * (bottom + 1.0), 1.0, bottom],
                    [2.0 * (bottom + 1.0), 1.0, top],
                ],
            )
            .with_value("profile_kind", json!("rectangle"))
            .with_value("width", json!(0.3))
            .with_value("depth", json!(0.2))
            .with_value("material", json!("Steel"))
            .with_value("load_bearing", json!(true));
        doc.add_opo(object)
    }

    /// The text the export writes, read back, with what it left out.
    fn written(doc: &Document) -> (String, Vec<String>) {
        let file = export(doc, "2026-12-23T00:00:00").expect("the model exports");
        (String::from_utf8(file.bytes).expect("utf-8"), file.left_out)
    }

    /// The metres in one unit of length, as the file declares it.
    fn declared_length_scale(text: &str) -> f64 {
        if text.contains(".MILLI.,.METRE.") {
            0.001
        } else {
            1.0
        }
    }

    /// The number a quantity holds in the file, read back from its line.
    fn quantity(text: &str, entity: &str, label: &str) -> f64 {
        let line = text
            .lines()
            .find(|l| l.contains(&format!("={entity}('{label}'")))
            .unwrap_or_else(|| panic!("no {entity} {label} in the file"));
        let after = line.split(&format!("('{label}',")).nth(1).unwrap();
        let value = after.split(',').nth(2).unwrap();
        value
            .parse()
            .unwrap_or_else(|_| panic!("not a number: {value}"))
    }

    #[test]
    fn a_column_in_a_metre_model_reads_back_with_its_quantities_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        column(&mut doc, 0.0, 3.0);
        let (text, left_out) = written(&doc);
        assert!(text.contains("=IFCCOLUMN("), "{text}");
        assert!(left_out.is_empty(), "{left_out:?}");
        assert!((quantity(&text, "IFCQUANTITYLENGTH", "Length") - 3.0).abs() < 1e-9);
        assert!((quantity(&text, "IFCQUANTITYAREA", "CrossSectionArea") - 0.06).abs() < 1e-9);
        assert!((quantity(&text, "IFCQUANTITYVOLUME", "Volume") - 0.18).abs() < 1e-9);
    }

    #[test]
    fn a_column_in_a_millimetre_model_reads_back_the_same_quantities() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Millimetres, false);
        let bottom = 0.0;
        let top = 3000.0;
        let object = OpoObject::new(COLUMN_TYPE)
            .with_input(PATH, vec![[2000.0, 1000.0, bottom], [2000.0, 1000.0, top]])
            .with_value("profile_kind", json!("rectangle"))
            .with_value("width", json!(0.3))
            .with_value("depth", json!(0.2));
        doc.add_opo(object);
        let (text, _) = written(&doc);
        assert!((quantity(&text, "IFCQUANTITYLENGTH", "Length") - 3.0).abs() < 1e-9);
        assert!((quantity(&text, "IFCQUANTITYVOLUME", "Volume") - 0.18).abs() < 1e-9);
    }

    #[test]
    fn a_beam_with_an_i_section_writes_the_real_profile_and_its_area() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let object = OpoObject::new(BEAM_TYPE)
            .with_input(PATH, vec![[0.0, 0.0, 3.0], [6.0, 0.0, 3.0]])
            .with_value("profile_kind", json!("i_section"))
            .with_value("width", json!(0.2))
            .with_value("depth", json!(0.3))
            .with_value("web_thickness", json!(0.01))
            .with_value("flange_thickness", json!(0.02));
        doc.add_opo(object);
        let (text, left_out) = written(&doc);
        assert!(text.contains("=IFCBEAM("), "{text}");
        assert!(text.contains("=IFCISHAPEPROFILEDEF("), "{text}");
        assert!(left_out.is_empty(), "{left_out:?}");
        assert!((quantity(&text, "IFCQUANTITYLENGTH", "Length") - 6.0).abs() < 1e-9);
        // Two flanges of 200 by 20 mm and a web of 10 mm by 260 mm: 0.0106 m2.
        assert!((quantity(&text, "IFCQUANTITYAREA", "CrossSectionArea") - 0.0106).abs() < 1e-9);
    }

    #[test]
    fn a_profile_with_no_ifc_shape_is_written_as_its_outline() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let object = OpoObject::new(COLUMN_TYPE)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3.0]])
            .with_value("profile_kind", json!("made_up"))
            .with_value("width", json!(0.3))
            .with_value("depth", json!(0.2));
        doc.add_opo(object);
        let (text, left_out) = written(&doc);
        assert!(text.contains("=IFCCOLUMN("), "{text}");
        assert!(text.contains("=IFCARBITRARYCLOSEDPROFILEDEF("), "{text}");
        assert!(left_out.is_empty(), "{left_out:?}");
    }

    #[test]
    fn a_column_is_written_with_its_storey_when_it_has_no_level() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        column(&mut doc, 0.0, 3.0);
        let (text, _) = written(&doc);
        assert!(
            text.contains("=IFCRELCONTAINEDINSPATIALSTRUCTURE("),
            "{text}"
        );
    }
}
