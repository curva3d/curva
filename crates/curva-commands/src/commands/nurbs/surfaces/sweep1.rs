//! `Sweep1`: sweeps cross-section curves along one rail, as in Rhino. The rail is chosen first
//! (one curve selected beforehand is taken as it), then the cross sections. `Closed` continues
//! the surface past the last section round to the first, for a closed rail, and
//! `GlobalShapeBlending` blends the shape straight from one cross section to the next, instead of
//! along an S. `FrameStyle` turns the cross sections as they travel: `Freeform` (the default)
//! keeps their angle to the rail, and `Roadlike` keeps their angle to a fixed axis — the plane's
//! normal for a flat rail, else world Z (Rhino's help page; not measured in Rhino 8, as picks
//! cannot be scripted there). Rhino's miters and the other sweep options are still to come
//! (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::commands::curves_of;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Body, Curve};

const FRAME_STYLE: &str = "FrameStyle";
const FREEFORM: &str = "Freeform";
const ROADLIKE: &str = "Roadlike";
const CLOSED: &str = "Closed";
const GLOBAL_SHAPE_BLENDING: &str = "GlobalShapeBlending";

/// The recipe.
#[derive(Default)]
pub struct Sweep1;

impl Recipe for Sweep1 {
    const NAME: &'static str = "sweep1";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(FRAME_STYLE, FREEFORM),
        OptionDef::toggle(CLOSED, false),
        OptionDef::toggle(GLOBAL_SHAPE_BLENDING, false),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == FRAME_STYLE).then(|| vec![FREEFORM.to_owned(), ROADLIKE.to_owned()])
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.sweep1.rail")
                .curves()
                .one()
                .offering(&[]),
        ];
        if !cx.values.is_empty() {
            steps.push(
                StepDef::objects("prompt.sweep1.sections")
                    .curves()
                    .apart()
                    .offering(&[FRAME_STYLE, CLOSED, GLOBAL_SHAPE_BLENDING]),
            );
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(rail)), Some(Value::Objects(chosen))) =
            (cx.values.first(), cx.values.get(1))
        else {
            return Ok(Made::default());
        };
        let Some((rail_id, rail)) = curves_of(cx.doc, rail).into_iter().next() else {
            return Ok(Made::default());
        };
        let sections: Vec<(u64, Curve)> = curves_of(cx.doc, chosen);
        let section_curves: Vec<Curve> = sections.iter().map(|(_, curve)| curve.clone()).collect();
        // As in Rhino 8: Closed is only available after two cross-section curves.
        if cx.toggle(CLOSED) && section_curves.len() < 2 {
            return Err(Message::new("error.sweep1.closed_two"));
        }
        let frame_style = if cx.name(FRAME_STYLE).eq_ignore_ascii_case(ROADLIKE) {
            curva_document::SweepFrameStyle::Roadlike
        } else {
            curva_document::SweepFrameStyle::Freeform
        };
        let options = curva_document::SweepOptions {
            closed: cx.toggle(CLOSED),
            global_shape_blending: cx.toggle(GLOBAL_SHAPE_BLENDING),
            frame_style,
        };
        let frames = match frame_style {
            curva_document::SweepFrameStyle::Freeform => curva_kernel::FrameStyle::Freeform,
            curva_document::SweepFrameStyle::Roadlike => curva_kernel::FrameStyle::Roadlike(None),
        };
        // One surface along the whole rail through every section, as Rhino's Sweep1 (#665,
        // #666); Closed, GlobalShapeBlending and FrameStyle change how it is built, and may be
        // combined.
        let body = Body::swept_along_styled(
            &section_curves,
            &rail,
            options.closed,
            options.global_shape_blending,
            frames,
        )
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        // The record names the rail first, then the sections, as the curves were used.
        let inputs: Vec<u64> = std::iter::once(rail_id)
            .chain(sections.iter().map(|(id, _)| *id))
            .collect();
        Ok(Made {
            derived: vec![Derived {
                shape: Shape::Body(body),
                from: rail_id,
                history: Some(curva_document::Recipe::sweep1(&inputs, &options)),
            }],
            message: Some(Message::new("done.sweep1")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn one_curve_selected_beforehand_is_the_rail() {
        let mut doc = Document::default();
        let section = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        let rail = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 6.0]).unwrap());
        doc.select(&[rail]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "sweep1");
        doc.select(&[section]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.len(), 3);
    }

    #[test]
    fn a_circle_swept_along_a_line_makes_a_tube() {
        let mut doc = Document::default();
        let rail = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 6.0]).unwrap());
        let section = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "sweep1");
        doc.select(&[rail]);
        processor.submit(&mut doc, "");
        doc.select(&[section]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        let area = doc.state().objects[2].shape.body().unwrap().area().unwrap();
        assert!((area - std::f64::consts::TAU * 6.0).abs() < 1e-2);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.len(), 2);
    }

    /// As Rhino 8: `Closed` continues the surface past the last section round to the first one's
    /// shape at the rail's end.
    #[test]
    fn closed_sweep_returns_to_the_first_section_at_the_rails_end() {
        let mut doc = Document::default();
        let rail = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap());
        let circle = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        let square = doc.add(
            Curve::polyline(
                vec![
                    [-2.0, -2.0, 5.0],
                    [2.0, -2.0, 5.0],
                    [2.0, 2.0, 5.0],
                    [-2.0, 2.0, 5.0],
                ],
                true,
            )
            .unwrap(),
        );
        let mut processor = Processor::default();
        processor.submit(&mut doc, "sweep1");
        doc.select(&[rail]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "closed");
        doc.select(&[circle, square]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        let body = doc.state().objects[3].shape.body().unwrap();
        let mesh = body.mesh().unwrap();
        let widest = mesh
            .positions
            .iter()
            .filter(|p| p[2] > 9.5)
            .map(|p| p[0].abs().max(p[1].abs()))
            .fold(0.0, f64::max);
        assert!((widest - 1.0).abs() < 0.05, "{widest}");
    }

    /// As Rhino 8: Closed is only available after two cross-section curves.
    #[test]
    fn closed_sweep_with_one_section_is_refused() {
        let mut doc = Document::default();
        let rail = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 6.0]).unwrap());
        let section = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "sweep1");
        doc.select(&[rail]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "closed");
        doc.select(&[section]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.len(), 2);
    }

    /// The largest distance from the Z axis of the body's mesh points with z between `low` and
    /// `high`.
    fn radius_between(body: &curva_kernel::Body, low: f64, high: f64) -> f64 {
        body.mesh()
            .unwrap()
            .positions
            .iter()
            .filter(|p| p[2] > low && p[2] < high)
            .map(|p| p[0].hypot(p[1]))
            .fold(0.0, f64::max)
    }

    /// Runs `sweep1` on a straight rail with circles of radius 1 and 3 at its ends, choosing
    /// `GlobalShapeBlending` when `global`, and returns the body.
    fn tapered(global: bool) -> curva_kernel::Body {
        let mut doc = Document::default();
        let rail = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap());
        let small = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        let large = doc.add(Curve::circle([0.0, 0.0, 10.0], 3.0).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "sweep1");
        doc.select(&[rail]);
        processor.submit(&mut doc, "");
        if global {
            processor.submit(&mut doc, super::GLOBAL_SHAPE_BLENDING);
        }
        doc.select(&[small, large]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        doc.state().objects[3].shape.body().unwrap().clone()
    }

    /// As Rhino 8: `GlobalShapeBlending` blends the shape straight from one cross section to the
    /// next, so at a quarter of the way along the radius is 1 + 2 Ã— 0.25 = 1.5.
    #[test]
    fn global_shape_blending_tapers_straight_from_one_section_to_the_next() {
        let widest = radius_between(&tapered(true), 2.45, 2.55);
        assert!((widest - 1.5).abs() < 0.01, "{widest}");
    }

    /// By default the blend is an S, slow by each section: a quarter of the way along the radius
    /// is 1 + 2 × (3 × 0.25² − 2 × 0.25³) = 1.3125.
    #[test]
    fn the_default_blend_stays_slow_by_each_section() {
        let widest = radius_between(&tapered(false), 2.45, 2.55);
        assert!((widest - 1.3125).abs() < 0.01, "{widest}");
    }

    /// Runs `sweep1` with `FrameStyle` set to `style` when given, along a rail that climbs while
    /// it turns, and returns the swept body.
    fn climbing_style(style: Option<&str>) -> curva_kernel::Body {
        let mut doc = Document::default();
        let rail = doc.add(
            Curve::interpolated(
                vec![
                    [0.0, 0.0, 0.0],
                    [2.0, 0.0, 0.5],
                    [3.0, 1.5, 1.5],
                    [1.5, 3.0, 3.0],
                    [0.0, 3.0, 4.5],
                ],
                false,
            )
            .unwrap(),
        );
        let section = doc.add(
            Curve::polyline(
                vec![
                    [0.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0],
                    [0.0, 1.0, 1.0],
                    [0.0, 1.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        let mut processor = Processor::default();
        processor.submit(&mut doc, "sweep1");
        doc.select(&[rail]);
        processor.submit(&mut doc, "");
        if let Some(style) = style {
            processor.submit(&mut doc, super::FRAME_STYLE);
            processor.submit(&mut doc, style);
        }
        doc.select(&[section]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        doc.state().objects[2].shape.body().unwrap().clone()
    }

    /// As Rhino's `FrameStyle=Roadlike`: the frames follow world Z on a rail that is not flat, so
    /// the upright square is swept differently from the default `Freeform`.
    #[test]
    fn frame_style_roadlike_turns_the_section_by_its_fixed_axis() {
        let roadlike = climbing_style(Some("Roadlike"));
        let freeform = climbing_style(None);
        assert!(roadlike.area().unwrap() > 0.0);
        let (a, b) = (
            roadlike.mesh().unwrap().positions,
            freeform.mesh().unwrap().positions,
        );
        let moved = a
            .iter()
            .zip(&b)
            .filter(|(p, q)| curva_kernel::gap(**p, **q) > 1e-3)
            .count();
        assert!(moved > 0, "Roadlike and Freeform made the same surface");
    }
}
