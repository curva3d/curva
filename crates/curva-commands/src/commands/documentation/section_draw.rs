//! `SectionDraw`: cuts one section from a section line (first slice of spec
//! `docs/specs/plan-and-section-drawings.md`). The cut outlines of the solids the line cuts, between
//! its two ends, go on the `Sections::Cuts` layer. What lies beyond the cut, up to the line's depth,
//! is the next slice.
//!
//! The section is cut in the plane through the line, standing up. Its depth does not change where a
//! solid is cut, only what lies beyond, so the depth is read here and not yet used.

use super::section_line::VIEWER_KEY;
use crate::Message;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_document::clipping::{PlaneCut, SectionFill};
use curva_document::cutting::clipped_body;
use curva_kernel::{Body, Curve, Point};

/// The layer the cut outlines go on, under the section lines' layer.
pub const CUT_LAYER: &str = "Sections::Cuts";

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
        let line = state
            .objects
            .iter()
            .find(|o| ids.contains(&o.id) && o.user_text.contains_key(VIEWER_KEY))
            .ok_or_else(|| Message::with("error.sectiondraw.notline", Vec::new()))?;
        let not_made =
            |e: curva_kernel::KernelError| Message::with("error.geometry", vec![e.to_string()]);
        let sample = line
            .curve()
            .ok_or_else(|| Message::with("error.sectiondraw.notline", Vec::new()))?
            .sample()
            .map_err(not_made)?;
        let (Some(&first), Some(&last)) = (sample.first(), sample.last()) else {
            return Ok(Made::default());
        };
        let viewer: f64 = line
            .user_text
            .get(VIEWER_KEY)
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0);

        // The line lies flat in plan. Along it, and the horizontal normal towards the viewer, as
        // the arrows on the line point.
        let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
        let length = dx.hypot(dy);
        if length < 1e-9 {
            return Ok(Made::default());
        }
        let along = [dx / length, dy / length, 0.0];
        let towards = [-along[1] * viewer, along[0] * viewer, 0.0];

        // The line's two ends, as clipping planes: a solid beyond either end is cut away, so the
        // section only spans the line.
        let end_cuts = [
            cut_at(first, along),
            cut_at(last, [-along[0], -along[1], 0.0]),
        ];

        let mut shapes = Vec::new();
        for object in state
            .objects
            .iter()
            .filter(|o| o.space.is_none() && !o.hidden)
        {
            let Some(body) = object.shape.body().filter(|b| b.is_solid()) else {
                continue;
            };
            shapes.extend(
                cut_outlines(body, first, towards, &end_cuts)
                    .into_iter()
                    .map(Shape::Curve),
            );
        }
        let drawn = shapes.len();
        Ok(Made {
            add: shapes,
            edits: vec![Edit::LayerNew(CUT_LAYER.to_owned())],
            message: Some(Message::with("done.sectiondraw", vec![drawn.to_string()])),
            ..Made::default()
        })
    }
}

/// The cut outlines of one solid by a plane through `at` with normal `normal`, kept only where the
/// `ends` clipping planes keep it (a solid beyond an end is cut away first). Empty when the plane
/// misses the solid or the engine cannot cut it; the roof and slab threads call this too.
#[must_use]
pub fn cut_outlines(body: &Body, at: Point, normal: Point, ends: &[PlaneCut]) -> Vec<Curve> {
    let mut kept = Some(body.clone());
    for cut in ends {
        kept = kept.and_then(|b| clipped_body(&b, cut).ok().flatten());
    }
    kept.and_then(|b| b.section(at, normal).ok())
        .unwrap_or_default()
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
