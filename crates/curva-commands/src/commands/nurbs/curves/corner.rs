//! What `Fillet` and `Chamfer` share: Rhino's `Join`, `Trim`, `ExtendArcsBy` and
//! `ExtendOtherCurvesBy` (#845, measured).

use crate::Message;
use crate::commands::arguments::failed;
use crate::recipe::{Context, Derived, Made, OptionDef, StepDef};
use curva_document::Shape;
use curva_kernel::{ArcReach, Curve, OtherReach, Reach};

/// How an arc that stops short is carried on to the corner.
pub(super) const ARCS_BY: &str = "ExtendArcsBy";
/// How a NURBS curve that stops short is carried on to the corner.
pub(super) const OTHERS_BY: &str = "ExtendOtherCurvesBy";
/// Whether the two curves and the new piece become one curve.
pub(super) const JOIN: &str = "Join";
/// Whether the two curves are cut back to the new piece.
pub(super) const TRIM: &str = "Trim";

/// `ExtendArcsBy` as Rhino 8 has it: `Arc` until typed, which flips it.
pub(super) const EXTEND_ARCS: OptionDef = OptionDef::flip(ARCS_BY, "Arc", "Line");
/// `ExtendOtherCurvesBy` as Rhino 8 has it: `Line` until typed, which flips it.
pub(super) const EXTEND_OTHERS: OptionDef = OptionDef::flip(OTHERS_BY, "Line", "Smooth");

/// How curves that stop short are carried on, as `ExtendArcsBy` and `ExtendOtherCurvesBy` say.
pub(super) fn reach(cx: &Context<'_>) -> Reach {
    Reach {
        arcs: if cx.name(ARCS_BY) == "Line" {
            ArcReach::Line
        } else {
            ArcReach::Arc
        },
        others: if cx.name(OTHERS_BY) == "Smooth" {
            OtherReach::Smooth
        } else {
            OtherReach::Line
        },
    }
}

/// A step offering the command's own `size` option if given, `Join` only while trimming as Rhino
/// does, `Trim`, how curves are carried on to the corner, and then `more`.
pub(super) fn offered(
    cx: &Context<'_>,
    step: StepDef,
    size: Option<&'static str>,
    more: &[&'static str],
) -> StepDef {
    let mut names: Vec<&'static str> = size.into_iter().collect();
    if cx.toggle(TRIM) {
        names.push(JOIN);
    }
    names.extend([TRIM, ARCS_BY, OTHERS_BY]);
    names.extend_from_slice(more);
    step.offering(&names)
}

/// What is left of the two curves and the new piece between them. With `Trim`, each curve is cut
/// back in its own place and the piece is added, or with `Join` all of it is one curve in the
/// first one's place. Without `Trim`, only the piece is added.
pub(super) fn corner_made(
    cx: &Context<'_>,
    (first_id, first): (u64, Curve),
    (second_id, second): (u64, Curve),
    piece: Option<Curve>,
) -> Result<Made, Message> {
    if cx.toggle(TRIM) && cx.toggle(JOIN) {
        let mut parts = vec![first.clone()];
        parts.extend(piece.clone());
        parts.push(second.clone());
        let joined = curva_kernel::join(&parts).map_err(|e| failed(&e))?;
        // Only when all of it became one; otherwise the parts stay apart.
        if let [(used, whole)] = joined.as_slice()
            && used.len() == parts.len()
        {
            return Ok(Made {
                replace: vec![(first_id, Shape::Curve(whole.clone()))],
                remove: vec![second_id],
                ..Made::default()
            });
        }
    }
    let mut made = Made::default();
    if cx.toggle(TRIM) {
        made.replace = vec![
            (first_id, Shape::Curve(first)),
            (second_id, Shape::Curve(second)),
        ];
    }
    made.derived.extend(piece.map(|piece| Derived {
        shape: Shape::Curve(piece),
        from: first_id,
        history: None,
    }));
    Ok(made)
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    /// The lengths left, shortest first, after `typed` and clicks on the line and the arc that
    /// were measured in Rhino 8 (#845), and whether the arc was clicked first.
    fn left(typed: &[&str], arc_first: bool) -> Vec<f64> {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([-10.0, 0.0, 0.0], [0.0; 3]).unwrap());
        let (x, y) = ([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]);
        doc.add(Curve::arc([5.0, 0.0, 0.0], [5.0, 5.0, 0.0], [0.0; 3], x, y).unwrap());
        let mut processor = Processor::default();
        for word in typed {
            processor.submit(&mut doc, word);
        }
        let mut clicks = [
            [-5.0, 0.0, 0.0],
            [5.0 - 12.5_f64.sqrt(), 12.5_f64.sqrt(), 0.0],
        ];
        if arc_first {
            clicks.reverse();
        }
        for at in clicks {
            processor.click(&mut doc, at);
        }
        // The line keeps its place among the objects, trimmed, joined or whole.
        assert!(doc.state().objects.iter().any(|o| o.id == line) || arc_first);
        let mut lengths: Vec<f64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.curve().unwrap().length().unwrap())
            .collect();
        lengths.sort_by(f64::total_cmp);
        lengths
    }

    #[test]
    fn join_trim_and_two_distances_are_as_in_rhino() {
        let chamfer = ["chamfer", "Distances", "1", "2"];
        let with = |more: &[&'static str]| [&chamfer[..], more].concat();
        for (typed, arc_first, want) in [
            (
                vec!["fillet"],
                false,
                &[1.403_348, 7.016_741, 9.083_920][..],
            ),
            (vec!["fillet", "Join"], false, &[17.504_010]),
            (vec!["fillet", "Trim"], false, &[1.403_348, 7.853_982, 10.0]),
            (with(&[]), false, &[2.408_319, 5.840_402, 9.0]),
            (with(&[]), true, &[2.323_790, 6.852_307, 8.0]),
            (with(&["Join"]), false, &[17.248_721]),
            (with(&["Trim"]), false, &[2.408_319, 7.853_982, 10.0]),
        ] {
            let lengths = left(&typed, arc_first);
            assert_eq!(lengths.len(), want.len(), "{typed:?}: {lengths:?}");
            for (got, want) in lengths.iter().zip(want) {
                assert!((got - want).abs() < 1e-5, "{typed:?}: {lengths:?}");
            }
        }
    }

    #[test]
    fn join_is_offered_only_while_trimming() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        let words = |p: &Processor| p.options().iter().map(|(n, _)| *n).collect::<Vec<_>>();
        processor.submit(&mut doc, "chamfer");
        assert_eq!(
            words(&processor),
            [
                "Distances",
                "Join",
                "Trim",
                "ExtendArcsBy",
                "ExtendOtherCurvesBy"
            ]
        );
        processor.submit(&mut doc, "Trim");
        assert_eq!(
            words(&processor),
            ["Distances", "Trim", "ExtendArcsBy", "ExtendOtherCurvesBy"]
        );
    }

    #[test]
    fn a_short_arc_is_carried_on_the_way_chosen() {
        // Rhino 8 (#845): the line stops 3 short of the corner, the arc at 150 degrees.
        for (typed, want) in [
            (&["fillet"][..], [1.403_348, 7.016_741, 9.083_920]),
            (
                &["fillet", "ExtendArcsBy", "Line"],
                [std::f64::consts::FRAC_PI_3, 7.545_389, 8.649_147],
            ),
            (
                &["chamfer", "ExtendArcsBy", "Line"],
                [1.732_051, 7.122_739, 8.226_497],
            ),
        ] {
            let mut doc = Document::default();
            doc.add(Curve::line([-10.0, 0.0, 0.0], [-3.0, 0.0, 0.0]).unwrap());
            let end = [5.0 - 5.0 * 0.75_f64.sqrt(), 2.5, 0.0];
            let (x, y) = ([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]);
            doc.add(Curve::arc([5.0, 0.0, 0.0], [5.0, 5.0, 0.0], end, x, y).unwrap());
            let mut processor = Processor::default();
            for word in typed {
                processor.submit(&mut doc, word);
            }
            processor.click(&mut doc, [-6.0, 0.0, 0.0]);
            processor.click(&mut doc, [2.5, 5.0 * 0.75_f64.sqrt(), 0.0]);
            let mut lengths: Vec<f64> = doc
                .state()
                .objects
                .iter()
                .map(|o| o.curve().unwrap().length().unwrap())
                .collect();
            lengths.sort_by(f64::total_cmp);
            assert_eq!(lengths.len(), 3, "{typed:?}: {lengths:?}");
            for (got, want) in lengths.iter().zip(want) {
                assert!((got - want).abs() < 1e-5, "{typed:?}: {lengths:?}");
            }
        }
    }
}
