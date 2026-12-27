//! `RoofChangeSlopeAngle` (VisualARQ `vaRoofChangeSlopeAngle`): pick roofs and give them a new
//! slope in degrees, typed as `Slope`. Each roof keeps its id, outline, openings, style, level and
//! its other settings; a roof that was given by height goes back to its slope. Things picked that
//! are not roofs are left alone.

use crate::Message;
use crate::commands::arguments::{objects, refuse_locked};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::roofs::{self, ROOF_TYPE};
use curva_document::Shape;

const SLOPE: &str = "Slope";

/// Whether a slope in degrees is one OPO's roof takes: within the limits of its `slope` input.
/// Beyond them the ridge has no finite height, so the roof is refused rather than built.
fn slope_ok(slope: f64) -> bool {
    (roofs::MIN_SLOPE..=roofs::MAX_SLOPE).contains(&slope)
}

/// The recipe.
#[derive(Default)]
pub struct RoofChangeSlopeAngle;

impl Recipe for RoofChangeSlopeAngle {
    const NAME: &'static str = "roofchangeslopeangle";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::number(SLOPE, roofs::DEFAULT_SLOPE)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        // The roofs first, then the slope: a selection made beforehand answers the first step
        // at once, and the slope is still asked. Enter takes the last slope used.
        vec![
            StepDef::objects("prompt.roofslope.roofs"),
            StepDef::number("prompt.roofslope.slope")
                .remembered(SLOPE, roofs::DEFAULT_SLOPE)
                .offering(&[SLOPE]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        refuse_locked(cx, objects(cx, 0))?;
        if cx.previewing {
            return Ok(Made::default());
        }
        // A slope typed at the second step is the answer; Enter there leaves the last one used.
        let slope = cx
            .values
            .get(1)
            .and_then(Value::number)
            .unwrap_or_else(|| cx.number(SLOPE));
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
        run(
            doc,
            &[
                "roof",
                "type",
                "gable",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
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
        run(&mut doc, &["roofchangeslopeangle", "Slope", "20", ""]);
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
        run(&mut doc, &["roofchangeslopeangle", "Slope", "25", ""]);
        let roof = roof_of(&doc, id);
        assert!(!roof.values.contains_key("slope_mode"));
        assert!(!roof.values.contains_key("ridge_height"));
        assert_eq!(
            roof.values.get("slope").and_then(|v| v.as_f64()),
            Some(25.0)
        );
    }

    /// A bare number at the slope step finishes it: the roofs were picked beforehand.
    #[test]
    fn a_bare_number_at_the_slope_step_finishes_it() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        doc.select(&[id]);
        run(&mut doc, &["roofchangeslopeangle", "20"]);
        assert_eq!(
            roof_of(&doc, id)
                .values
                .get("slope")
                .and_then(|v| v.as_f64()),
            Some(20.0)
        );
    }

    /// Both ends of the limits are taken; just beyond either end is refused and the roof stays as it was.
    #[test]
    fn the_slope_limits_are_taken_at_both_ends_and_refused_beyond_them() {
        for (typed, accepted) in [
            ("1", true),
            ("80", true),
            ("0.5", false),
            ("80.5", false),
            ("90", false),
        ] {
            let mut doc = Document::default();
            let id = a_roof(&mut doc);
            let before = roof_of(&doc, id).values.clone();
            doc.select(&[id]);
            run(&mut doc, &["roofchangeslopeangle", "Slope", typed, ""]);
            let after = roof_of(&doc, id).values.clone();
            if accepted {
                let slope: f64 = typed.parse().unwrap();
                assert_eq!(after.get("slope").and_then(|v| v.as_f64()), Some(slope));
            } else {
                assert_eq!(after, before, "{typed} degrees must be refused");
            }
        }
    }
}
