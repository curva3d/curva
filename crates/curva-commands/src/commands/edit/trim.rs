//! `Trim`: cuts curves with chosen cutters and removes the part clicked, as in Rhino. Each click
//! trims at once, so later clicks see the curves as they now are; Enter ends it.

use crate::Message;
use crate::commands::{curve_at, curves_of, cut_by};
use crate::recipe::{Context, Derived, Made, ON_CURVE, OptionDef, Recipe, StepDef, Value};
use curva_document::{Document, Shape};
use curva_kernel::hidden::View;
use curva_kernel::{Carry, Curve, KernelError, Point, dot, gap, sub};
use std::cell::RefCell;

/// The command. It keeps its cutters as curves, so a cutter that is itself trimmed goes on
/// cutting with whatever is left of it.
#[derive(Default)]
pub struct Trim {
    cutters: RefCell<Option<Vec<Curve>>>,
}

const EXTEND_CUTTING_LINES: &str = "ExtendCuttingLines";
/// Cuts where curves cross as seen in the active view (not confirmed in Rhino).
const APPARENT_INTERSECTIONS: &str = "ApparentIntersections";
/// Cuts with a line picked by two points, for this run only: not kept as an object.
const LINE: &str = "Line";
/// Two line points closer than this are one point, so there is no line.
const DISTINCT: f64 = 1e-9;
/// Whether `at` lies in a wall's footprint: its path offset by half its thickness on each side,
/// in the document's unit. A wall is an OPO object not hosted in another, and its path is the
/// points it was drawn through.
fn wall_under(doc: &Document, at: Point) -> bool {
    let per_metre = 1000.0 / doc.state().unit.millimetres();
    doc.state().objects.iter().any(|object| {
        let Shape::Opo(opo) = &object.shape else {
            return false;
        };
        if opo.host.is_some() {
            return false;
        }
        let Some(path) = opo.inputs.get(curva_document::opo::PATH) else {
            return false;
        };
        let half = opo.thickness(per_metre) / 2.0;
        path.windows(2)
            .any(|segment| segment_gap(segment[0], segment[1], at) <= half)
    })
}

/// The distance from `at` to the segment from `a` to `b`.
fn segment_gap(a: Point, b: Point, at: Point) -> f64 {
    let ab = sub(b, a);
    let length_squared = dot(ab, ab);
    let t = if length_squared > 0.0 {
        (dot(sub(at, a), ab) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let nearest = [a[0] + t * ab[0], a[1] + t * ab[1], a[2] + t * ab[2]];
    gap(nearest, at)
}

/// How many answers come before the parts: the two points of a `Line` cutter, or the cutters.
fn first_part(cx: &Context<'_>) -> usize {
    if cx.mode == Some(LINE) { 2 } else { 1 }
}

/// The size of a curve's sampled points' box, as a length.
fn extent(curve: &Curve) -> f64 {
    let Ok(points) = curve.sample() else {
        return 0.0;
    };
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for p in points {
        for i in 0..3 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    gap(low, high)
}

/// The cutter carried past both its ends, along its end tangents, far enough to reach `target`
/// (Rhino's ExtendCuttingLines). If it cannot be extended, the cutter is used as it is.
fn extended_cutter(cutter: &Curve, target: &Curve) -> Curve {
    let reach = 10.0 * (extent(cutter) + extent(target)).max(1.0);
    cutter
        .extended_by(true, reach, Carry::Tangent)
        .and_then(|c| c.extended_by(false, reach, Carry::Tangent))
        .unwrap_or_else(|_| cutter.clone())
}

/// The view's 2D position of `p`: flat for a parallel view, from the eye for a perspective one.
/// `None` for a point at or behind the eye.
fn seen(p: Point, view: &View) -> Option<[f64; 2]> {
    let d = sub(p, view.eye);
    let scale = if view.parallel {
        1.0
    } else {
        let depth = dot(d, view.forward);
        if depth <= 0.0 {
            return None;
        }
        1.0 / depth
    };
    Some([dot(d, view.right) * scale, dot(d, view.up) * scale])
}

/// Where two segments in the view cross: the fraction along each, when both lie within their
/// segments.
fn seen_crossing(a: [[f64; 2]; 2], b: [[f64; 2]; 2]) -> Option<(f64, f64)> {
    let r = [a[1][0] - a[0][0], a[1][1] - a[0][1]];
    let s = [b[1][0] - b[0][0], b[1][1] - b[0][1]];
    let q = [b[0][0] - a[0][0], b[0][1] - a[0][1]];
    let denom = r[0] * s[1] - r[1] * s[0];
    if denom.abs() < 1e-12 {
        return None;
    }
    let t = (q[0] * s[1] - q[1] * s[0]) / denom;
    let u = (q[0] * r[1] - q[1] * r[0]) / denom;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

fn seen_pair(pair: &[Point], view: &View) -> Option<[[f64; 2]; 2]> {
    Some([seen(pair[0], view)?, seen(pair[1], view)?])
}

/// The points where `curve` meets `cutter` as seen in the view: each crossing of their sampled
/// outlines in the view, lifted onto the curve's own sampled segment.
fn apparent_meetings(
    curve: &Curve,
    cutter: &Curve,
    view: &View,
) -> Result<Vec<Point>, KernelError> {
    let (along, across) = (curve.sample()?, cutter.sample()?);
    let mut found = Vec::new();
    for a in along.windows(2) {
        let Some(a2) = seen_pair(a, view) else {
            continue;
        };
        for b in across.windows(2) {
            let Some(b2) = seen_pair(b, view) else {
                continue;
            };
            if let Some((t, _)) = seen_crossing(a2, b2) {
                found.push(std::array::from_fn(|i| a[0][i] + (a[1][i] - a[0][i]) * t));
            }
        }
    }
    Ok(found)
}

/// `curve` cut where it meets the cutters as seen in the view. Curves only: surfaces are not
/// cut by Trim.
fn cut_apparently(
    curve: &Curve,
    cutters: &[Curve],
    view: &View,
) -> Result<Vec<Curve>, KernelError> {
    let mut points = Vec::new();
    for cutter in cutters {
        points.extend(apparent_meetings(curve, cutter, view)?);
    }
    curve.cut_at(&points)
}

/// What clicking a point would trim.
struct Cut {
    id: u64,
    curve: Curve,
    pieces: Vec<Curve>,
    doomed: usize,
}

impl Trim {
    /// The cutters: the curves chosen at the first step, as they now are.
    fn cutters(&self, cx: &Context<'_>) -> Vec<Curve> {
        let mut kept = self.cutters.borrow_mut();
        kept.get_or_insert_with(|| {
            if cx.mode == Some(LINE) {
                let ends = (
                    cx.values.first().and_then(Value::point),
                    cx.values.get(1).and_then(Value::point),
                );
                return match ends {
                    (Some(a), Some(b)) => Curve::line(a, b).ok().into_iter().collect(),
                    _ => Vec::new(),
                };
            }
            match cx.values.first() {
                Some(Value::Objects(ids)) => {
                    curves_of(cx.doc, ids).into_iter().map(|(_, c)| c).collect()
                }
                _ => Vec::new(),
            }
        })
        .clone()
    }

    /// The curve under `at` cut by every cutter but itself, if it is crossed.
    fn cut_under(
        &self,
        cx: &Context<'_>,
        doc: &Document,
        at: Point,
    ) -> Result<Option<Cut>, Message> {
        let failed =
            |e: &curva_kernel::KernelError| Message::with("error.geometry", vec![e.to_string()]);
        let Some((id, curve)) = curve_at(doc, at, ON_CURVE).map_err(|e| failed(&e))? else {
            return Ok(None);
        };
        let extend = cx.toggle(EXTEND_CUTTING_LINES);
        let others: Vec<Curve> = self
            .cutters(cx)
            .into_iter()
            .filter(|c| *c != curve)
            .map(|c| {
                if extend {
                    extended_cutter(&c, &curve)
                } else {
                    c
                }
            })
            .collect();
        let pieces = match cx.doc.view().filter(|_| cx.toggle(APPARENT_INTERSECTIONS)) {
            Some(view) => cut_apparently(&curve, &others, &view),
            None => cut_by(&curve, &others),
        }
        .map_err(|e| failed(&e))?;
        if pieces.len() < 2 {
            return Ok(None);
        }
        let mut doomed = 0;
        let mut nearest = f64::INFINITY;
        for (index, piece) in pieces.iter().enumerate() {
            let distance = gap(piece.closest_point(at).map_err(|e| failed(&e))?, at);
            if distance < nearest {
                nearest = distance;
                doomed = index;
            }
        }
        Ok(Some(Cut {
            id,
            curve,
            pieces,
            doomed,
        }))
    }
}

impl Recipe for Trim {
    const NAME: &'static str = "Trim";
    const APPLIES_EACH_ANSWER: bool = true;
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(EXTEND_CUTTING_LINES, false),
        OptionDef::toggle(APPARENT_INTERSECTIONS, false),
        OptionDef::mode(LINE),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = if cx.mode == Some(LINE) {
            vec![
                StepDef::point("prompt.trim.line_start"),
                StepDef::point("prompt.trim.line_end"),
            ]
        } else {
            vec![
                StepDef::objects("prompt.trim.cutters")
                    .curves()
                    .refusing_walls()
                    .offering(&[LINE]),
            ]
        };
        steps.extend(
            cx.values
                .iter()
                .skip(first_part(cx))
                .map(|_| StepDef::pick("prompt.trim.part").optional()),
        );
        if cx.values.len() >= first_part(cx) && cx.values.last() != Some(&Value::Empty) {
            steps.push(StepDef::pick("prompt.trim.part").optional());
        }
        steps
    }

    /// A click trims only where it lands on a crossed curve; anything else asks again. In a
    /// `Line` run the first two clicks only place the line.
    fn accepts(&self, cx: &Context<'_>) -> bool {
        match cx.values.last() {
            Some(Value::Point(at)) if cx.mode == Some(LINE) && cx.values.len() <= 2 => {
                cx.values.len() == 1
                    || cx
                        .values
                        .first()
                        .and_then(Value::point)
                        .is_some_and(|a| gap(a, *at) > DISTINCT)
            }
            // A wall clicked here is taken on, so `check` can say why it is not trimmed.
            Some(Value::Point(at)) if cx.values.len() > first_part(cx) => {
                matches!(self.cut_under(cx, cx.doc, *at), Ok(Some(_))) || wall_under(cx.doc, *at)
            }
            Some(Value::Objects(_) | Value::Empty) => true,
            _ => false,
        }
    }

    /// A wall clicked at the part step is refused with a message, not asked again silently.
    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        match cx.values.last() {
            Some(Value::Point(at))
                if cx.values.len() > first_part(cx)
                    && !matches!(self.cut_under(cx, cx.doc, *at), Ok(Some(_)))
                    && wall_under(cx.doc, *at) =>
            {
                Err(Message::new("error.walls_not_split"))
            }
            _ => Ok(()),
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        match cx.values.last() {
            Some(Value::Empty) => {
                let trimmed = cx
                    .values
                    .iter()
                    .skip(first_part(cx))
                    .filter(|v| v.point().is_some())
                    .count();
                Ok(Made {
                    message: Some(Message::with("done.trim", vec![trimmed.to_string()])),
                    ..Made::default()
                })
            }
            // The answers already given are in the model; the preview shows only the part the
            // pointer would remove.
            Some(Value::Point(at)) if cx.values.len() > first_part(cx) => {
                if cx.previewing && cx.answered == cx.values.len() {
                    return Ok(Made::default());
                }
                let Some(mut cut) = self.cut_under(cx, cx.doc, *at)? else {
                    return Ok(Made::default());
                };
                if cx.previewing {
                    return Ok(Made {
                        guides: vec![cut.pieces.swap_remove(cut.doomed)],
                        ..Made::default()
                    });
                }
                let kept: Vec<Curve> = cut
                    .pieces
                    .into_iter()
                    .enumerate()
                    .filter(|(index, _)| *index != cut.doomed)
                    .map(|(_, piece)| piece)
                    .collect();
                if let Some(cutters) = self.cutters.borrow_mut().as_mut()
                    && let Some(at) = cutters.iter().position(|c| *c == cut.curve)
                {
                    cutters.splice(at..=at, kept.iter().cloned());
                }
                Ok(Made {
                    remove: vec![cut.id],
                    derived: kept
                        .into_iter()
                        .map(|piece| Derived {
                            shape: Shape::Curve(piece),
                            from: cut.id,
                            history: None,
                        })
                        .collect(),
                    ..Made::default()
                })
            }
            _ => Ok(Made::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;
    use curva_kernel::hidden::View;

    /// A horizontal line from 0 to 10 and a vertical cutter across it at 3.
    fn start() -> (Document, Processor, u64) {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let cutter = doc.add(Curve::line([3.0, -5.0, 0.0], [3.0, 5.0, 0.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[cutter]);
        processor.submit(&mut doc, "trim");
        (doc, processor, cutter)
    }

    fn length_of_all(doc: &Document) -> f64 {
        doc.state()
            .objects
            .iter()
            .map(|object| object.curve().unwrap().length().unwrap())
            .sum()
    }

    #[test]
    fn the_part_clicked_is_removed() {
        let (mut doc, mut processor, _) = start();
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        assert!((length_of_all(&doc) - 13.0).abs() < 1e-9);
    }

    #[test]
    fn the_other_part_can_be_clicked_instead() {
        let (mut doc, mut processor, _) = start();
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        assert!((length_of_all(&doc) - 17.0).abs() < 1e-9);
    }

    #[test]
    fn it_keeps_asking_until_enter() {
        let (mut doc, mut processor, _) = start();
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        assert!(processor.is_running());
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
    }

    #[test]
    fn a_whole_run_is_one_undo_step() {
        let (mut doc, mut processor, _) = start();
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "undo");
        assert!((length_of_all(&doc) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn a_click_on_nothing_changes_nothing_and_keeps_asking() {
        let (mut doc, mut processor, _) = start();
        processor.click(&mut doc, [50.0, 50.0, 0.0]);
        assert!((length_of_all(&doc) - 20.0).abs() < 1e-9);
        assert!(processor.is_running());
    }

    #[test]
    fn a_wall_clicked_at_the_part_step_is_refused_with_a_message() {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let cutter = doc.add(Curve::line([3.0, -5.0, 0.0], [3.0, 5.0, 0.0]).unwrap());
        let mut walls = Processor::default();
        for step in ["wall", "height", "3000", "0,20", "10,20", ""] {
            walls.submit(&mut doc, step);
        }
        let count = doc.state().objects.len();
        let mut processor = Processor::default();
        doc.select(&[cutter]);
        processor.submit(&mut doc, "trim");
        processor.click(&mut doc, [8.0, 20.0, 0.0]);
        assert!(!processor.is_running());
        assert!(processor.log().last().unwrap().contains("cannot be split"));
        assert_eq!(doc.state().objects.len(), count);
    }

    /// A wall along the x axis from 0 to 1000 mm, `metres` thick, drawn as an OPO wall.
    fn wall_of(metres: f64) -> Document {
        let mut doc = Document::default();
        doc.add_opo(
            curva_document::opo::OpoObject::new("wall")
                .with_input(
                    curva_document::opo::PATH,
                    vec![[0.0; 3], [1000.0, 0.0, 0.0]],
                )
                .with_value("thickness", serde_json::json!(metres)),
        );
        doc
    }

    #[test]
    fn a_wall_click_is_judged_by_the_walls_own_outline() {
        // A 200 mm wall's outline is 100 mm either side of its path; a 600 mm wall's is 300 mm.
        let thin = wall_of(0.2);
        assert!(!super::wall_under(&thin, [500.0, 120.0, 0.0]));
        assert!(super::wall_under(&thin, [500.0, 90.0, 0.0]));
        let thick = wall_of(0.6);
        assert!(super::wall_under(&thick, [500.0, 250.0, 0.0]));
        assert!(!super::wall_under(&thick, [500.0, 320.0, 0.0]));
    }

    #[test]
    fn the_only_cutter_cannot_trim_itself() {
        let (mut doc, mut processor, _) = start();
        processor.click(&mut doc, [3.0, 4.0, 0.0]);
        assert!((length_of_all(&doc) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn cutters_can_trim_each_other_and_keep_cutting() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([3.0, -5.0, 0.0], [3.0, 5.0, 0.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[a, b]);
        processor.submit(&mut doc, "trim");
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        processor.click(&mut doc, [3.0, 4.0, 0.0]);
        assert!((length_of_all(&doc) - 8.0).abs() < 1e-9);
    }

    #[test]
    fn the_preview_shows_the_part_that_would_go() {
        let (doc, processor, _) = start();
        let shown = processor.preview(&doc, Some([8.0, 0.0, 0.0]), "");
        assert_eq!(shown.len(), 1);
        assert!((shown[0].length().unwrap() - 7.0).abs() < 1e-9);
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn escape_keeps_what_was_trimmed_as_one_undo_step() {
        let (mut doc, mut processor, _) = start();
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        processor.cancel(&mut doc);
        assert!((length_of_all(&doc) - 13.0).abs() < 1e-9);
        processor.submit(&mut doc, "undo");
        assert!((length_of_all(&doc) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn typing_at_the_part_prompt_changes_nothing() {
        let (mut doc, mut processor, _) = start();
        processor.submit(&mut doc, "1,1");
        assert!((length_of_all(&doc) - 20.0).abs() < 1e-9);
        assert!(processor.is_running());
    }

    #[test]
    fn extend_cutting_lines_reaches_a_cutter_that_stops_short() {
        // The cutter from (3,1) to (3,5) does not reach the line at y 0 on its own; extended, it
        // does, so clicking the right part removes it: 3 of the line and the 4-long cutter remain.
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let cutter = doc.add(Curve::line([3.0, 1.0, 0.0], [3.0, 5.0, 0.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[cutter]);
        processor.submit(&mut doc, "trim");
        processor.submit(&mut doc, "ExtendCuttingLines");
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        assert!(
            (length_of_all(&doc) - 7.0).abs() < 1e-6,
            "{}",
            length_of_all(&doc)
        );
    }

    #[test]
    fn without_extension_a_short_cutter_trims_nothing() {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let cutter = doc.add(Curve::line([3.0, 1.0, 0.0], [3.0, 5.0, 0.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[cutter]);
        processor.submit(&mut doc, "trim");
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        // Nothing is crossed, so nothing is trimmed: the 10 line and the 4 cutter remain.
        assert!((length_of_all(&doc) - 14.0).abs() < 1e-6);
    }

    /// A horizontal line from 0 to 10, with nothing else in the model.
    fn only_the_line() -> (Document, Processor) {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        (doc, Processor::default())
    }

    #[test]
    fn line_cuts_for_one_run_and_the_line_is_not_kept() {
        let (mut doc, mut processor) = only_the_line();
        processor.submit(&mut doc, "trim");
        processor.submit(&mut doc, "Line");
        processor.click(&mut doc, [3.0, -5.0, 0.0]);
        processor.click(&mut doc, [3.0, 5.0, 0.0]);
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        processor.submit(&mut doc, "");
        assert_eq!(doc.state().objects.len(), 1);
        assert!((length_of_all(&doc) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn line_run_is_one_undo_step() {
        let (mut doc, mut processor) = only_the_line();
        processor.submit(&mut doc, "trim");
        processor.submit(&mut doc, "Line");
        processor.click(&mut doc, [3.0, -5.0, 0.0]);
        processor.click(&mut doc, [3.0, 5.0, 0.0]);
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "undo");
        assert!((length_of_all(&doc) - 10.0).abs() < 1e-9);
    }

    #[test]
    fn a_line_that_stops_short_trims_nothing() {
        let (mut doc, mut processor) = only_the_line();
        processor.submit(&mut doc, "trim");
        processor.submit(&mut doc, "Line");
        processor.click(&mut doc, [3.0, 1.0, 0.0]);
        processor.click(&mut doc, [3.0, 5.0, 0.0]);
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        assert!((length_of_all(&doc) - 10.0).abs() < 1e-9);
        assert!(processor.is_running());
    }

    #[test]
    fn two_equal_line_points_are_refused() {
        let (mut doc, mut processor) = only_the_line();
        processor.submit(&mut doc, "trim");
        processor.submit(&mut doc, "Line");
        processor.click(&mut doc, [3.0, 0.0, 0.0]);
        processor.click(&mut doc, [3.0, 0.0, 0.0]);
        assert!(processor.is_running());
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        assert!((length_of_all(&doc) - 10.0).abs() < 1e-9);
    }

    /// A view from above, looking down the z axis.
    fn from_above() -> View {
        View {
            eye: [0.0, 0.0, 10.0],
            forward: [0.0, 0.0, -1.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            parallel: true,
        }
    }

    #[test]
    fn apparent_intersections_cut_where_curves_cross_as_seen() {
        // The cutter at z 5 does not touch the line at z 0, but seen from above it crosses it at
        // x 3, so with the option on the part clicked at 8 goes: 3 of the line remains.
        let mut doc = Document::default();
        doc.set_view(from_above());
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let cutter = doc.add(Curve::line([3.0, -5.0, 5.0], [3.0, 5.0, 5.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[cutter]);
        processor.submit(&mut doc, "trim");
        processor.submit(&mut doc, "ApparentIntersections");
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        assert!(
            (length_of_all(&doc) - 13.0).abs() < 1e-6,
            "{}",
            length_of_all(&doc)
        );
    }

    #[test]
    fn without_the_option_only_real_meetings_cut() {
        let mut doc = Document::default();
        doc.set_view(from_above());
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let cutter = doc.add(Curve::line([3.0, -5.0, 5.0], [3.0, 5.0, 5.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[cutter]);
        processor.submit(&mut doc, "trim");
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        // Nothing is crossed in the model: the 10 line and the 10 cutter remain.
        assert!((length_of_all(&doc) - 20.0).abs() < 1e-6);
    }

    #[test]
    fn undo_after_a_run_takes_back_the_whole_run_as_one_step() {
        // Two lines from 0 to 10, at y 0 and y 2, both crossed by a cutter at x 3 (10 long). The
        // model starts at 30. Clicking 8 on the first removes 3 to 10 (7), clicking 1 on the second
        // removes 0 to 3 (3): 3 + 7 + 10 = 20. One run is one undo step, so Undo after Enter takes
        // back both trims: 30. Typed Undo at the part prompt is not an option of Trim, as in Rhino.
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.add(Curve::line([0.0, 2.0, 0.0], [10.0, 2.0, 0.0]).unwrap());
        let cutter = doc.add(Curve::line([3.0, -5.0, 0.0], [3.0, 5.0, 0.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[cutter]);
        processor.submit(&mut doc, "trim");
        processor.click(&mut doc, [8.0, 0.0, 0.0]);
        processor.click(&mut doc, [1.0, 2.0, 0.0]);
        assert!(
            (length_of_all(&doc) - 20.0).abs() < 1e-6,
            "{}",
            length_of_all(&doc)
        );
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "undo");
        assert!(
            (length_of_all(&doc) - 30.0).abs() < 1e-6,
            "{}",
            length_of_all(&doc)
        );
    }
}
