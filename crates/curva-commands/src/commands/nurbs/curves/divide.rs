//! `Divide`, as in Rhino: places points at equal distances along curves, or splits the curves
//! there. `Length` divides by a distance instead of into a number of segments (#849).

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::curves_of;
use crate::recipe::{Context, Derived, Edit, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::Curve;

/// Most segments a curve can be divided into.
const MOST_SEGMENTS: f64 = 10_000.0;
const LENGTH: &str = "Length";
const SPLIT: &str = "Split";
const MARK_ENDS: &str = "MarkEnds";
const GROUP: &str = "GroupOutput";

/// The recipe.
#[derive(Default)]
pub struct Divide;

impl Recipe for Divide {
    const NAME: &'static str = "divide";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::mode(LENGTH),
        OptionDef::toggle(SPLIT, false),
        OptionDef::toggle(MARK_ENDS, true),
        OptionDef::toggle(GROUP, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.divide.objects")
                .curves()
                .offering(&[]),
        ];
        if !cx.values.is_empty() {
            steps.push(if cx.mode == Some(LENGTH) {
                StepDef::number("prompt.divide.length").offering(&[SPLIT, MARK_ENDS, GROUP])
            } else {
                StepDef::number("prompt.divide.segments")
            });
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(typed) = number(cx, 1) else {
            return Ok(Made::default());
        };
        let by_length = cx.mode == Some(LENGTH);
        if by_length && typed <= 0.0 {
            return Err(Message::new("error.bad_distance"));
        }
        if !by_length && !(typed.fract() == 0.0 && (1.0..=MOST_SEGMENTS).contains(&typed)) {
            return Err(Message::new("error.bad_segments"));
        }
        let split = cx.toggle(SPLIT);
        let mut made = Made::default();
        let mut groups = Vec::new();
        for (id, curve) in curves_of(cx.doc, objects(cx, 0)) {
            let mut points = if by_length {
                curve.divided_by_length(typed)
            } else {
                curve.divided(typed as usize)
            }
            .map_err(|e| failed(&e))?;
            let parts = if split {
                // Rhino leaves the pieces in place of the curve, and no points.
                let pieces = curve.cut_at(&points).map_err(|e| failed(&e))?;
                if pieces.len() < 2 {
                    continue;
                }
                made.remove.push(id);
                pieces
            } else {
                if !cx.toggle(MARK_ENDS) {
                    // One division gives the curve's ends, a closed curve's only its start.
                    let ends = curve.divided(1).map_err(|e| failed(&e))?;
                    points.retain(|p| ends.iter().all(|end| curva_kernel::gap(*p, *end) > 1e-6));
                }
                groups.push(points.len());
                points.into_iter().map(|at| Curve::Point { at }).collect()
            };
            made.derived.extend(parts.into_iter().map(|part| Derived {
                shape: Shape::Curve(part),
                from: id,
                history: None,
            }));
        }
        let done = if split {
            "done.divide.split"
        } else {
            "done.divide"
        };
        if cx.toggle(GROUP) && !split {
            // One group for each curve's points, as Rhino.
            made.edits.push(Edit::GroupNew(groups));
        }
        made.message = Some(Message::with(done, vec![made.derived.len().to_string()]));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn selected(curve: Curve) -> Document {
        let mut doc = Document::default();
        let id = doc.add(curve);
        doc.select(&[id]);
        doc
    }

    #[test]
    fn a_line_gets_a_point_at_each_end_and_division() {
        let mut doc = selected(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        run(&mut doc, &["divide", "5"]);
        assert_eq!(doc.state().objects.len(), 7);
        assert_eq!(
            *doc.state().objects[3].curve().unwrap(),
            Curve::Point {
                at: [4.0, 0.0, 0.0]
            }
        );
    }

    #[test]
    fn a_closed_curve_does_not_repeat_its_start() {
        let mut doc = selected(Curve::circle([0.0; 3], 5.0).unwrap());
        run(&mut doc, &["divide", "4"]);
        assert_eq!(doc.state().objects.len(), 5);
    }

    #[test]
    fn length_marks_every_so_far_from_the_start() {
        // Rhino 8, -Divide Length on a 10-long line (#849): the end is marked only where a length
        // falls on it, or when the length is longer than the curve.
        for (length, want) in [
            ("3", &[0.0, 3.0, 6.0, 9.0][..]),
            ("5", &[0.0, 5.0, 10.0]),
            ("20", &[0.0, 10.0]),
        ] {
            let mut doc = selected(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
            run(&mut doc, &["divide", "Length", length]);
            let at: Vec<f64> = doc.state().objects[1..]
                .iter()
                .map(|o| match o.curve().unwrap() {
                    Curve::Point { at } => at[0],
                    other => panic!("{other:?}"),
                })
                .collect();
            assert_eq!(at.len(), want.len(), "{length}: {at:?}");
            for (got, want) in at.iter().zip(want) {
                assert!((got - want).abs() < 1e-9, "{length}: {at:?}");
            }
        }
    }

    #[test]
    fn length_and_split_go_together_and_round_a_circle() {
        // Rhino 8 (#849): a 10-long line by 3 splits into 3, 3, 3 and 1; a circle of radius 5 by
        // 10 is marked 4 times, and splits into 10, 10, 10 and 1.4159.
        let circle = || Curve::circle([0.0; 3], 5.0).unwrap();
        let line = Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap();
        for (curve, typed, want) in [
            (line, "3", [1.0, 3.0, 3.0, 3.0]),
            (circle(), "10", [1.415_927, 10.0, 10.0, 10.0]),
        ] {
            let mut doc = selected(curve);
            run(&mut doc, &["divide", "Length", "Split", typed]);
            let mut lengths: Vec<f64> = doc
                .state()
                .objects
                .iter()
                .map(|o| o.curve().unwrap().length().unwrap())
                .collect();
            lengths.sort_by(f64::total_cmp);
            assert_eq!(lengths.len(), 4, "{lengths:?}");
            for (got, want) in lengths.iter().zip(want) {
                assert!((got - want).abs() < 1e-3, "{lengths:?}");
            }
        }
        let mut doc = selected(circle());
        run(&mut doc, &["divide", "Length", "10"]);
        assert_eq!(doc.state().objects.len(), 5);
    }

    #[test]
    fn without_mark_ends_the_curves_ends_get_no_point() {
        // Rhino 8, -Divide MarkEnds=No: 4 segments of a 10-long line leave 2.5, 5 and 7.5; a
        // length of 3 leaves 3, 6 and 9; a circle loses the point at its start.
        for (curve, typed, want) in [
            (Curve::line([0.0; 3], [10.0, 0.0, 0.0]), &["4"][..], 3),
            (Curve::line([0.0; 3], [10.0, 0.0, 0.0]), &["Length", "3"], 3),
            (Curve::circle([0.0; 3], 5.0), &["4"], 3),
        ] {
            let mut doc = selected(curve.unwrap());
            let mut lines = vec!["divide", "MarkEnds"];
            lines.extend(typed);
            run(&mut doc, &lines);
            assert_eq!(doc.state().objects.len(), 1 + want, "{typed:?}");
        }
    }

    #[test]
    fn group_output_groups_each_curves_points() {
        let mut doc = selected(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let other = doc.add(Curve::line([0.0, 5.0, 0.0], [10.0, 5.0, 0.0]).unwrap());
        let first = doc.state().objects[0].id;
        doc.select(&[first, other]);
        run(&mut doc, &["divide", "GroupOutput", "2"]);
        let groups: Vec<_> = doc.state().objects[2..].iter().map(|o| o.group).collect();
        assert_eq!(groups.len(), 6);
        assert!(groups[0].is_some() && groups[0] != groups[3], "{groups:?}");
        assert!(groups[..3].iter().all(|g| *g == groups[0]), "{groups:?}");
        assert!(groups[3..].iter().all(|g| *g == groups[3]), "{groups:?}");
    }

    #[test]
    fn split_leaves_the_pieces_and_no_points() {
        // Rhino 8, -Divide Split=Yes 4 on a 10-long line (#849): four curves of 2.5.
        let mut doc = selected(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        run(&mut doc, &["divide", "Split", "4"]);
        let lengths: Vec<f64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.curve().unwrap().length().unwrap())
            .collect();
        assert_eq!(lengths.len(), 4, "{lengths:?}");
        assert!(
            lengths.iter().all(|l| (l - 2.5).abs() < 1e-9),
            "{lengths:?}"
        );
        // A circle's start is a cut too.
        let mut doc = selected(Curve::circle([0.0; 3], 5.0).unwrap());
        run(&mut doc, &["divide", "Split", "4"]);
        assert_eq!(doc.state().objects.len(), 4);
    }

    #[test]
    fn a_bad_count_makes_nothing() {
        let mut doc = selected(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        run(&mut doc, &["divide", "0"]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn the_preview_follows_a_typed_count() {
        let mut doc = selected(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "divide");
        assert_eq!(processor.preview(&doc, None, "2").len(), 3);
        assert_eq!(doc.state().objects.len(), 1);
    }
}
