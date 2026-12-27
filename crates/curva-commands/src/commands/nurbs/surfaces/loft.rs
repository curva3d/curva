//! `Loft`: stretches a skin through curves in the order they were made, as in Rhino. The ends
//! are left open, or `Closed` continues the surface past the last curve round to the first.
//! Rhino's seams, `Style`, tangents and `Rebuild` are still to come
//! (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::commands::curves_of;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Body, Curve};

const CLOSED: &str = "Closed";

/// The recipe.
#[derive(Default)]
pub struct Loft;

impl Recipe for Loft {
    const NAME: &'static str = "loft";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(CLOSED, false)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.loft.objects")
                .curves()
                .at_least(2)
                .offering(&[CLOSED]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(chosen)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let curves: Vec<(u64, Curve)> = curves_of(cx.doc, chosen)
            .into_iter()
            .filter(|(_, curve)| !matches!(curve, Curve::Point { .. }))
            .collect();
        if curves.len() < 2 {
            return Err(Message::new("error.loft.two"));
        }
        let sections: Vec<Curve> = curves.iter().map(|(_, curve)| curve.clone()).collect();
        let body = if cx.toggle(CLOSED) {
            // As in Rhino 8: a closed loft needs three shape curves to go round.
            if sections.len() < 3 {
                return Err(Message::new("error.loft.closed_three"));
            }
            Body::lofted_closed(&sections)
        } else {
            Body::lofted(&sections, false)
        }
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        Ok(Made {
            derived: vec![Derived {
                shape: Shape::Body(body),
                from: curves[0].0,
                history: Some(curva_document::Recipe::loft(
                    curves
                        .iter()
                        .map(|(id, _)| curva_document::LoftInput::Linked(*id))
                        .collect(),
                )),
            }],
            message: Some(Message::new("done.loft")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn two_circles_make_a_tube() {
        let mut doc = Document::default();
        let a = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        let b = doc.add(Curve::circle([0.0, 0.0, 3.0], 2.0).unwrap());
        doc.select(&[a, b]);
        let mut processor = run(&mut doc, &["loft"]);
        let area = doc.state().objects[2].shape.body().unwrap().area().unwrap();
        assert!((area - std::f64::consts::TAU * 2.0 * 3.0).abs() < 1e-6);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn a_loft_remembers_its_curves_and_follows_them() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let a = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        let b = doc.add(Curve::circle([0.0, 0.0, 3.0], 2.0).unwrap());
        doc.select(&[a, b]);
        let _ = run(&mut doc, &["loft"]);
        let lofted = doc.state().objects[2].id;
        assert_eq!(
            doc.recipe_of(lofted),
            Some(curva_document::Recipe::loft(vec![
                curva_document::LoftInput::Linked(a),
                curva_document::LoftInput::Linked(b),
            ]))
        );
        let before = doc.state().objects[2].shape.body().unwrap().area().unwrap();
        doc.replace(b, Curve::circle([0.0, 0.0, 3.0], 4.0).unwrap());
        doc.refresh_history();
        let after = doc.state().objects[2].shape.body().unwrap().area().unwrap();
        assert!(
            after > before,
            "the loft follows its edited curve: {before} -> {after}"
        );
    }

    #[test]
    fn one_curve_is_not_enough() {
        let mut doc = Document::default();
        let a = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        doc.select(&[a]);
        let processor = run(&mut doc, &["loft"]);
        assert!(processor.is_running());
        assert_eq!(doc.state().objects.len(), 1);
    }

    /// As Rhino 8: `Closed` continues the surface past the last curve round to the first one.
    #[test]
    fn closed_lofts_round_from_the_last_curve_to_the_first() {
        let mut doc = Document::default();
        let a = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        let b = doc.add(Curve::circle([0.0, 0.0, 2.0], 1.0).unwrap());
        let c = doc.add(Curve::circle([0.0, 0.0, 4.0], 2.0).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "loft");
        processor.submit(&mut doc, "closed");
        doc.select(&[a, b, c]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        let body = doc.state().objects[3].shape.body().unwrap();
        // One face closed round on itself, not an open skin.
        assert!(body.is_solid());
        assert_eq!(body.counts().unwrap()[0], 1);
        assert!(body.bounds().unwrap().1[2] > 4.0);
    }

    /// As Rhino 8: a closed loft needs three shape curves; two with `Closed` is refused.
    #[test]
    fn closed_loft_with_two_curves_is_refused() {
        let mut doc = Document::default();
        let a = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        let b = doc.add(Curve::circle([0.0, 0.0, 3.0], 2.0).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "loft");
        processor.submit(&mut doc, "closed");
        doc.select(&[a, b]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.len(), 2);
    }
}

#[cfg(test)]
mod file_tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    /// A loft made by the command keeps its memory through a .3dm file: saved, opened, and the
    /// curve moved, the loft follows.
    #[test]
    fn a_loft_saved_and_opened_follows_a_curve_moved_after() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let a = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        let b = doc.add(Curve::circle([0.0, 0.0, 3.0], 2.0).unwrap());
        doc.select(&[a, b]);
        let _ = run(&mut doc, &["loft"]);
        let (model, _) = curva_3dm::export::export_document(&doc, None);
        let bytes = curva_3dm::write::write(&model);
        let mut back = curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap()).0;
        back.set_recording_history(true);
        let lofted = back
            .state()
            .objects
            .iter()
            .find(|o| o.recipe.is_some())
            .unwrap()
            .clone();
        let before = lofted.shape.body().unwrap().area().unwrap();
        let moved = match lofted.recipe.as_ref().unwrap().inputs()[1] {
            curva_document::LoftInput::Linked(id) => id,
            curva_document::LoftInput::Copied(_) => panic!("linked to the curve"),
            curva_document::LoftInput::Solid { .. } => panic!("linked to the curve"),
        };
        back.replace(moved, Curve::circle([0.0, 0.0, 3.0], 4.0).unwrap());
        back.refresh_history();
        let after = back
            .state()
            .objects
            .iter()
            .find(|o| o.id == lofted.id)
            .unwrap()
            .shape
            .body()
            .unwrap()
            .area()
            .unwrap();
        assert!(
            after > before,
            "the loft follows its curve: {before} -> {after}"
        );
    }
}
