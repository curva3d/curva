//! The `CurveBoolean` command.

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::curves_of;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_document::outline_join::{RegionError, regions as join_regions};
use curva_kernel::{Curve, Point};

/// The outlines of the regions of closed flat `curves` that hold the `picks`, on the plane of
/// directions `[x, y]`: all picked regions together when `combine`, else one list per pick.
/// Each list is closed curves, an outer outline and its holes; for `CurveBoolean` and `Hatch`'s
/// `Boundary`. The splitting itself is `curva_document::outline_join::regions`, shared with the slabs.
pub(crate) fn regions(
    curves: &[Curve],
    picks: &[Point],
    plane: [Point; 2],
    combine: bool,
) -> Result<Vec<Vec<Curve>>, Message> {
    join_regions(curves, picks, plane, combine).map_err(|e| match e {
        RegionError::Outside => Message::new("error.curveboolean_outside"),
        RegionError::Join(e) => failed(&e),
    })
}

/// `CurveBoolean`: closed flat curves that overlap, then clicks inside the regions to keep; Enter
/// makes their outlines. `CombineRegions` (the default) outlines the regions picked together; off,
/// each separately. `DeleteInput` takes the curves away.
#[derive(Default)]
pub struct CurveBoolean;

impl Recipe for CurveBoolean {
    const NAME: &'static str = "curveboolean";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle("CombineRegions", true),
        OptionDef::toggle("DeleteInput", false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.curveboolean.curves").curves()];
        if cx.values.is_empty() {
            return steps;
        }
        // Then a run of clicks inside regions, which Enter ends once there is one.
        let clicks = &cx.values[1..];
        for (i, _) in clicks.iter().enumerate() {
            let step = StepDef::point("prompt.curveboolean.inside");
            steps.push(if i > 0 { step.optional() } else { step });
        }
        if clicks.last() != Some(&Value::Empty) {
            let step = StepDef::point("prompt.curveboolean.inside");
            steps.push(if clicks.is_empty() {
                step
            } else {
                step.optional()
            });
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let curves: Vec<(u64, Curve)> = curves_of(cx.doc, objects(cx, 0))
            .into_iter()
            .filter(|(_, c)| c.is_closed().unwrap_or(false))
            .collect();
        let picks: Vec<Point> = cx.values[1..].iter().filter_map(Value::point).collect();
        if curves.is_empty() || picks.is_empty() {
            return Ok(Made::default());
        }
        let only: Vec<Curve> = curves.iter().map(|(_, c)| c.clone()).collect();
        let found = regions(&only, &picks, cx.plane(), cx.toggle("CombineRegions"))?;
        let mut made = Made::default();
        for outline in found.into_iter().flatten() {
            made.add.push(Shape::Curve(outline));
        }
        if cx.toggle("DeleteInput") {
            made.remove = curves.iter().map(|(id, _)| *id).collect();
        }
        made.message = Some(Message::with(
            "done.curveboolean",
            vec![made.add.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn only_curve(doc: &Document) -> Curve {
        doc.state().objects.last().unwrap().curve().unwrap().clone()
    }

    #[test]
    fn curve_boolean_outlines_the_regions_picked() {
        let mut doc = Document::default();
        let a = doc.add(
            Curve::polyline(
                vec![[0.0; 3], [4.0, 0.0, 0.0], [4.0, 4.0, 0.0], [0.0, 4.0, 0.0]],
                true,
            )
            .unwrap(),
        );
        let b = doc.add(
            Curve::polyline(
                vec![
                    [2.0, 2.0, 0.0],
                    [6.0, 2.0, 0.0],
                    [6.0, 6.0, 0.0],
                    [2.0, 6.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.select(&[a, b]);
        // The overlap only: a 2 × 2 square.
        run(&mut doc, &["curveboolean", "3,3", ""]);
        let outline = only_curve(&doc);
        assert!(outline.is_closed().unwrap());
        assert!(
            (outline.length().unwrap() - 8.0).abs() < 1e-6,
            "{}",
            outline.length().unwrap()
        );
        // Both squares together: the union's outline, 24 long.
        let mut doc = Document::default();
        let a = doc.add(
            Curve::polyline(
                vec![[0.0; 3], [4.0, 0.0, 0.0], [4.0, 4.0, 0.0], [0.0, 4.0, 0.0]],
                true,
            )
            .unwrap(),
        );
        let b = doc.add(
            Curve::polyline(
                vec![
                    [2.0, 2.0, 0.0],
                    [6.0, 2.0, 0.0],
                    [6.0, 6.0, 0.0],
                    [2.0, 6.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.select(&[a, b]);
        run(&mut doc, &["curveboolean", "1,1", "3,3", "5,5", ""]);
        let union = only_curve(&doc);
        assert!(
            (union.length().unwrap() - 24.0).abs() < 1e-6,
            "{}",
            union.length().unwrap()
        );
    }
}
