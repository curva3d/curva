//! `Roof` (spec `docs/specs/roofs.md`, step 2): click the four corners of a rectangle, at any angle,
//! and press Enter. The preview is the real roof. Options: `Type`, Shed, Gable or Hip, and `Slope`,
//! in degrees.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_architecture::roofs::{self, ROOF_TYPE, Values};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_kernel::{Curve, Point};

const TYPE: &str = "Type";
const SLOPE: &str = "Slope";

/// The `Type` option's names, with OPO's own for each.
const FORMS: [(&str, &str); 3] = [("Shed", "shed"), ("Gable", "gable"), ("Hip", "hip")];

/// The recipe.
#[derive(Default)]
pub struct Roof;

impl Recipe for Roof {
    const NAME: &'static str = "roof";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(TYPE, "Gable"),
        OptionDef::number(SLOPE, roofs::DEFAULT_SLOPE),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == TYPE).then(|| FORMS.iter().map(|(name, _)| (*name).to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = point_run(cx, "prompt.roof.start", "prompt.roof.next", 4);
        let offered: &[&'static str] = if run_points(cx).is_empty() {
            &[TYPE, SLOPE]
        } else {
            &[TYPE, SLOPE, "Undo"]
        };
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(offered);
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let points = run_points(cx);
        let Some(mut corners) = roofs::rectangle(&points) else {
            // Not four corners of a rectangle yet. While the preview runs, the sides drawn so far
            // show; on Enter, four corners that are not a rectangle are refused.
            if cx.previewing {
                let side = Curve::polyline(points, false).ok();
                return Ok(Made {
                    add: side.map(Shape::Curve).into_iter().collect(),
                    ..Made::default()
                });
            }
            if points.len() == 4 {
                return Err(Message::new("error.roof.rectangle"));
            }
            return Ok(Made::default());
        };
        // Roofs are drawn on the current level, at its height.
        let level = cx.doc.state().levels.current();
        if let Some(level) = level {
            corners.iter_mut().for_each(|p| p[2] = level.elevation);
        }
        let unit = cx.doc.state().unit.millimetres();
        let values = settings(cx);
        let solids = roofs::solids(&corners, &values, unit)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        if cx.previewing {
            return Ok(Made {
                add: solids.into_iter().map(Shape::Body).collect(),
                ..Made::default()
            });
        }
        let mut roof = OpoObject::new(ROOF_TYPE).with_input(BOUNDARY, corners.to_vec());
        roof.values = values;
        roof.level = level.map(|level| OnLevel {
            id: level.id,
            reaches_above: false,
        });
        Ok(Made {
            add: vec![Shape::Opo(roof)],
            message: Some(Message::new("done.roof")),
            ..Made::default()
        })
    }
}

/// The settings the options ask for.
fn settings(cx: &Context<'_>) -> Values {
    let typed = cx.name(TYPE);
    let form = FORMS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&typed))
        .map_or("gable", |(_, form)| form);
    roofs::values(form, cx.number(SLOPE))
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

    fn roofs(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == "IfcRoof")
            .cloned()
            .collect()
    }

    #[test]
    fn four_corners_and_enter_make_a_roof_at_the_starting_slope() {
        let mut doc = Document::default();
        let processor = run(
            &mut doc,
            &["roof", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        assert!(!processor.is_running());
        let roofs = roofs(&doc);
        assert_eq!(roofs.len(), 1);
        assert_eq!(roofs[0].inputs["boundary"].len(), 4);
        assert_eq!(roofs[0].values["slope"].as_f64(), Some(32.66));
        assert!(
            !roofs[0].values.contains_key("form"),
            "gable is the type's own"
        );
        assert!(roofs[0].built.is_some());
    }

    #[test]
    fn a_rectangle_at_an_odd_angle_is_made_where_it_was_drawn() {
        // A 6 by 4 m rectangle turned by 37 degrees, corners typed to a micrometre.
        let (c, s) = (37.0_f64.to_radians().cos(), 37.0_f64.to_radians().sin());
        let at = |x: f64, y: f64| format!("{:.6},{:.6}", x * c - y * s, x * s + y * c);
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "roof",
                "type",
                "hip",
                &at(0.0, 0.0),
                &at(6000.0, 0.0),
                &at(6000.0, 4000.0),
                &at(0.0, 4000.0),
                "",
            ],
        );
        let roofs = roofs(&doc);
        assert_eq!(roofs.len(), 1, "a rectangle at an odd angle is made");
        assert_eq!(roofs[0].values["form"], "hip");
        assert!(roofs[0].built.is_some());
    }

    #[test]
    fn a_shape_that_is_not_a_rectangle_is_not_made_into_a_roof() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["roof", "0,0", "6000,0", "6000,4000", "0,2000", ""],
        );
        assert!(roofs(&doc).is_empty());
    }

    #[test]
    fn the_preview_shows_the_roof_before_it_is_made() {
        let mut doc = Document::default();
        let mut processor = crate::Processor::default();
        for typed in ["roof", "0,0", "6000,0", "6000,4000"] {
            processor.submit(&mut doc, typed);
        }
        let shown = processor.preview(&doc, Some([0.0, 4000.0, 0.0]), "");
        assert!(!shown.is_empty());
        assert!(
            doc.state().objects.is_empty(),
            "the preview changed the model"
        );
    }
}
