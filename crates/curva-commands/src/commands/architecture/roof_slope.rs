//! `RoofChangeSlopeAngle` (VisualARQ `vaRoofChangeSlopeAngle`): pick roofs and give them a new
//! slope in degrees, typed as `Slope`. Each roof keeps its id, outline, openings, style, level and
//! its other settings; a roof that was given by height goes back to its slope. Things picked that
//! are not roofs are left alone.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::roofs::{self, ROOF_TYPE};
use curva_document::Shape;

const SLOPE: &str = "Slope";

/// The slopes a roof can take, in degrees: above zero and below a flat-on-its-side 90.
fn slope_ok(slope: f64) -> bool {
    slope > 0.0 && slope < 90.0
}

/// The recipe.
#[derive(Default)]
pub struct RoofChangeSlopeAngle;

impl Recipe for RoofChangeSlopeAngle {
    const NAME: &'static str = "roofchangeslopeangle";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::number(SLOPE, roofs::DEFAULT_SLOPE)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.roofslope.roofs")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let slope = cx.number(SLOPE);
        if !slope_ok(slope) {
            return Err(Message::new("error.roofslope.range"));
        }
        let mut replace = Vec::new();
        for &id in objects(cx, 0) {
            let Some(original) = cx.doc.opo_object(id) else {
                continue;
            };
            if original.opo_type != ROOF_TYPE {
                continue;
            }
            let mut roof = original.clone();
            roofs::set_slope(&mut roof.values, slope);
            replace.push((id, Shape::Opo(roof)));
        }
        if replace.is_empty() {
            return Err(Message::new("error.roofslope.noroof"));
        }
        Ok(Made {
            replace,
            message: Some(Message::new("done.roofslope")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::roofs::{self, Placement, ROOF_TYPE};
    use curva_document::opo::OpoObject;
    use curva_document::{Document, Shape};

    /// A 6 × 4 m roof made by its outline; returns its id.
    fn a_roof(doc: &mut Document) -> u64 {
        run(doc, &["roof", "0,0", "6000,0", "6000,4000", "0,4000", ""]);
        doc.state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == ROOF_TYPE))
            .expect("the roof was made")
    }

    fn roof_of(doc: &Document, id: u64) -> &OpoObject {
        doc.opo_object(id).expect("a roof")
    }

    #[test]
    fn a_picked_roof_takes_the_slope_typed_and_keeps_its_outline() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        let outline = roof_of(&doc, id).inputs.clone();
        doc.select(&[id]);
        run(&mut doc, &["roofchangeslopeangle", "Slope", "20"]);
        let roof = roof_of(&doc, id);
        assert_eq!(
            roof.values.get("slope").and_then(|v| v.as_f64()),
            Some(20.0)
        );
        assert_eq!(roof.inputs, outline);
    }

    #[test]
    fn a_roof_given_by_height_goes_back_to_its_slope() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        let mut roof = roof_of(&doc, id).clone();
        roofs::place(
            "gable",
            &mut roof.values,
            &Placement {
                ridge_height: Some(1.5),
                reference: None,
                elevation_offset: None,
                load_bearing: true,
                ridge: None,
            },
        );
        assert_eq!(
            roof.values.get("slope_mode").and_then(|v| v.as_str()),
            Some("height")
        );
        doc.replace_shape(id, Shape::Opo(roof));
        doc.select(&[id]);
        run(&mut doc, &["roofchangeslopeangle", "Slope", "25"]);
        let roof = roof_of(&doc, id);
        assert!(!roof.values.contains_key("slope_mode"));
        assert!(!roof.values.contains_key("ridge_height"));
        assert_eq!(
            roof.values.get("slope").and_then(|v| v.as_f64()),
            Some(25.0)
        );
    }

    #[test]
    fn a_slope_of_zero_or_a_right_angle_is_refused() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        let before = roof_of(&doc, id).values.clone();
        doc.select(&[id]);
        run(&mut doc, &["roofchangeslopeangle", "Slope", "90"]);
        assert_eq!(roof_of(&doc, id).values, before);
    }
}
