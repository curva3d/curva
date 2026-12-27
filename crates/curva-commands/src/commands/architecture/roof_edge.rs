//! `RoofEdge`: pick roofs, then click edges of their outline. Each clicked edge takes the slope
//! typed as `Slope` in degrees, or 90° when `Gable` is on, and the run goes on to the next edge
//! until Enter. All the edges of one run are one undo step. A gable's ends are kept, and a shed or
//! a roof set by its ridge height is refused with its reason, through the same rule the Properties
//! panel uses (`roofs::edge_slope`).

use crate::Message;
use crate::commands::arguments::{objects, refuse_locked};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value, run_points};
use curva_architecture::roofs::{self, ROOF_TYPE};
use curva_document::Shape;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_kernel::Point;

const SLOPE: &str = "Slope";
const GABLE: &str = "Gable";
const FIRST: &str = "prompt.roofedge.edge";
const NEXT: &str = "prompt.roofedge.next";

/// The distance in plan from `p` to the segment `a` to `b`.
fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
    let len2 = ex * ex + ey * ey;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * ex + (p[1] - a[1]) * ey) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a[0] + t * ex - p[0]).hypot(a[1] + t * ey - p[1])
}

/// The roof and the edge number (from 1) whose edge is nearest to `p` in plan.
fn nearest_edge(roofs: &[(u64, OpoObject)], p: Point) -> Option<(usize, u64)> {
    let mut best: Option<(f64, usize, u64)> = None;
    for (index, (_, roof)) in roofs.iter().enumerate() {
        let Some(boundary) = roof.inputs.get(BOUNDARY) else {
            continue;
        };
        let n = boundary.len();
        for i in 0..n {
            let d = segment_distance(p, boundary[i], boundary[(i + 1) % n]);
            if best.is_none_or(|(b, _, _)| d < b) {
                best = Some((d, index, i as u64 + 1));
            }
        }
    }
    best.map(|(_, index, edge)| (index, edge))
}

/// The recipe.
#[derive(Default)]
pub struct RoofEdge;

impl Recipe for RoofEdge {
    const NAME: &'static str = "roofedge";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::number(SLOPE, roofs::DEFAULT_SLOPE),
        OptionDef::toggle(GABLE, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // The roofs first, then one click per edge: the clicks already made, and the next click,
        // which Enter may end once one edge is picked. Slope and Gable can be typed at each click.
        let mut steps = vec![StepDef::objects("prompt.roofedge.roofs")];
        let points = run_points(cx);
        steps.extend((0..points.len()).map(|i| StepDef::point(if i == 0 { FIRST } else { NEXT })));
        if cx.values.last() == Some(&Value::Empty) {
            return steps;
        }
        let mut step = StepDef::point(if points.is_empty() { FIRST } else { NEXT });
        if let Some(last) = points.last() {
            step = step.from(*last);
        }
        if !points.is_empty() {
            step = step.optional();
        }
        steps.push(step.offering(&[SLOPE, GABLE]));
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        refuse_locked(cx, objects(cx, 0))?;
        if cx.previewing {
            return Ok(Made::default());
        }
        let gable = cx.toggle(GABLE);
        let slope = cx.number(SLOPE);
        if !gable && !(roofs::MIN_SLOPE..=roofs::MAX_SLOPE).contains(&slope) {
            return Err(Message::new("error.roofslope.range"));
        }
        let mut picked: Vec<(u64, OpoObject)> = objects(cx, 0)
            .iter()
            .filter_map(|&id| {
                cx.doc
                    .opo_object(id)
                    .filter(|o| o.opo_type == ROOF_TYPE)
                    .map(|o| (id, o.clone()))
            })
            .collect();
        if picked.is_empty() {
            return Err(Message::new("error.roofedge.noroof"));
        }
        let points = run_points(cx);
        if points.is_empty() {
            return Err(Message::new("error.roofedge.nopoint"));
        }
        let angle = if gable { 90.0 } else { slope };
        let mut touched = vec![false; picked.len()];
        for point in points {
            let Some((index, edge)) = nearest_edge(&picked, point) else {
                continue;
            };
            let roof = &mut picked[index].1;
            let boundary = roof.inputs.get(BOUNDARY).cloned().unwrap_or_default();
            roofs::edge_slope(&mut roof.values, &boundary, edge, angle)
                .map_err(|refusal| Message::new(refusal.key()))?;
            touched[index] = true;
        }
        let replace = picked
            .into_iter()
            .zip(touched)
            .filter(|(_, touched)| *touched)
            .map(|((id, roof), _)| (id, Shape::Opo(roof)))
            .collect();
        Ok(Made {
            replace,
            message: Some(Message::new("done.roofedge")),
            ..Made::default()
        })
    }
}

// These tests read the stored edge list, which is the rule's own output. Once the built roof
// takes `edge_slopes` (roof-pitched 0.13.1, check/library-built), they also hold for the shape.
#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::roofs::ROOF_TYPE;
    use curva_document::Document;
    use curva_document::opo::{BOUNDARY, OpoObject};

    /// A 6 × 4 m gable roof made by its outline; returns its id.
    fn a_roof(doc: &mut Document) -> u64 {
        run(
            doc,
            &[
                "roof",
                "type",
                "gable",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
        doc.state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == ROOF_TYPE))
            .expect("the roof was made")
    }

    fn roof_of(doc: &Document, id: u64) -> &OpoObject {
        doc.opo_object(id).expect("a roof")
    }

    /// The edge list of a roof as (edge, angle) pairs, in the order it is kept.
    fn edge_list(roof: &OpoObject) -> Vec<(u64, f64)> {
        roof.values
            .get("edge_slopes")
            .and_then(|v| v.as_array())
            .map(|list| {
                list.iter()
                    .filter_map(|e| Some((e.get(0)?.as_u64()?, e.get(1)?.as_f64()?)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A long side of a gable roof takes the slope; the gable ends (the short sides, edges 2 and 4)
    /// are written at 90° before it, so the gables stay.
    #[test]
    fn a_clicked_long_side_takes_the_slope_and_the_gable_ends_stay() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        let outline = roof_of(&doc, id).inputs.get(BOUNDARY).cloned();
        doc.select(&[id]);
        run(&mut doc, &["roofedge", "Slope", "20", "3000,0", ""]);
        let roof = roof_of(&doc, id);
        assert_eq!(
            roof.values.get("form").and_then(|v| v.as_str()),
            Some("by_edge")
        );
        assert_eq!(edge_list(roof), vec![(2, 90.0), (4, 90.0), (1, 20.0)]);
        assert_eq!(
            roof.inputs.get(BOUNDARY).cloned(),
            outline,
            "the outline is kept"
        );
    }

    /// Clicking a gable end itself gives it the slope; the other end stays at 90°.
    #[test]
    fn a_clicked_gable_end_takes_the_slope_and_the_other_end_stays() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        doc.select(&[id]);
        run(&mut doc, &["roofedge", "Slope", "25", "6000,2000", ""]);
        assert_eq!(edge_list(roof_of(&doc, id)), vec![(4, 90.0), (2, 25.0)]);
    }

    /// One run is one undo step: undoing it takes back every clicked edge at once.
    #[test]
    fn one_run_is_one_undo_step() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        let before = roof_of(&doc, id).values.clone();
        doc.select(&[id]);
        run(
            &mut doc,
            &["roofedge", "Slope", "20", "3000,0", "3000,4000", ""],
        );
        assert_eq!(
            edge_list(roof_of(&doc, id)),
            vec![(2, 90.0), (4, 90.0), (1, 20.0), (3, 20.0)],
        );
        assert!(doc.undo());
        assert_eq!(roof_of(&doc, id).values, before);
    }
}
