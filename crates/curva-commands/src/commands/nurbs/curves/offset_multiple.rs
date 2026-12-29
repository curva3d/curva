//! The `OffsetMultiple` command, as Rhino 8: a copy of each curve at a distance, on the side
//! clicked. `Corner` fills the outside corners as `Offset`'s does, `Loose` moves each vertex of a
//! line or polyline along its segment, and `OffsetCount` makes that many copies, at each multiple
//! of the distance (#514). Rhino 8 has no `BothSides` here, nor a `Trim`: an open curve's copy
//! always loses the loops it crosses itself with, as Rhino's do (#514). Each option is remembered
//! between runs, as Rhino remembers it.

use super::offset::{CORNERS, corner_named};
use crate::Message;
use crate::commands::arguments::*;
use crate::commands::curves_of;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::{Curve, KernelError, OffsetCorner, Point};

const LOOSE: &str = "Loose";
const CORNER: &str = "Corner";
const OFFSET_COUNT: &str = "OffsetCount";

/// `OffsetMultiple`: offsets several curves at once by one distance, each to the side of a
/// point.
#[derive(Default)]
pub struct OffsetMultiple;

impl Recipe for OffsetMultiple {
    const NAME: &'static str = "offsetmultiple";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(LOOSE, false),
        OptionDef::name(CORNER, "Sharp"),
        OptionDef::whole(OFFSET_COUNT, 1, 1, 100),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            CORNER => Some(CORNERS.map(str::to_owned).to_vec()),
            _ => None,
        }
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.offsetmultiple.objects").curves()];
        if !cx.values.is_empty() {
            steps
                .push(StepDef::number("prompt.offset.distance").remembered_length("Distance", 1.0));
        }
        if cx.values.len() >= 2 {
            steps.push(StepDef::point("prompt.offsetmultiple.side"));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(distance), Some(side)) = (number(cx, 1), point(cx, 2)) else {
            return Ok(Made::default());
        };
        if distance <= 0.0 {
            return Err(Message::new("error.bad_distance"));
        }
        let normal = up(cx);
        let style = Style {
            loose: cx.toggle(LOOSE),
            corner: corner_named(&cx.name(CORNER)),
            count: cx.number(OFFSET_COUNT) as u32,
        };
        let mut made = Made::default();
        for (id, curve) in curves_of(cx.doc, objects(cx, 0)) {
            for copy in copies(&curve, normal, distance, side, style).map_err(|e| failed(&e))? {
                made.derived.push(Derived {
                    shape: Shape::Curve(copy),
                    from: id,
                    history: None,
                });
            }
        }
        made.message = Some(Message::with(
            "done.offsetmultiple",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

/// The options of one run, as they were chosen.
#[derive(Clone, Copy)]
struct Style {
    loose: bool,
    corner: OffsetCorner,
    count: u32,
}

/// The copies of `curve` for one run: `style.count` of them, at each multiple of `distance`, on
/// the side `toward` points to. The default (Sharp, not Loose) is the mitred offset, as before.
fn copies(
    curve: &Curve,
    normal: Point,
    distance: f64,
    toward: Point,
    style: Style,
) -> Result<Vec<Curve>, KernelError> {
    let mut out = Vec::new();
    for step in 1..=style.count {
        let amount = distance * f64::from(step);
        if style.corner == OffsetCorner::Sharp && !style.loose {
            out.push(curve.offset(normal, amount, toward)?.without_loops()?);
            continue;
        }
        let side = curve.side_of_point(normal, toward)?;
        if style.loose {
            out.push(curve.offset_loose(normal, amount, side)?);
        } else {
            for piece in curve.offset_pieces(normal, amount, side, style.corner)? {
                out.push(piece.without_loops()?);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn offset_multiple_moves_each_curve_to_the_side() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([0.0, 5.0, 0.0], [10.0, 5.0, 0.0]).unwrap());
        doc.select(&[a, b]);
        run(&mut doc, &["offsetmultiple", "1", "5,20"]);
        assert_eq!(doc.state().objects.len(), 4);
        let ys: Vec<f64> = doc.state().objects[2..]
            .iter()
            .map(|o| o.curve().unwrap().sample().unwrap()[0][1])
            .collect();
        assert!(
            ys.iter().any(|y| (y - 1.0).abs() < 1e-9) && ys.iter().any(|y| (y - 6.0).abs() < 1e-9),
            "{ys:?}"
        );
    }

    /// The open corner (0,0), (10,0), (10,10), selected.
    fn corner_doc() -> (Document, Curve) {
        let corner = vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]];
        let curve = Curve::polyline(corner, false).unwrap();
        (Document::default(), curve)
    }

    fn assert_vertices(curve: &Curve, want: &[[f64; 3]]) {
        let got = curve.sample().unwrap();
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!(curva_kernel::gap(*g, *w) < 1e-6, "{got:?}");
        }
    }

    /// Rhino 8 (#514): Loose moves each vertex along the segment that leaves it, as `Offset`'s.
    #[test]
    fn loose_moves_each_vertex_along_the_segment_that_leaves_it() {
        let (mut doc, curve) = corner_doc();
        let a = doc.add(curve);
        doc.select(&[a]);
        run(&mut doc, &["offsetmultiple", "loose", "2", "5,3,0"]);
        assert_eq!(doc.state().objects.len(), 2);
        let copy = doc.state().objects[1].curve().unwrap();
        assert!(!copy.is_closed().unwrap());
        assert_vertices(copy, &[[0.0, 2.0, 0.0], [8.0, 0.0, 0.0], [8.0, 10.0, 0.0]]);
    }

    /// Rhino 8 (#514): Loose is remembered for the next run, as Rhino remembers it.
    #[test]
    fn loose_is_remembered_for_the_next_run() {
        let (mut doc, curve) = corner_doc();
        let a = doc.add(curve);
        doc.select(&[a]);
        run(&mut doc, &["offsetmultiple", "loose", "2", "5,3,0"]);
        doc.select(&[a]);
        run(&mut doc, &["offsetmultiple", "2", "5,3,0"]);
        let copy = doc.state().objects[2].curve().unwrap();
        assert_vertices(copy, &[[0.0, 2.0, 0.0], [8.0, 0.0, 0.0], [8.0, 10.0, 0.0]]);
    }

    /// Rhino 8 (#514): Round fills the outside corner with a quarter circle of the distance.
    #[test]
    fn corner_round_fills_the_outside_corner_with_an_arc() {
        let (mut doc, curve) = corner_doc();
        let a = doc.add(curve);
        doc.select(&[a]);
        run(
            &mut doc,
            &["offsetmultiple", "corner", "round", "2", "12,-3,0"],
        );
        let copy = doc.state().objects[1].curve().unwrap();
        // A line of 10, a quarter circle of radius 2, and a line of 10.
        let want = 20.0 + std::f64::consts::PI;
        assert!((copy.length().unwrap() - want).abs() < 1e-6);
    }

    /// Rhino 8 (#514): Corner is remembered for the next run, as Rhino remembers it.
    #[test]
    fn corner_is_remembered_for_the_next_run() {
        let (mut doc, curve) = corner_doc();
        let a = doc.add(curve);
        doc.select(&[a]);
        run(
            &mut doc,
            &["offsetmultiple", "corner", "round", "2", "12,-3,0"],
        );
        doc.select(&[a]);
        run(&mut doc, &["offsetmultiple", "2", "12,-3,0"]);
        let copy = doc.state().objects[2].curve().unwrap();
        let want = 20.0 + std::f64::consts::PI;
        assert!((copy.length().unwrap() - want).abs() < 1e-6);
    }

    /// Rhino 8 (#514): OffsetCount 3 makes copies at 1, 2 and 3 times the distance.
    #[test]
    fn offset_count_makes_copies_at_each_multiple_of_the_distance() {
        let (mut doc, curve) = corner_doc();
        let a = doc.add(curve);
        doc.select(&[a]);
        run(
            &mut doc,
            &["offsetmultiple", "offsetcount", "3", "2", "5,3,0"],
        );
        assert_eq!(doc.state().objects.len(), 4);
        let mut lengths: Vec<f64> = doc.state().objects[1..]
            .iter()
            .map(|o| o.curve().unwrap().length().unwrap())
            .collect();
        lengths.sort_by(f64::total_cmp);
        // Sharp, inside: the copies at 2, 4 and 6 are 16, 12 and 8 long.
        for (found, want) in lengths.iter().zip([8.0, 12.0, 16.0]) {
            assert!((found - want).abs() < 1e-6, "{lengths:?}");
        }
    }

    /// Rhino 8 (#514): OffsetCount is remembered for the next run, as Rhino remembers it.
    #[test]
    fn offset_count_is_remembered_for_the_next_run() {
        let (mut doc, curve) = corner_doc();
        let a = doc.add(curve);
        doc.select(&[a]);
        run(
            &mut doc,
            &["offsetmultiple", "offsetcount", "3", "2", "5,3,0"],
        );
        doc.select(&[a]);
        run(&mut doc, &["offsetmultiple", "2", "5,3,0"]);
        // The first run made three copies; the remembered count makes three more.
        assert_eq!(doc.state().objects.len(), 7);
        let mut lengths: Vec<f64> = doc.state().objects[4..]
            .iter()
            .map(|o| o.curve().unwrap().length().unwrap())
            .collect();
        lengths.sort_by(f64::total_cmp);
        for (found, want) in lengths.iter().zip([8.0, 12.0, 16.0]) {
            assert!((found - want).abs() < 1e-6, "{lengths:?}");
        }
    }

    /// Rhino 8 (#514): OffsetMultiple always takes the loop out of an open curve's copy, as Rhino's
    /// does, so the bow's copy to the right of (5, 3) is 18.1421 long, in three points.
    #[test]
    fn offset_multiple_always_trims_the_loop_of_an_open_curve() {
        let mut doc = Document::default();
        let bow = vec![
            [0.0; 3],
            [10.0, 10.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        let a = doc.add(Curve::polyline(bow, false).unwrap());
        doc.select(&[a]);
        run(&mut doc, &["offsetmultiple", "2", "5,3,0"]);
        let copy = doc.state().objects[1].curve().unwrap();
        assert_eq!(copy.sample().unwrap().len(), 3);
        let want = 10.0 * 2f64.sqrt() + 4.0;
        assert!((copy.length().unwrap() - want).abs() < 1e-5);
    }
}
