//! `Roof` (spec `docs/specs/roofs.md`, step 2): click the corners of the outline and press Enter.
//! The top rises from the first edge (the low edge) at `Slope` degrees, default 30. The preview
//! is the real roof. A roof is not yet a saved object: it is placed as its solids, one per layer
//! of the slab's build-up, until the roof's own type is in place (step 4).

use super::wall::OFFSET;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_architecture::roofs;
use curva_architecture::slabs;
use curva_document::Shape;
use curva_kernel::Point;

const SLOPE: &str = "Slope";
/// The default slope, in degrees.
const SLOPE_DEFAULT: f64 = 30.0;

/// The recipe.
#[derive(Default)]
pub struct Roof;

impl Recipe for Roof {
    const NAME: &'static str = "roof";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::number(SLOPE, SLOPE_DEFAULT),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::undo(),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = point_run(cx, "prompt.roof.start", "prompt.roof.next", 3);
        let offered: &[&'static str] = if run_points(cx).is_empty() {
            &[SLOPE, OFFSET]
        } else {
            &[SLOPE, OFFSET, "Undo"]
        };
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(offered);
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let outline = run_points(cx);
        if outline.len() < 3 {
            // Too few corners for a roof: the preview shows the side drawn so far.
            return Ok(Made::default());
        }
        let unit = cx.doc.state().unit.millimetres();
        let mut outline = outline;
        // Roofs are drawn on the current level, at its height.
        if let Some(level) = cx.doc.state().levels.current() {
            outline.iter_mut().for_each(|p: &mut Point| p[2] = level.elevation);
        }
        let slope = cx.number(SLOPE);
        if !(0.0..89.0).contains(&slope) {
            return Err(Message::with(
                "error.geometry",
                vec![format!("slope {slope} degrees")],
            ));
        }
        // The slab's build-up, top to bottom, in millimetres.
        let layers: Vec<(f64, String)> = slabs::default_layers(&outline, unit)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?
            .as_array()
            .map(|list| {
                list.iter()
                    .map(|layer| {
                        let mm = layer["thickness"].as_f64().unwrap_or(0.0) * 1000.0;
                        let material = layer["material"].as_str().unwrap_or("").to_owned();
                        (mm, material)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let borrowed: Vec<(f64, &str)> = layers.iter().map(|(t, m)| (*t, m.as_str())).collect();
        let solids = roofs::solids(&outline, 0, slope, &borrowed, unit)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        Ok(Made {
            add: solids.into_iter().map(Shape::Body).collect(),
            message: (!cx.previewing).then(|| Message::new("done.roof")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::Shape;

    fn bodies(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Body(_)))
            .count()
    }

    #[test]
    fn four_corners_and_enter_make_a_roof_of_one_solid_per_layer() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["roof", "0,0", "6000,0", "6000,4000", "0,4000", ""]);
        assert!(!processor.is_running());
        // The slab's three layers, one solid each.
        assert_eq!(bodies(&doc), 3);
    }

    #[test]
    fn a_slope_option_sets_the_rise() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["roof", "slope", "10", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        // At 10 degrees the far edge rises 4000 tan 10 degrees; the bounds show it.
        let high = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Body(b) => b.bounds().ok().map(|(_, hi)| hi[2]),
                _ => None,
            })
            .fold(f64::MIN, f64::max);
        assert!((high - 4000.0 * 10f64.to_radians().tan()).abs() < 1e-3, "{high}");
    }
}
