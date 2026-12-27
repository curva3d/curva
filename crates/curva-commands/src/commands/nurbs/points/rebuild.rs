//! `Rebuild`, as in Rhino: remakes smooth curves with a chosen number of control points, on
//! uniform knots, keeping their ends (#716, #858). `Degree` (3), `DeleteInput` (Yes) and
//! `PreserveEndTangents` (No) are Rhino's (#849), and `CurrentLayer` (No) puts the rebuilt copies on
//! the current layer, from Rhino's help, not confirmed in Rhino; with `DeleteInput=No` the rebuilt curve is added
//! beside the old one. A closed curve stays closed, smooth all the way round (#870).

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::curves_of;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Curve, KernelError};

/// Most points a rebuilt curve can have.
const MOST_POINTS: usize = 1_000;

fn valid_points(typed: f64) -> Option<usize> {
    (typed >= 2.0 && typed.fract() == 0.0 && typed <= MOST_POINTS as f64).then_some(typed as usize)
}

fn rebuilt(
    curve: &Curve,
    points: usize,
    degree: usize,
    keep_tangents: bool,
) -> Result<Option<Curve>, KernelError> {
    if matches!(curve, Curve::Point { .. }) {
        return Ok(None);
    }
    curve.rebuilt(points, degree, keep_tangents).map(Some)
}

/// The recipe.
#[derive(Default)]
pub struct Rebuild;

impl Recipe for Rebuild {
    const NAME: &'static str = "rebuild";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::whole("Degree", 3, 1, 11),
        OptionDef::toggle("DeleteInput", true),
        OptionDef::toggle("PreserveEndTangents", false),
        OptionDef::toggle("CurrentLayer", false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.rebuild.objects")
                .curves()
                .offering(&[]),
        ];
        if !cx.values.is_empty() {
            steps.push(StepDef::number("prompt.rebuild.points"));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(ids)), Some(typed)) =
            (cx.values.first(), cx.values.get(1).and_then(Value::number))
        else {
            return Ok(Made::default());
        };
        let Some(points) = valid_points(typed) else {
            return Err(Message::new("error.bad_points"));
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let degree = cx.number("Degree").clamp(1.0, 11.0) as usize;
        // Rhino refuses a count the degree cannot use.
        if points <= degree {
            return Err(Message::with(
                "error.points_for_degree",
                vec![degree.to_string(), (degree + 1).to_string()],
            ));
        }
        let keep_tangents = cx.toggle("PreserveEndTangents");
        let keep_input = !cx.toggle("DeleteInput");
        // A replacement keeps its input's layer, so with `CurrentLayer` the input is removed and
        // its rebuilt copy is added on the current layer.
        let to_current = cx.toggle("CurrentLayer");
        let mut made = Made::default();
        for (id, curve) in curves_of(cx.doc, ids) {
            let Some(new) =
                rebuilt(&curve, points, degree, keep_tangents).map_err(|e| failed(&e))?
            else {
                continue;
            };
            if keep_input || to_current {
                if !keep_input {
                    made.remove.push(id);
                }
                made.derived.push(Derived {
                    shape: Shape::Curve(new),
                    from: id,
                    history: None,
                });
            } else {
                made.replace.push((id, Shape::Curve(new)));
            }
        }
        let count = made.replace.len() + made.derived.len();
        if count == 0 {
            return Err(Message::new("error.nothing_to_rebuild"));
        }
        // `CurrentLayer` puts the rebuilt copies on the current layer; the default keeps each input's.
        if to_current {
            made.output_layer = Some(cx.doc.current_layer());
        }
        made.message = Some(Message::with("done.rebuild", vec![count.to_string()]));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn selected_smooth() -> Document {
        let path = vec![
            [0.0; 3],
            [10.0, 5.0, 0.0],
            [20.0, -3.0, 0.0],
            [30.0, 0.0, 0.0],
        ];
        let mut doc = Document::default();
        let id = doc.add(Curve::interpolated(path, false).unwrap());
        doc.select(&[id]);
        doc
    }

    #[test]
    fn a_smooth_curve_gets_the_number_of_points_asked_for_and_keeps_its_ends() {
        let mut doc = selected_smooth();
        run(&mut doc, &["rebuild", "12"]);
        // Twelve control points, as Rhino's Rebuild gives, on a curve keeping its ends.
        let points = doc.state().objects[0]
            .curve()
            .unwrap()
            .control_points()
            .unwrap();
        assert_eq!(points.len(), 12);
        assert!(curva_kernel::gap(points[0], [0.0; 3]) < 1e-6);
        assert!(curva_kernel::gap(points[11], [30.0, 0.0, 0.0]) < 1e-6);
    }

    #[test]
    fn lines_and_circles_are_rebuilt_as_in_rhino() {
        // Rhino 8 (#870): a 10-long line with 5 points of degree 2 has them at 0, 1.66667, 5,
        // 8.33333 and 10; a circle of radius 5 with 8 of degree 3 is 31.396907 long and closed.
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        run(&mut doc, &["rebuild", "Degree", "2", "5"]);
        let points = doc.state().objects[0]
            .curve()
            .unwrap()
            .control_points()
            .unwrap();
        assert_eq!(points.len(), 5);
        for (got, want) in points.iter().zip([0.0, 1.66667, 5.0, 8.33333, 10.0]) {
            assert!((got[0] - want).abs() < 1e-4, "{points:?}");
        }
        let mut doc = Document::default();
        let circle = doc.add(Curve::circle([0.0; 3], 5.0).unwrap());
        doc.select(&[circle]);
        run(&mut doc, &["rebuild", "8"]);
        let made = doc.state().objects[0].curve().unwrap();
        assert!((made.length().unwrap() - 31.396_907).abs() < 1e-3);
        assert!(made.is_closed().unwrap());
    }

    #[test]
    fn a_bad_count_changes_nothing() {
        let mut doc = selected_smooth();
        let before = doc.state().clone();
        run(&mut doc, &["rebuild", "1"]);
        assert_eq!(doc.state(), &before);
    }

    #[test]
    fn degree_and_delete_input_are_rhinos_options() {
        // Rhino 8's Rebuild offers Degree (3) and DeleteInput (Yes) (#849).
        let mut doc = selected_smooth();
        run(&mut doc, &["rebuild", "Degree", "5", "8"]);
        let curve = doc.state().objects[0].curve().unwrap().clone();
        let spline = curva_kernel::Spline::of(&curve).unwrap();
        assert_eq!((spline.degree, spline.points.len()), (5, 8));
        assert_eq!(doc.state().objects.len(), 1, "the old curve deleted");
        // Kept: the rebuilt curve is added beside it.
        let mut doc = selected_smooth();
        run(&mut doc, &["rebuild", "DeleteInput", "6"]);
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn too_few_points_for_the_degree_change_nothing() {
        // Rhino 8 refuses a PointCount the degree cannot use (#858).
        for typed in [&["rebuild", "3"][..], &["rebuild", "Degree", "5", "5"]] {
            let mut doc = selected_smooth();
            let before = doc.state().clone();
            run(&mut doc, typed);
            assert_eq!(doc.state().objects, before.objects, "{typed:?}");
        }
    }

    #[test]
    fn the_preview_follows_a_typed_count() {
        let mut doc = selected_smooth();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "rebuild");
        assert_eq!(processor.preview(&doc, None, "8").len(), 1);
    }

    #[test]
    fn current_layer_puts_the_rebuilt_curve_on_the_current_layer() {
        let mut doc = selected_smooth();
        let input_layer = doc.state().objects[0].layer;
        let current = doc.add_layer("Current".to_owned());
        doc.set_current_layer(current);
        run(&mut doc, &["rebuild", "CurrentLayer", "12"]);
        assert_ne!(current, input_layer);
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(doc.state().objects[0].layer, current);
    }

    #[test]
    fn without_current_layer_the_rebuilt_curve_keeps_its_input_layer() {
        let mut doc = selected_smooth();
        let input_layer = doc.state().objects[0].layer;
        let current = doc.add_layer("Current".to_owned());
        doc.set_current_layer(current);
        run(&mut doc, &["rebuild", "12", ""]);
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(doc.state().objects[0].layer, input_layer);
    }
}
