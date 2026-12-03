//! `Fillet`, as in Rhino: rounds the corner between two curves, keeping the sides clicked. A
//! number typed at either prompt sets `Radius`. `Join`, `Trim` and `ExtendArcsBy` are Rhino's;
//! `ExtendOtherCurvesBy` and `Dynamic` are still to come (`docs/commands/rhino-reference.md`).

use super::corner::{ARCS_BY, JOIN, TRIM, arc_choices, arcs_by, corner_made, offered};
use crate::Message;
use crate::commands::curve_at;
use crate::recipe::{Context, Made, ON_CURVE, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{fillet_reaching, gap};

const RADIUS: &str = "Radius";

/// The recipe.
#[derive(Default)]
pub struct Fillet;

impl Recipe for Fillet {
    const NAME: &'static str = "fillet";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(RADIUS, 1.0, true),
        OptionDef::toggle(JOIN, false),
        OptionDef::toggle(TRIM, true),
        OptionDef::name(ARCS_BY, "Arc"),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        arc_choices(option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let pick = |prompt| offered(cx, StepDef::pick(prompt).number_sets(RADIUS), RADIUS);
        let mut steps = vec![pick("prompt.fillet.first")];
        if !cx.values.is_empty() {
            steps.push(pick("prompt.fillet.second"));
        }
        steps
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
        let same = first_id == second_id;
        if same && gap(a, b) <= ON_CURVE {
            return Ok(Made::default());
        }
        let radius = cx.number(RADIUS);
        let mut parts = fillet_reaching((&first, a), (&second, b), radius, same, arcs_by(cx))
            .map_err(failed)?
            .into_iter();
        let made = match (parts.next(), parts.next()) {
            (Some(one), Some(two)) => {
                corner_made(cx, (first_id, one), (second_id, two), parts.next())?
            }
            // Two segments of one polyline: it is rounded in place.
            (one, _) => Made {
                replace: one
                    .map(|c| (first_id, Shape::Curve(c)))
                    .into_iter()
                    .collect(),
                ..Made::default()
            },
        };
        Ok(Made {
            message: Some(Message::new("done.fillet")),
            ..made
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn two_segments_of_a_drawn_polyline_and_of_a_rectangle_are_filleted() {
        for drawn in [
            &["polyline", "0,0", "10,0", "10,10", ""][..],
            &["rectangle", "0,0", "10,10"][..],
        ] {
            let mut doc = Document::default();
            let mut processor = Processor::default();
            for typed in drawn {
                processor.submit(&mut doc, typed);
            }
            for typed in ["fillet", "2"] {
                processor.submit(&mut doc, typed);
            }
            processor.click(&mut doc, [5.0, 0.0, 0.0]);
            processor.click(&mut doc, [10.0, 5.0, 0.0]);
            let lengths: Vec<f64> = doc
                .state()
                .objects
                .iter()
                .map(|o| o.curve().unwrap().length().unwrap())
                .collect();
            let corner = 2.0 * 2.0 - std::f64::consts::PI;
            let expected = if drawn[0] == "polyline" { 20.0 } else { 40.0 } - corner;
            assert_eq!(lengths.len(), 1, "{drawn:?}: one curve, {lengths:?}");
            assert!(
                (lengths[0] - expected).abs() < 1e-6,
                "{drawn:?}: {lengths:?}"
            );
        }
    }

    /// The issue's line and arc, drawn as the testing stream drew them (#845), and the lengths
    /// left after `command` with its defaults and the two clicks.
    fn line_and_arc_after(command: &str) -> Vec<f64> {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        // Through the exact point at 135 degrees on the circle round 5,0,0 of radius 5.
        let through = format!("{},{}", 5.0 - 5.0 * 0.5_f64.sqrt(), 5.0 * 0.5_f64.sqrt());
        for typed in [
            "line",
            "-10,0",
            "0,0",
            "arc",
            "startpoint",
            "0,0",
            "5,5",
            &through,
            command,
        ] {
            processor.submit(&mut doc, typed);
        }
        processor.click(&mut doc, [-5.0, 0.0, 0.0]);
        let on_arc = [5.0 - 5.0 * 0.5_f64.sqrt(), 5.0 * 0.5_f64.sqrt(), 0.0];
        processor.click(&mut doc, on_arc);
        doc.state()
            .objects
            .iter()
            .map(|o| o.curve().unwrap().length().unwrap())
            .collect()
    }

    #[test]
    fn a_line_and_an_arc_are_filleted_and_chamfered_as_in_rhino() {
        // Rhino 8 (#845). Fillet, Radius=1: the line left 9.083920, the arc 7.016741, the
        // fillet 1.403348. Chamfer, Distances=1,1: the line left 9, the arc 6.852307, the
        // chamfer 1.483240.
        for (command, want) in [
            ("fillet", [1.403_348, 7.016_741, 9.083_920]),
            ("chamfer", [1.483_240, 6.852_307, 9.0]),
        ] {
            let mut lengths = line_and_arc_after(command);
            lengths.sort_by(f64::total_cmp);
            assert_eq!(lengths.len(), 3, "{command}: {lengths:?}");
            for (got, want) in lengths.iter().zip(want) {
                assert!((got - want).abs() < 1e-5, "{command}: {lengths:?}");
            }
        }
    }

    fn start() -> (Document, Processor) {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.add(Curve::line([10.0, 0.0, 0.0], [10.0, 10.0, 0.0]).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "fillet");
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
    fn two_clicks_round_the_corner_at_the_current_radius() {
        let (mut doc, mut processor) = start();
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 9.0, 0.0]);
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.len(), 3);
        let expected = 18.0 + std::f64::consts::FRAC_PI_2;
        assert!((total(&doc) - expected).abs() < 1e-6);
    }

    #[test]
    fn a_typed_radius_is_used_and_remembered() {
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "3");
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 9.0, 0.0]);
        let expected = 14.0 + 3.0 * std::f64::consts::FRAC_PI_2;
        assert!((total(&doc) - expected).abs() < 1e-6);
        assert_eq!(doc.remembered("fillet.radius"), Some(3.0));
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
    fn two_segments_of_one_polyline_round_into_one_curve() {
        let mut doc = Document::default();
        let path = vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]];
        doc.add(Curve::polyline(path, false).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "fillet");
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 9.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 1);
        let expected = 18.0 + std::f64::consts::FRAC_PI_2;
        assert!((total(&doc) - expected).abs() < 1e-6);
    }

    #[test]
    fn a_line_and_an_arc_round_together() {
        let mut doc = Document::default();
        doc.add(Curve::line([30.0, 0.0, 0.0], [10.0, 0.0, 0.0]).unwrap());
        let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        doc.add(Curve::arc([0.0; 3], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0], x, y).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "fillet");
        processor.click(&mut doc, [28.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0 * 0.5_f64.cos(), 10.0 * 0.5_f64.sin(), 0.0]);
        assert_eq!(doc.state().objects.len(), 3);
    }
    #[test]
    fn a_click_on_nothing_keeps_asking() {
        let (mut doc, mut processor) = start();
        processor.click(&mut doc, [50.0, 50.0, 0.0]);
        assert!(processor.is_running());
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn a_radius_too_large_changes_nothing() {
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "50");
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 9.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 2);
        assert!((total(&doc) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn the_preview_shows_the_rounded_corner_before_the_second_click() {
        let (mut doc, mut processor) = start();
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        let shown = processor.preview(&doc, Some([10.0, 9.0, 0.0]), "");
        assert_eq!(shown.len(), 3);
        assert_eq!(doc.state().objects.len(), 2);
    }
}
