//! `Curve`: a control-point curve, as in Rhino. Click points, Enter to finish, or `Close` once
//! there are three. `Degree` is remembered; `Undo` takes back the last point. `AutoClose` closes the
//! curve when the last point is picked back on the first. `Sharp` closes it at the first point
//! with a corner there (not periodic), from three points; Rhino's `PersistentClose` is still to come
//! (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_document::Shape;
use curva_kernel::Curve;

const DEGREE: &str = "Degree";
const CLOSE: &str = "Close";
const SHARP: &str = "Sharp";
const AUTO_CLOSE: &str = "AutoClose";

/// The recipe.
#[derive(Default)]
pub struct CurveCommand;

impl Recipe for CurveCommand {
    const NAME: &'static str = "curve";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::whole(DEGREE, 3, 1, 11),
        OptionDef::finish(CLOSE),
        OptionDef::finish(SHARP),
        OptionDef::undo(),
        OptionDef::toggle(AUTO_CLOSE, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = point_run(cx, "prompt.curve.start", "prompt.curve.next", 2);
        let offered: &[&'static str] = match run_points(cx).len() {
            0 => &[DEGREE, AUTO_CLOSE],
            1 | 2 => &[DEGREE, AUTO_CLOSE, "Undo"],
            _ => &[DEGREE, AUTO_CLOSE, CLOSE, SHARP, "Undo"],
        };
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(offered);
        }
        steps
    }

    /// Ends only with enough points: the command stays open and asks again otherwise.
    fn finish_check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if run_points(cx).len() < 2 {
            return Err(Message::new("error.curve_two_points"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut points = run_points(cx);
        if points.len() < 2 {
            return Err(Message::new("error.curve.too_few_points"));
        }
        // AutoClose: a last point picked back on the first closes the curve, and that point is
        // not kept twice.
        let auto = cx.toggle(AUTO_CLOSE)
            && points.len() >= 3
            && curva_kernel::gap(points[0], points[points.len() - 1]) < 1e-9;
        if auto {
            points.pop();
        }
        let count = points.len();
        // The degree is whole and from 1 to 11, so this cast is exact.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let degree = cx.number(DEGREE) as usize;
        let closed = cx.mode == Some(CLOSE) || auto;
        if cx.mode == Some(SHARP) {
            // Sharp: the curve ends where it starts, with a corner there, so it is not periodic.
            if count < 3 {
                return Err(Message::new("error.curve_sharp"));
            }
            points.push(points[0]);
        } else if closed {
            // Rhino's closed curve starts by the first point picked, so its control points begin
            // so many before it (#893, measured at degrees 1 to 6).
            points.rotate_right((degree.clamp(1, count - 1) - 1) / 2);
        }
        let curve = Curve::control_point(points, degree, closed)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        Ok(Made {
            add: vec![Shape::Curve(curve)],
            message: Some(Message::with("done.curve", vec![count.to_string()])),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Curve, gap};

    fn only_curve(doc: &Document) -> Curve {
        doc.state().objects[0].curve().unwrap().clone()
    }

    /// A curve with one point, finished with Enter, says it needs two rather than ending silently.
    #[test]
    fn one_point_says_a_curve_needs_two() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["curve", "0,0", ""]);
        let last = processor.log().last().cloned().unwrap_or_default();
        assert!(last.contains("at least two"), "{last}");
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn sharp_ends_where_it_starts() {
        let mut doc = Document::default();
        run(&mut doc, &["curve", "0,0", "10,0", "5,8", "sharp"]);
        let points = only_curve(&doc).sample().unwrap();
        let (first, last) = (points[0], points[points.len() - 1]);
        assert!(curva_kernel::gap(first, last) < 1e-9);
        assert!(curva_kernel::gap(first, [0.0, 0.0, 0.0]) < 1e-9);
    }

    #[test]
    fn sharp_with_two_points_makes_nothing() {
        let mut doc = Document::default();
        run(&mut doc, &["curve", "0,0", "10,0", "sharp"]);
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn autoclose_closes_when_the_last_point_is_back_on_the_first() {
        // The same curve as Close, reached by picking the first point again with AutoClose on.
        let mut closed_by_option = Document::default();
        run(
            &mut closed_by_option,
            &["curve", "0,0", "5,8", "10,-3", "close"],
        );
        let mut auto = Document::default();
        run(
            &mut auto,
            &["curve", "autoclose", "0,0", "5,8", "10,-3", "0,0", ""],
        );
        let want = only_curve(&closed_by_option).length().unwrap();
        let got = only_curve(&auto).length().unwrap();
        assert!((got - want).abs() < 1e-9, "{got} vs {want}");
    }

    #[test]
    fn has_one_control_point_per_click_and_runs_from_first_to_last() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["curve", "0,0", "5,8", "10,-3", "15,2", "20,0", ""],
        );
        let curve = only_curve(&doc);
        let Curve::Nurbs { points, degree, .. } = &curve else {
            panic!("not a control-point curve");
        };
        assert_eq!((points.len(), *degree), (5, 3));
        let path = curve.sample().unwrap();
        assert!(gap(path[0], [0.0, 0.0, 0.0]) < 1e-6);
        assert!(gap(path[path.len() - 1], [20.0, 0.0, 0.0]) < 1e-6);
    }

    #[test]
    fn close_joins_it_round() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["curve", "0,0", "10,0", "10,10", "0,10", "close"],
        );
        let path = only_curve(&doc).sample().unwrap();
        assert!(gap(path[0], path[path.len() - 1]) < 1e-6);
    }

    #[test]
    fn a_closed_curve_starts_where_rhinos_does() {
        // Rhino 8, 3 December 2026 (#893): where it starts along X, and its length, at each degree.
        for (degree, start, length) in [
            ("1", 0.0, 47.387_751),
            ("2", 5.0, 42.480_371),
            ("3", 1.0, 40.451_382),
            ("4", 4.916_67, 38.745_848),
            ("5", 1.35, 37.232_411),
            ("6", 4.826_39, 35.844_627),
        ] {
            let mut doc = Document::default();
            let points = ["0,0", "10,0", "12,6", "5,9", "-2,5", "-6,2", "-4,-3"];
            let words = [&["curve", "degree", degree][..], &points, &["close"]].concat();
            run(&mut doc, &words);
            let curve = only_curve(&doc);
            let at = curve.sample().unwrap()[0];
            // Rhino was measured in a side view, so only X is known at every degree.
            assert!((at[0] - start).abs() < 1e-4, "degree {degree}: {at:?}");
            let got = curve.length().unwrap();
            assert!((got - length).abs() < 1e-3, "degree {degree}: {got}");
        }
        let mut doc = Document::default();
        run(
            &mut doc,
            &["curve", "0,0", "10,0", "12,6", "5,9", "-2,5", "close"],
        );
        let at = only_curve(&doc).sample().unwrap()[0];
        assert!(gap(at, [4.0 / 3.0, 5.0 / 6.0, 0.0]) < 1e-9, "{at:?}");
    }

    #[test]
    fn a_closed_curves_points_are_in_rhinos_order_and_move_as_there() {
        // Rhino 8, 3 December 2026 (#887, #893): the points as shown, and the length after each
        // of two is moved by 2 along X.
        let mut doc = Document::default();
        run(
            &mut doc,
            &["curve", "0,0", "10,0", "12,6", "5,9", "-2,5", "close"],
        );
        let curve = only_curve(&doc);
        let points = curve.control_points().unwrap();
        let rhino = [
            [-2.0, 5.0],
            [0.0, 0.0],
            [10.0, 0.0],
            [12.0, 6.0],
            [5.0, 9.0],
        ];
        assert_eq!(points.len(), rhino.len());
        for (got, [x, y]) in points.iter().zip(rhino) {
            assert!(gap(*got, [x, y, 0.0]) < 1e-9, "{points:?}");
        }
        for (index, want) in [(0, 28.863_843), (2, 32.142_308)] {
            let mut moved = points.clone();
            moved[index][0] += 2.0;
            let made = curve.with_control_points(moved).unwrap();
            let length = made.length().unwrap();
            assert!((length - want).abs() < 1e-3, "point {index}: {length}");
        }
    }

    #[test]
    fn the_degree_is_an_option_and_is_remembered() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["curve", "degree", "2", "0,0", "5,5", "10,0", "15,5", ""],
        );
        run(&mut doc, &["curve", "0,0", "5,5", "10,0", "15,5", ""]);
        for object in &doc.state().objects {
            assert!(matches!(
                object.curve(),
                Some(Curve::Nurbs { degree: 2, .. })
            ));
        }
    }

    #[test]
    fn a_degree_out_of_range_is_refused() {
        let mut doc = Document::default();
        run(&mut doc, &["curve", "degree", "12"]);
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn undo_takes_back_a_point() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["curve", "0,0", "5,5", "99,99", "undo", "10,0", ""],
        );
        let Some(Curve::Nurbs { points, degree, .. }) = doc.state().objects[0].curve() else {
            panic!("not a control-point curve");
        };
        // Three points allow degree 2 at most.
        assert_eq!((points.len(), *degree), (3, 2));
    }
}

#[cfg(test)]
mod finish_tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn one_point_then_enter_stays_open_with_the_reason() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["curve", "0,0", ""]);
        assert!(processor.prompt().unwrap().contains("two points"));
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn enter_with_no_point_ends_with_one_line() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["curve", ""]);
        assert!(processor.prompt().is_none());
        assert!(processor.log().last().is_some());
        assert!(doc.state().objects.is_empty());
    }
}
