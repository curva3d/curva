//! `Chamfer`, as in Rhino: cuts the corner between two lines, arcs, polyline segments or NURBS
//! curves with a straight line, each distance measured in a straight line from the corner (#845).
//! `Distances` are for the curve clicked first and the one clicked second; a number typed at
//! either prompt sets both. `ExtendArcsBy` and `ExtendOtherCurvesBy` carry curves that stop short
//! on to the corner, as Rhino's do.

use super::corner::{EXTEND_ARCS, EXTEND_OTHERS, JOIN, TRIM, corner_made, offered, reach};
use crate::Message;
use crate::commands::curve_at;
use crate::recipe::{Context, Made, ON_CURVE, OptionDef, Recipe, StepDef, Value};
use curva_kernel::chamfer_reaching;

const DISTANCES: &str = "Distances";

/// The recipe.
#[derive(Default)]
pub struct Chamfer;

impl Recipe for Chamfer {
    const NAME: &'static str = "chamfer";
    const OPTIONS: &'static [OptionDef] = &[
        // Starts at 1 mm in every unit (the recipe converts it), as Fillet's radius does.
        OptionDef::distances(DISTANCES, 1.0),
        OptionDef::toggle(JOIN, false),
        OptionDef::toggle(TRIM, true),
        EXTEND_ARCS,
        EXTEND_OTHERS,
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let pick = |prompt| {
            offered(
                cx,
                StepDef::pick(prompt).number_sets(DISTANCES),
                Some(DISTANCES),
                &[],
            )
        };
        let mut steps = vec![pick("prompt.chamfer.first")];
        if !cx.values.is_empty() {
            steps.push(pick("prompt.chamfer.second"));
        }
        steps
    }

    /// Two picks on one curve cannot chamfer each other: refused with the reason, and asked again.
    fn accepts(&self, cx: &Context<'_>) -> Result<(), Message> {
        let (Some(a), Some(b)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
        ) else {
            return Ok(());
        };
        let (Ok(Some((first_id, _))), Ok(Some((second_id, _)))) =
            (curve_at(cx.doc, a, ON_CURVE), curve_at(cx.doc, b, ON_CURVE))
        else {
            return Ok(());
        };
        if first_id == second_id {
            return Err(Message::new("error.chamfer_one_curve"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(a), Some(b)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
        ) else {
            return Ok(Made::default());
        };
        let failed =
            |e: curva_kernel::KernelError| Message::with("error.geometry", vec![e.to_string()]);
        let (Some((first_id, first)), Some((second_id, second))) = (
            curve_at(cx.doc, a, ON_CURVE).map_err(failed)?,
            curve_at(cx.doc, b, ON_CURVE).map_err(failed)?,
        ) else {
            return Ok(Made::default());
        };
        if first_id == second_id {
            return Err(Message::new("error.chamfer.same_curve"));
        }
        let (one, two) = (cx.number(DISTANCES), cx.second_number(DISTANCES));
        let done =
            chamfer_reaching((&first, a, one), (&second, b, two), reach(cx)).map_err(failed)?;
        let made = corner_made(
            cx,
            (first_id, done.first),
            (second_id, done.second),
            Some(done.across),
        )?;
        Ok(Made {
            message: Some(Message::new("done.chamfer")),
            ..made
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn start() -> (Document, Processor) {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.add(Curve::line([10.0, 0.0, 0.0], [10.0, 10.0, 0.0]).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "chamfer");
        (doc, processor)
    }

    fn total(doc: &Document) -> f64 {
        doc.state()
            .objects
            .iter()
            .map(|object| object.curve().unwrap().length().unwrap())
            .sum()
    }

    #[test]
    fn two_clicks_cut_the_corner_by_the_remembered_distance() {
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "3");
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 9.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 3);
        let expected = 14.0 + 18.0_f64.sqrt();
        assert!((total(&doc) - expected).abs() < 1e-6);
        assert_eq!(doc.remembered("chamfer.distances"), Some(3.0));
    }

    /// Rhino 8, 3 December 2026 (#895): what `Distances` becomes from 1,1.
    #[test]
    fn the_second_distance_is_offered_as_the_first_just_typed() {
        for (typed, want) in [
            (&["Distances", "2", ""][..], "Distances=2,2"),
            (&["Distances", "2", "3"], "Distances=2,3"),
            (&["Distances", "", ""], "Distances=1,1"),
            // Rhino takes neither of these; Curva follows the same rule.
            (&["Distances=2"], "Distances=2,2"),
            (&["Distances=2,3"], "Distances=2,3"),
        ] {
            let (mut doc, mut processor) = start();
            for word in typed {
                processor.submit(&mut doc, word);
            }
            let options = processor.options();
            assert!(
                options.iter().any(|(_, l)| l == want),
                "{typed:?}: {options:?}"
            );
        }
        // Cancelled at the second, the first is kept and the second is not changed.
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "Distances");
        processor.submit(&mut doc, "2");
        processor.cancel(&mut doc);
        processor.submit(&mut doc, "chamfer");
        let options = processor.options();
        assert!(
            options.iter().any(|(_, l)| l == "Distances=2,1"),
            "{options:?}"
        );
    }

    #[test]
    fn it_is_one_undo_step() {
        let (mut doc, mut processor) = start();
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 9.0, 0.0]);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn the_preview_shows_the_cut_before_the_second_click() {
        let (mut doc, mut processor) = start();
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        assert_eq!(processor.preview(&doc, Some([10.0, 9.0, 0.0]), "").len(), 3);
        assert_eq!(doc.state().objects.len(), 2);
    }

    /// Two picks on one polyline's segments that are the same curve say why nothing is cut.
    #[test]
    fn two_picks_on_one_curve_say_there_is_no_corner() {
        let mut doc = Document::default();
        let path = vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]];
        doc.add(Curve::polyline(path, false).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "chamfer");
        processor.click(&mut doc, [5.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 5.0, 0.0]);
        let last = processor.log().last().cloned().unwrap_or_default();
        assert!(last.contains("one curve"), "{last}");
        assert_eq!(doc.state().objects.len(), 1);
    }
}

#[cfg(test)]
mod starting_distance_tests {
    use crate::Processor;
    use curva_document::{Document, Unit};

    /// Chamfer's two distances start at 1 mm in every unit: 0.001 m in a metre model, a millimetre model
    /// keeps 1.
    fn distances_label(unit: Unit) -> String {
        let mut doc = Document::default();
        doc.set_unit(unit, false);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "chamfer");
        processor
            .options()
            .into_iter()
            .find(|(name, _)| *name == "Distances")
            .map(|(_, label)| label)
            .unwrap_or_default()
    }

    #[test]
    fn the_starting_distances_are_one_millimetre_in_each_unit() {
        assert!(distances_label(Unit::Millimetres).contains('1'));
        assert!(distances_label(Unit::Metres).contains("0.001"));
    }
}
