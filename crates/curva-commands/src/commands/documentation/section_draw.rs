//! `SectionDraw`: cuts one section from a section line (spec `docs/specs/plan-and-section-drawings.md`).
//! The solids the line cuts, between its two ends, give their cut outlines. Behind the cut, up to
//! the line's depth, the visible edges of what lies beyond are drawn too. All of it goes on the
//! `Sections::Drawing` layer, in one undo step, and each piece remembers the section line it came
//! from.
//!
//! The section is the plane through the line, standing up. Beyond it, what is drawn is seen from the
//! viewer's side, looking away from the line; what lies on the viewer's side of the plane is left
//! out. Materials per layer and the redraw on a model change are not done yet.

use crate::Message;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_document::clipping::{PlaneCut, SectionFill};
use curva_document::cutting::{clipped_body, cut_outlines};
use curva_kernel::hidden::{Options, View, hidden_lines};
use curva_kernel::{Body, Curve, Point};

/// The layer the section drawing goes on, under the section lines' layer.
pub const DRAWING_LAYER: &str = "Sections::Drawing";
/// The user-text key on each drawn line: the id of the section line it came from, so the drawing
/// can be cut again when the model changes.
pub const SOURCE_KEY: &str = "curva.va.section.source";
/// The user-text key on each drawn line: how it is drawn on a sheet. A cut outline is `Cut` (the
/// heaviest line, and filled when its solid is); a line of what lies behind the cut is `Below`.
pub const KIND_KEY: &str = "curva.va.section.kind";
/// The kind value of a cut outline.
pub const KIND_CUT: &str = "Cut";
/// The kind value of a visible line behind the cut.
pub const KIND_BELOW: &str = "Below";

/// The recipe.
#[derive(Default)]
pub struct SectionDraw;

impl Recipe for SectionDraw {
    const NAME: &'static str = "sectiondraw";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::undo()];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.sectiondraw.line")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let state = cx.doc.state();
        let not_a_line = || Message::with("error.sectiondraw.notline", Vec::new());
        // A section line is one with settings: a record, or an old line's user text.
        let settings = ids
            .iter()
            .find_map(|id| cx.doc.section_line_settings(*id))
            .ok_or_else(not_a_line)?;
        let line = state
            .objects
            .iter()
            .find(|o| o.id == settings.object)
            .ok_or_else(not_a_line)?;
        let sample = line
            .curve()
            .ok_or_else(not_a_line)?
            .sample()
            .map_err(not_made)?;
        let (Some(&first), Some(&last)) = (sample.first(), sample.last()) else {
            return Ok(Made::default());
        };
        let viewer: f64 = if settings.flip { -1.0 } else { 1.0 };
        let unit_mm = state.unit.millimetres();
        let depth_mm: f64 = settings.depth * unit_mm;

        // The line lies flat in plan. Along it, and the horizontal normal towards the viewer, as
        // the arrows on the line point; away from the viewer is the way the section looks.
        let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
        let length = dx.hypot(dy);
        if length < 1e-9 {
            return Ok(Made::default());
        }
        let along = [dx / length, dy / length, 0.0];
        let towards = [-along[1] * viewer, along[0] * viewer, 0.0];
        let away = [-towards[0], -towards[1], 0.0];
        let depth = depth_mm / unit_mm;

        let (end_cuts, behind_cuts) = cut_planes(first, last, along, away, towards, depth);

        let (mut curves, behind) = cut_solids(state, first, towards, &end_cuts, &behind_cuts);
        let cuts = curves.len();

        // The visible edges beyond the cut, seen from the viewer's side. Viewed flat: right along
        // the section, up as up, and the eye far back on the viewer's side. Each drawn line comes
        // back in that flat view; it is placed on the section plane through the line.
        let beyond = beyond_lines(&behind, first, away)?;
        let beyond_count = beyond.len();
        curves.extend(beyond);

        // A drawing made before from this line is replaced: only the lines that remember this
        // section line go, and anything drawn by hand stays. One undo step does both.
        let source = line.id.to_string();
        let earlier: Vec<u64> = state
            .objects
            .iter()
            .filter(|o| o.user_text.get(SOURCE_KEY) == Some(&source))
            .map(|o| o.id)
            .collect();

        let shapes: Vec<Shape> = curves.into_iter().map(Shape::Curve).collect();
        Ok(Made {
            add: shapes,
            remove: earlier,
            edits: vec![
                Edit::LayerNew(DRAWING_LAYER.to_owned()),
                Edit::UserTextNew(SOURCE_KEY.to_owned(), line.id.to_string()),
                // The cut outlines come first in `curves`, then the lines behind them.
                Edit::UserTextRuns(
                    KIND_KEY.to_owned(),
                    vec![
                        (KIND_CUT.to_owned(), cuts),
                        (KIND_BELOW.to_owned(), beyond_count),
                    ],
                ),
            ],
            message: Some(Message::with(
                "done.sectiondraw",
                vec![cuts.to_string(), beyond_count.to_string()],
            )),
            ..Made::default()
        })
    }
}

/// The body with every clipping plane's cut-away part taken off, or nothing when it lies wholly
/// cut away or the engine cannot cut it.
fn clip_all(body: &Body, cuts: &[PlaneCut]) -> Option<Body> {
    let mut kept = Some(body.clone());
    for cut in cuts {
        kept = kept.and_then(|b| clipped_body(&b, cut).ok().flatten());
    }
    kept
}

/// A clipping plane through `at`, keeping the side `keep` points to.
fn cut_at(at: Point, keep: Point) -> PlaneCut {
    PlaneCut {
        frame: 0,
        origin: at,
        keep,
        section: SectionFill::None,
    }
}

/// The message for a kernel error met while cutting or drawing.
fn not_made(e: curva_kernel::KernelError) -> Message {
    Message::with("error.geometry", vec![e.to_string()])
}

/// The outlines the solids cut by `end_cuts` give, and the parts of the solids that lie behind
/// the cut, kept by `behind_cuts`.
fn cut_solids(
    state: &curva_document::State,
    first: Point,
    towards: [f64; 3],
    end_cuts: &[PlaneCut],
    behind_cuts: &[PlaneCut],
) -> (Vec<Curve>, Vec<Body>) {
    let mut curves: Vec<Curve> = Vec::new();
    let mut behind: Vec<Body> = Vec::new();
    for object in state
        .objects
        .iter()
        .filter(|o| o.space.is_none() && !o.hidden)
    {
        let Some(body) = object.shape.body().filter(|b| b.is_solid()) else {
            continue;
        };
        curves.extend(cut_outlines(body, first, towards, end_cuts));
        if let Some(kept) = clip_all(body, behind_cuts) {
            behind.push(kept);
        }
    }
    (curves, behind)
}

/// The visible edges of the solids behind the cut, seen from the viewer's side: viewed flat, right
/// along the section and up as up, and placed on the section plane through the line.
fn beyond_lines(behind: &[Body], first: Point, away: [f64; 3]) -> Result<Vec<Curve>, Message> {
    if behind.is_empty() {
        return Ok(Vec::new());
    }
    let right = [away[1], -away[0], 0.0];
    let view = View {
        eye: away.map(|c| -c * 1e9),
        forward: away,
        right,
        up: [0.0, 0.0, 1.0],
        parallel: true,
    };
    let offset = first[0] * away[0] + first[1] * away[1];
    let place = |p: Point| -> Point {
        [
            right[0] * p[0] + away[0] * offset,
            right[1] * p[0] + away[1] * offset,
            p[1],
        ]
    };
    let lines = hidden_lines(
        behind,
        &[],
        &view,
        Options {
            tangent_edges: false,
            first_from: None,
        },
    )
    .map_err(not_made)?;
    let mut drawn = Vec::new();
    for line in lines.iter().filter(|l| l.visible) {
        if let Ok(points) = line.curve.sample() {
            let placed: Vec<Point> = points.into_iter().map(place).collect();
            if let Ok(curve) = Curve::polyline(placed, false) {
                drawn.push(curve);
            }
        }
    }
    Ok(drawn)
}

/// The clipping planes of a section line: the two ends of the line (a solid beyond either end is
/// cut away), and behind the cut the same ends, the side away from the viewer, and the depth.
fn cut_planes(
    first: Point,
    last: Point,
    along: [f64; 3],
    away: [f64; 3],
    towards: [f64; 3],
    depth: f64,
) -> ([PlaneCut; 2], [PlaneCut; 4]) {
    let end_cuts = [
        cut_at(first, along),
        cut_at(last, [-along[0], -along[1], 0.0]),
    ];
    let behind_cuts = [
        cut_at(first, along),
        cut_at(last, [-along[0], -along[1], 0.0]),
        cut_at(first, away),
        cut_at(
            [
                first[0] + away[0] * depth,
                first[1] + away[1] * depth,
                first[2],
            ],
            towards,
        ),
    ];
    (end_cuts, behind_cuts)
}

#[cfg(test)]
mod tests {
    use super::{KIND_BELOW, KIND_CUT, KIND_KEY, SOURCE_KEY};
    use crate::commands::run;
    use curva_document::{Document, Object};
    use curva_kernel::Body;

    /// The drawn lines: the ones that remember the section line they came from.
    fn drawn(doc: &Document) -> Vec<&Object> {
        doc.state()
            .objects
            .iter()
            .filter(|o| o.user_text.contains_key(SOURCE_KEY))
            .map(|o| &**o)
            .collect()
    }

    /// The section line from (0,0) to (10,0), viewed from the +y side, with the depth in mm.
    /// Returns the line's id: the object that is the 10-long polyline, not its arrows.
    fn section_line(doc: &mut Document, depth: &str) -> u64 {
        run(doc, &["sectionline", "0,0", "10,0", "", "5,5"]);
        let line = doc
            .state()
            .section_lines
            .last()
            .expect("a section line")
            .object;
        let mm: f64 = depth.parse().expect("a depth in mm");
        doc.set_section_line_depth(line, mm / doc.state().unit.millimetres());
        line
    }

    fn draw(doc: &mut Document, line: u64) {
        doc.select(&[line]);
        run(doc, &["sectiondraw"]);
    }

    #[test]
    fn an_old_line_and_a_new_line_with_the_same_settings_draw_the_same() {
        let outline = |old: bool| {
            let mut doc = Document::default();
            doc.add_body(Body::cuboid([2.0, -5.0, 0.0], [6.0, 10.0, 10.0]).unwrap());
            let line = if old {
                let object = doc
                    .add(Curve::polyline(vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], false).unwrap());
                doc.set_user_text(&[object], "curva.va.section.viewer", "1");
                doc.set_user_text(&[object], "curva.va.section.depth", "3000");
                doc.set_user_text(&[object], "curva.va.section.reference", "S1");
                object
            } else {
                section_line(&mut doc, "3000")
            };
            draw(&mut doc, line);
            drawn(&doc)
                .iter()
                .map(|o| o.curve().and_then(|c| c.length().ok()).unwrap_or(0.0))
                .collect::<Vec<f64>>()
        };
        let (old, new) = (outline(true), outline(false));
        assert!(!new.is_empty());
        assert_eq!(old.len(), new.len());
        for (a, b) in old.iter().zip(&new) {
            assert!((a - b).abs() < 1e-6, "{a} vs {b}");
        }
    }

    #[test]
    fn a_box_cut_through_the_middle_gives_one_closed_outline_of_its_size() {
        let mut doc = Document::default();
        // Across the line at y = 0, between its ends: 6 wide, 10 tall.
        doc.add_body(Body::cuboid([2.0, -5.0, 0.0], [6.0, 10.0, 10.0]).unwrap());
        let line = section_line(&mut doc, "3000");
        draw(&mut doc, line);
        let closed: Vec<f64> = drawn(&doc)
            .iter()
            .filter_map(|o| o.curve())
            .filter(|c| c.is_closed().unwrap_or(false))
            .filter_map(|c| c.length().ok())
            .collect();
        assert_eq!(closed.len(), 1, "{closed:?}");
        assert!((closed[0] - 32.0).abs() < 1e-3, "{}", closed[0]);
    }

    #[test]
    fn the_cut_outline_is_kept_as_cut_and_the_edges_beyond_as_below() {
        let mut doc = Document::default();
        // A box across the line at y = 0, and a second, on the far side within the depth.
        doc.add_body(Body::cuboid([2.0, -5.0, 0.0], [6.0, 10.0, 10.0]).unwrap());
        doc.add_body(Body::cuboid([20.0, -2.0, 0.0], [6.0, 1.0, 10.0]).unwrap());
        let line = section_line(&mut doc, "3000");
        draw(&mut doc, line);
        let kind_of = |o: &&Object| o.user_text.get(KIND_KEY).cloned().unwrap_or_default();
        let cut: Vec<&Object> = drawn(&doc)
            .into_iter()
            .filter(|o| kind_of(o) == KIND_CUT)
            .collect();
        let below: Vec<&Object> = drawn(&doc)
            .into_iter()
            .filter(|o| kind_of(o) == KIND_BELOW)
            .collect();
        assert_eq!(
            cut.len(),
            1,
            "one cut outline, from the box across the line"
        );
        assert!(!below.is_empty(), "the edges of the box beyond the cut");
        for object in cut.iter().chain(below.iter()) {
            assert!(
                object.user_text.contains_key(SOURCE_KEY),
                "each piece still remembers its line"
            );
        }
    }

    #[test]
    fn a_box_within_the_depth_on_the_far_side_gives_edges_beyond() {
        let mut doc = Document::default();
        // y from -2 to -1: on the far side of the line, 1 to 2 away, within 3000 mm.
        doc.add_body(Body::cuboid([2.0, -2.0, 0.0], [6.0, 1.0, 10.0]).unwrap());
        let line = section_line(&mut doc, "3000");
        draw(&mut doc, line);
        assert!(!drawn(&doc).is_empty(), "the edges beyond the cut");
        let closed = drawn(&doc)
            .iter()
            .filter_map(|o| o.curve())
            .filter(|c| c.is_closed().unwrap_or(false))
            .count();
        assert_eq!(closed, 0, "no cut: the box does not cross the line");
    }

    #[test]
    fn a_box_past_the_depth_gives_nothing() {
        let mut doc = Document::default();
        // y from -5000 to -4000: beyond the 3000 mm depth.
        doc.add_body(Body::cuboid([2.0, -5000.0, 0.0], [6.0, 1000.0, 10.0]).unwrap());
        let line = section_line(&mut doc, "3000");
        draw(&mut doc, line);
        assert!(drawn(&doc).is_empty());
    }

    #[test]
    fn drawing_again_replaces_the_drawing_and_keeps_hand_drawn_lines() {
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([2.0, -5.0, 0.0], [6.0, 10.0, 10.0]).unwrap());
        let line = section_line(&mut doc, "3000");
        draw(&mut doc, line);
        let first = drawn(&doc).len();
        let hand = doc.add(curva_kernel::Curve::line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap());
        draw(&mut doc, line);
        assert_eq!(
            drawn(&doc).len(),
            first,
            "the drawing is replaced, not added to"
        );
        assert!(
            doc.state().objects.iter().any(|o| o.id == hand),
            "a hand-drawn line stays"
        );
    }

    #[test]
    fn a_box_on_the_viewers_side_gives_nothing() {
        let mut doc = Document::default();
        // y from 1 to 2: on the viewer's side of the line, which is left out.
        doc.add_body(Body::cuboid([2.0, 1.0, 0.0], [6.0, 1.0, 10.0]).unwrap());
        let line = section_line(&mut doc, "3000");
        draw(&mut doc, line);
        assert!(drawn(&doc).is_empty());
    }
}
