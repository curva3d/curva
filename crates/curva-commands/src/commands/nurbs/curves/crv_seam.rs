//! `CrvSeam`, as in Rhino 8 (#846, measured): moves where closed curves start. Click a seam, then its
//! new place; Enter when done. With two or more curves the others start lined up with the first;
//! `Automatic` does that again, `Natural` puts the curves' own seams and directions back, and
//! `Flip` reverses the one clicked. Smooth curves' seams go to their nearest knots while
//! `SnapToKnots` is on.

use crate::Message;
use crate::commands::arguments::{failed, objects};
use crate::commands::curves_of;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Curve, KernelError, Point, gap};

const FLIP: &str = "Flip";
const AUTOMATIC: &str = "Automatic";
const NATURAL: &str = "Natural";
const SNAP: &str = "SnapToKnots";

/// The recipe.
#[derive(Default)]
pub struct CrvSeam;

/// What the next click is.
#[derive(Clone, Copy, PartialEq)]
enum Asking {
    /// Which seam to move.
    Seam,
    /// Where the seam of this curve goes.
    Place(usize),
    /// Which curve to reverse.
    Flip,
}

/// One curve: its object, as it was and as it is now.
struct Seamed {
    id: u64,
    natural: Curve,
    now: Curve,
}

/// The closed curves chosen.
fn closed(cx: &Context<'_>) -> Vec<(u64, Curve)> {
    let mut curves = curves_of(cx.doc, objects(cx, 0));
    curves.retain(|(_, curve)| curve.is_closed().unwrap_or(false));
    curves
}

fn start(curve: &Curve) -> Option<Point> {
    curve.sample().ok()?.first().copied()
}

/// The curves after the first, lined up with it.
fn line_up(curves: &mut [Seamed], to_knots: bool) -> Result<(), KernelError> {
    let Some((first, others)) = curves.split_first_mut() else {
        return Ok(());
    };
    for other in others {
        other.now = other.natural.seam_aligned_to(&first.now, to_knots)?;
    }
    Ok(())
}

/// The curve whose seam is nearest `at`.
fn nearest(curves: &[Seamed], at: Point) -> Option<usize> {
    let away = |seamed: &Seamed| start(&seamed.now).map_or(f64::INFINITY, |p| gap(p, at));
    (0..curves.len()).min_by(|a, b| away(&curves[*a]).total_cmp(&away(&curves[*b])))
}

/// The curves as the answers so far leave them, and what the next click is.
fn answered(cx: &Context<'_>) -> Result<(Vec<Seamed>, Asking), KernelError> {
    let to_knots = cx.toggle(SNAP);
    let mut curves: Vec<Seamed> = closed(cx)
        .into_iter()
        .map(|(id, curve)| Seamed {
            id,
            natural: curve.clone(),
            now: curve,
        })
        .collect();
    line_up(&mut curves, to_knots)?;
    let mut asking = Asking::Seam;
    for value in cx.values.iter().skip(1) {
        asking = match (value, asking) {
            (Value::Word(FLIP), _) => Asking::Flip,
            (Value::Word(AUTOMATIC), _) => {
                line_up(&mut curves, to_knots)?;
                Asking::Seam
            }
            (Value::Word(NATURAL), _) => {
                for seamed in &mut curves {
                    seamed.now = seamed.natural.clone();
                }
                Asking::Seam
            }
            (Value::Point(at), Asking::Seam) => {
                nearest(&curves, *at).map_or(Asking::Seam, Asking::Place)
            }
            (Value::Point(at), Asking::Place(index)) => {
                curves[index].now = curves[index].now.with_seam_at(*at, to_knots)?;
                Asking::Seam
            }
            (Value::Point(at), Asking::Flip) => {
                if let Some(index) = nearest(&curves, *at) {
                    curves[index].now = curves[index].now.reversed_in_place()?;
                }
                Asking::Seam
            }
            (_, asking) => asking,
        };
    }
    Ok((curves, asking))
}

/// A curve's seam as a point, with a short line the way the curve sets off.
fn marks(curve: &Curve) -> Vec<Curve> {
    let (Ok(path), Ok(length)) = (curve.sample(), curve.length()) else {
        return Vec::new();
    };
    let Some(at) = path.first().copied() else {
        return Vec::new();
    };
    // A twentieth of the way round, so it suits any size of curve.
    let reach = length / 20.0;
    let tip = path.iter().find(|p| gap(**p, at) > 1e-9).map(|next| {
        let part = reach / gap(at, *next);
        std::array::from_fn(|k| at[k] + (next[k] - at[k]) * part)
    });
    let mut shown = vec![Curve::Point { at }];
    shown.extend(tip.and_then(|tip| Curve::line(at, tip).ok()));
    shown
}

impl Recipe for CrvSeam {
    const NAME: &'static str = "crvseam";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::act(FLIP),
        OptionDef::act(AUTOMATIC),
        OptionDef::act(NATURAL),
        OptionDef::toggle(SNAP, true),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.crvseam.objects")
                .curves()
                .offering(&[]),
        ];
        if cx.values.is_empty() {
            return steps;
        }
        let seam = || StepDef::point("prompt.crvseam.seam").optional();
        steps.extend(cx.values.iter().skip(1).map(|_| seam()));
        if cx.values.last() != Some(&Value::Empty) {
            steps.push(match answered(cx).map(|(_, asking)| asking) {
                Ok(Asking::Place(_)) => StepDef::point("prompt.crvseam.place").offering(&[]),
                Ok(Asking::Flip) => StepDef::point("prompt.crvseam.flip").offering(&[]),
                _ => seam(),
            });
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if !cx.values.is_empty() && closed(cx).is_empty() {
            return Err(Message::new("error.crvseam_closed"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (curves, _) = answered(cx).map_err(|e| failed(&e))?;
        let guides = curves.iter().flat_map(|s| marks(&s.now)).collect();
        let replace: Vec<(u64, Shape)> = curves
            .into_iter()
            .filter(|s| s.now != s.natural)
            .map(|s| (s.id, Shape::Curve(s.now)))
            .collect();
        Ok(Made {
            message: Some(Message::with(
                "done.crvseam",
                vec![replace.len().to_string()],
            )),
            replace,
            guides,
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::{Curve, Point, gap};

    fn polyline(points: &[[f64; 2]]) -> Curve {
        Curve::polyline(points.iter().map(|p| [p[0], p[1], 0.0]).collect(), true).unwrap()
    }

    /// A rectangle 10 by 6 and, inside it, one running the other way from its far corner.
    fn pair() -> [Curve; 2] {
        [
            polyline(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]]),
            polyline(&[[8.0, 5.0], [8.0, 1.0], [2.0, 1.0], [2.0, 5.0]]),
        ]
    }

    fn points(doc: &Document) -> Vec<Vec<Point>> {
        let objects = doc.state().objects.iter();
        objects
            .map(|o| o.curve().unwrap().control_points().unwrap())
            .collect()
    }

    /// `CrvSeam` on `curves`, after `typed`; then each curve's points.
    fn after(curves: &[Curve], typed: &[&str]) -> Vec<Vec<Point>> {
        let mut doc = Document::default();
        let ids: Vec<u64> = curves.iter().map(|c| doc.add(c.clone())).collect();
        doc.select(&ids);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "crvseam");
        for word in typed {
            processor.submit(&mut doc, word);
        }
        assert!(!processor.is_running(), "{typed:?}");
        let made = points(&doc);
        // One undo step, when it changed anything.
        let before: Vec<Vec<Point>> = curves.iter().map(|c| c.control_points().unwrap()).collect();
        if made != before {
            processor.submit(&mut doc, "undo");
            assert_eq!(points(&doc), before, "{typed:?}");
        }
        made
    }

    fn starts(points: &[Point], first: [f64; 2], second: [f64; 2]) {
        for (got, want) in points.iter().zip([first, second]) {
            assert!(gap(*got, [want[0], want[1], 0.0]) < 1e-6, "{points:?}");
        }
    }

    #[test]
    fn a_seam_is_clicked_then_its_new_place() {
        let rectangle = &pair()[..1];
        let moved = after(rectangle, &["0,0", "10,3", ""]);
        starts(&moved[0], [10.0, 3.0], [10.0, 6.0]);
        assert_eq!(moved[0].len(), 5);
        let moved = after(rectangle, &["0,0", "10,0", ""]);
        starts(&moved[0], [10.0, 0.0], [10.0, 6.0]);
        starts(&after(rectangle, &[""])[0], [0.0, 0.0], [10.0, 0.0]);
    }

    #[test]
    fn flip_reverses_the_one_clicked_and_keeps_its_start() {
        let flipped = after(&pair()[..1], &["Flip", "0,0", ""]);
        starts(&flipped[0], [0.0, 0.0], [0.0, 6.0]);
    }

    /// Where `Divide` by four would put a circle's points, for its start and direction.
    fn quarters(curve: &Curve) -> Vec<Point> {
        curve.divided(4).unwrap()
    }

    #[test]
    fn circles_flip_and_line_up_as_in_rhino() {
        // Rhino 8, 3 December 2026 (#846, #902).
        let circle = Curve::circle([0.0; 3], 3.0).unwrap();
        let run = |curves: &[Curve], typed: &[&str]| -> Vec<Curve> {
            let mut doc = Document::default();
            let ids: Vec<u64> = curves.iter().map(|c| doc.add(c.clone())).collect();
            doc.select(&ids);
            let mut processor = Processor::default();
            for word in [&["crvseam"][..], typed].concat() {
                processor.submit(&mut doc, word);
            }
            let objects = doc.state().objects.iter();
            objects.map(|o| o.curve().unwrap().clone()).collect()
        };
        let flipped = quarters(&run(std::slice::from_ref(&circle), &["Flip", "3,0", ""])[0]);
        assert!(gap(flipped[0], [3.0, 0.0, 0.0]) < 1e-6, "{flipped:?}");
        assert!(gap(flipped[1], [0.0, -3.0, 0.0]) < 1e-6, "{flipped:?}");
        let clockwise = circle.reversed();
        let clockwise = clockwise
            .with_seam_at([-0.9271, -2.8532, 0.0], false)
            .unwrap();
        let pair = [Curve::circle([0.0; 3], 5.0).unwrap(), clockwise.clone()];
        let aligned = quarters(&run(&pair, &[""])[1]);
        assert!(gap(aligned[0], [3.0, 0.0, 0.0]) < 1e-6, "{aligned:?}");
        assert!(gap(aligned[1], [0.0, 3.0, 0.0]) < 1e-6, "{aligned:?}");
        assert_eq!(run(&pair, &["Natural", ""])[1], clockwise);
    }

    #[test]
    fn two_curves_are_lined_up_unless_natural_is_asked_for() {
        for typed in [&[""][..], &["Automatic", ""], &["Natural", "Automatic", ""]] {
            let made = after(&pair(), typed);
            starts(&made[0], [0.0, 0.0], [10.0, 0.0]);
            starts(&made[1], [2.0, 1.0], [8.0, 1.0]);
        }
        let natural = after(&pair(), &["Natural", ""]);
        starts(&natural[1], [8.0, 5.0], [8.0, 1.0]);
    }

    #[test]
    fn snap_to_knots_holds_a_smooth_curve_to_its_knots() {
        let points = [
            [-2.0, 5.0],
            [0.0, 0.0],
            [10.0, 0.0],
            [12.0, 6.0],
            [5.0, 9.0],
        ];
        let points = points.map(|p| [p[0], p[1], 0.0]).to_vec();
        let curve = [Curve::control_point(points, 3, true).unwrap()];
        let moved = ["1.3333,0.8333", "10.6316,3.0261", ""];
        assert_eq!(after(&curve, &moved)[0].len(), 5);
        let freely = [&["SnapToKnots"][..], &moved].concat();
        assert_eq!(after(&curve, &freely)[0].len(), 6);
    }

    #[test]
    fn an_open_curve_is_refused() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "crvseam");
        assert!(processor.log().iter().any(|l| l.contains("closed curve")));
    }

    #[test]
    fn the_seams_show_while_it_runs() {
        let mut doc = Document::default();
        let id = doc.add(pair()[0].clone());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "crvseam");
        processor.submit(&mut doc, "0,0");
        let shown = processor.preview(&doc, Some([10.0, 3.0, 0.0]), "");
        let marked =
            |c: &Curve| matches!(c, Curve::Point { at } if gap(*at, [10.0, 3.0, 0.0]) < 1e-9);
        assert!(shown.iter().any(marked), "{shown:?}");
    }
}
