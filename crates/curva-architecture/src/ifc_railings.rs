//! The document's railings as IFC (spec `docs/specs/railings.md`): each railing's posts, rails and
//! infill as its shape, its kind, and its height. Its solids are the ones the model draws.

use crate::railings::{self, PATH, Values};
use crate::walls::WallError;
use curva_document::opo::OpoObject;
use curva_ifc::Railing;

/// The railing `object` as IFC writes it, in millimetres. `unit_mm` is the model's unit and
/// `number` counts the railings from 1.
pub(crate) fn railing(
    object: &OpoObject,
    unit_mm: f64,
    number: usize,
) -> Result<Railing, WallError> {
    let path = object
        .inputs
        .get(PATH)
        .filter(|path| path.len() >= 2)
        .ok_or_else(|| WallError("it has no path".into()))?;
    let values: &Values = &object.values;
    // The solids are in the model's unit; the file is in millimetres.
    let to_mm = [
        [unit_mm, 0.0, 0.0, 0.0],
        [0.0, unit_mm, 0.0, 0.0],
        [0.0, 0.0, unit_mm, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut parts = Vec::new();
    for body in railings::solids(path, values, unit_mm)? {
        if let Ok(body) = body.transformed(to_mm) {
            parts.push(body);
        }
    }
    let infill = values
        .get("infill")
        .and_then(|v| v.as_str())
        .unwrap_or("balusters")
        .to_ascii_lowercase();
    let predefined = match infill.as_str() {
        "handrail" => "HANDRAIL",
        "glass" | "mesh" => "GUARDRAIL",
        _ => "BALUSTRADE",
    };
    Ok(Railing {
        name: format!("Railing {number}"),
        predefined: predefined.to_owned(),
        height: railings::height_mm(values),
        parts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ifc::export;
    use crate::railings::RAILING_TYPE;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

    #[test]
    fn a_railing_in_the_document_is_in_the_file_with_its_kind_and_none_left_out() {
        let mut doc = Document::default();
        let railing =
            OpoObject::new(RAILING_TYPE).with_input(PATH, vec![[0.0; 3], [3000.0, 0.0, 0.0]]);
        doc.add_opo(railing);
        let export = export(&doc, "2026-12-23T00:00:00").expect("exports");
        let text = String::from_utf8(export.bytes).expect("text");
        assert!(text.contains("=IFCRAILING("), "{text}");
        assert!(text.contains(".BALUSTRADE."), "{text}");
        assert!(text.contains("'Pset_RailingCommon'"), "{text}");
        assert!(export.left_out.is_empty(), "{:?}", export.left_out);
    }
}
