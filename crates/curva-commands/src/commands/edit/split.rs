//! `Split`, as in Rhino: cuts curves where they cross the cutting curves, and surfaces along the
//! cutting curves on them (#710), keeping every piece. `Point` cuts curves at points picked on
//! them (each taken to the nearest place on the curve), then Enter ends the points. Rhino's
//! `Isocurve` and `Shrink`, and cutting by surfaces, are still to come
//! (`docs/commands/rhino-reference.md`).

use super::split_wall::{cut_wall, wall_path};
use crate::Message;
use crate::commands::nurbs::surfaces::split_srf::split_pieces;
use crate::commands::{bodies_of, curves_of, cut_by};
use crate::recipe::{Context, Derived, Edit, Made, OptionDef, Recipe, StepDef, Value, run_points};
use curva_document::Shape;
use curva_kernel::{Curve, Point};

const POINT: &str = "Point";

/// The recipe.
#[derive(Default)]
pub struct Split;

impl Recipe for Split {
    const NAME: &'static str = "split";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::mode(POINT)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.split.objects")];
        if cx.values.is_empty() {
            return steps;
        }
        if cx.mode == Some(POINT) {
            // One step for each point already picked, then one more until Enter ends the run.
            let picked = run_points(cx).len();
            for i in 0..picked {
                steps.push(StepDef::point(if i == 0 {
                    "prompt.split.point"
                } else {
                    "prompt.split.next_point"
                }));
            }
            if cx.values.last() != Some(&Value::Empty) {
                let mut step = StepDef::point(if picked == 0 {
                    "prompt.split.point"
                } else {
                    "prompt.split.next_point"
                });
                if picked > 0 {
                    step = step.optional();
                }
                steps.push(step);
            }
            return steps;
        }
        steps.push(
            StepDef::objects("prompt.split.cutters")
                .curves_or_walls()
                .offering(&[POINT]),
        );
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(POINT) {
            return split_at_points(cx);
        }
        let (Some(Value::Objects(targets)), Some(Value::Objects(cutter_ids))) =
            (cx.values.first(), cx.values.get(1))
        else {
            return Ok(Made::default());
        };
        let mut made = Made::default();
        for (id, curve) in curves_of(cx.doc, targets) {
            let others: Vec<u64> = cutter_ids.iter().copied().filter(|c| *c != id).collect();
            let cutters: Vec<_> = curves_of(cx.doc, &others)
                .into_iter()
                .map(|(_, c)| c)
                .collect();
            let pieces = cut_by(&curve, &cutters)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            if pieces.len() >= 2 {
                made.remove.push(id);
                made.derived.extend(pieces.into_iter().map(|piece| Derived {
                    shape: Shape::Curve(piece),
                    from: id,
                    history: None,
                }));
            }
        }
        cut_walls(cx, targets, cutter_ids, &mut made)?;
        // Surfaces and polysurfaces, along the cutting curves on them.
        let cutters: Vec<_> = curves_of(cx.doc, cutter_ids)
            .into_iter()
            .map(|(_, c)| c)
            .collect();
        for (id, body) in bodies_of(cx.doc, targets) {
            if let Some(pieces) = split_pieces(&body, &cutters)? {
                made.remove.push(id);
                made.derived.extend(pieces.into_iter().map(|piece| Derived {
                    shape: Shape::Body(piece),
                    from: id,
                    history: None,
                }));
            }
        }
        if made.derived.is_empty() {
            return Err(Message::new("error.nothing_to_cut"));
        }
        made.message = Some(Message::with(
            "done.split",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

/// Cuts each wall among the targets where the cutting curves and the other cutting walls cross its
/// path. The pieces are derived from the wall, so they keep its layer and look; the openings are
/// re-hosted on them by index, after the pieces are added.
fn cut_walls(
    cx: &Context<'_>,
    targets: &[u64],
    cutter_ids: &[u64],
    made: &mut Made,
) -> Result<(), Message> {
    let cutter_curves: Vec<Curve> = curves_of(cx.doc, cutter_ids)
        .into_iter()
        .map(|(_, c)| c)
        .collect();
    for &id in targets {
        let others: Vec<Vec<Point>> = cutter_ids
            .iter()
            .filter(|c| **c != id)
            .filter_map(|c| wall_path(cx.doc, *c))
            .collect();
        let Some(cut) = cut_wall(cx.doc, id, &cutter_curves, &others)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?
        else {
            continue;
        };
        let base = made.derived.len();
        made.remove.push(id);
        made.derived
            .extend(cut.pieces.into_iter().map(|piece| Derived {
                shape: Shape::Opo(piece),
                from: id,
                history: None,
            }));
        made.edits.push(Edit::Rehost(
            cut.rehost
                .into_iter()
                .map(|(index, opening, distance)| (base + index, opening, distance))
                .collect(),
        ));
    }
    Ok(())
}

/// `Point`: cuts each curve among the targets at the picked points, each taken to the nearest
/// place on that curve. Surfaces are not cut this way.
fn split_at_points(cx: &Context<'_>) -> Result<Made, Message> {
    let Some(Value::Objects(targets)) = cx.values.first() else {
        return Ok(Made::default());
    };
    let picks = run_points(cx);
    let mut made = Made::default();
    for (id, curve) in curves_of(cx.doc, targets) {
        let on_curve = picks
            .iter()
            .map(|p| curve.closest_point(*p))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        let pieces = curve
            .cut_at(&on_curve)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        if pieces.len() >= 2 {
            made.remove.push(id);
            made.derived.extend(pieces.into_iter().map(|piece| Derived {
                shape: Shape::Curve(piece),
                from: id,
                history: None,
            }));
        }
    }
    if made.derived.is_empty() {
        return Err(Message::new("error.nothing_to_cut"));
    }
    made.message = Some(Message::with(
        "done.split",
        vec![made.derived.len().to_string()],
    ));
    Ok(made)
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn point_cuts_a_curve_at_the_picked_points() {
        let mut doc = Document::default();
        let target = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[target]);
        processor.submit(&mut doc, "split");
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "point");
        processor.submit(&mut doc, "4,0,0");
        processor.submit(&mut doc, "7,0,0");
        processor.submit(&mut doc, "");
        let mut lengths: Vec<f64> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| o.curve()?.length().ok())
            .collect();
        lengths.sort_by(f64::total_cmp);
        assert_eq!(lengths.len(), 3, "{lengths:?}");
        assert!(
            (lengths[0] - 3.0).abs() < 1e-6
                && (lengths[1] - 3.0).abs() < 1e-6
                && (lengths[2] - 4.0).abs() < 1e-6,
            "{lengths:?}"
        );
    }

    #[test]
    fn point_off_the_curve_is_taken_to_its_nearest_place() {
        let mut doc = Document::default();
        let target = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[target]);
        processor.submit(&mut doc, "split");
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "point");
        processor.submit(&mut doc, "4,3,0");
        processor.submit(&mut doc, "");
        assert_eq!(doc.state().objects.len(), 2);
        assert!(doc.state().objects.iter().all(|o| o.id != target));
    }

    #[test]
    fn a_surface_splits_along_a_curve_as_in_rhino() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for step in ["plane", "0,0,0", "10,5,0", "line", "4,-1,0", "4,6,0"] {
            processor.submit(&mut doc, step);
        }
        let (plane, line) = (doc.state().objects[0].id, doc.state().objects[1].id);
        processor.submit(&mut doc, "split");
        doc.select(&[plane]);
        processor.submit(&mut doc, "");
        doc.select(&[line]);
        processor.submit(&mut doc, "");
        let mut areas: Vec<f64> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| o.shape.body()?.area().ok())
            .collect();
        areas.sort_by(f64::total_cmp);
        assert_eq!(areas.len(), 2, "{areas:?}");
        assert!(
            (areas[0] - 20.0).abs() < 1e-6 && (areas[1] - 30.0).abs() < 1e-6,
            "{areas:?}"
        );
    }

    fn crossing_lines() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let target = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let cutter = doc.add(Curve::line([3.0, -5.0, 0.0], [3.0, 5.0, 0.0]).unwrap());
        (doc, target, cutter)
    }

    fn split(doc: &mut Document, target: u64, cutter: u64) -> Processor {
        let mut processor = Processor::default();
        doc.select(&[target]);
        processor.submit(doc, "split");
        doc.select(&[cutter]);
        processor.submit(doc, "");
        processor
    }

    #[test]
    fn a_curve_is_cut_where_it_crosses_and_the_cutter_stays() {
        let (mut doc, target, cutter) = crossing_lines();
        let processor = split(&mut doc, target, cutter);
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.len(), 3);
        assert!(doc.state().objects.iter().any(|o| o.id == cutter));
        assert!(doc.state().objects.iter().all(|o| o.id != target));
    }

    #[test]
    fn it_is_one_undo_step() {
        let (mut doc, target, cutter) = crossing_lines();
        let mut processor = split(&mut doc, target, cutter);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.len(), 2);
        assert!(doc.state().objects.iter().any(|o| o.id == target));
    }

    #[test]
    fn a_cutter_that_misses_changes_nothing() {
        let mut doc = Document::default();
        let target = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let cutter = doc.add(Curve::line([3.0, 2.0, 0.0], [3.0, 5.0, 0.0]).unwrap());
        let processor = split(&mut doc, target, cutter);
        assert_eq!(doc.state().objects.len(), 2);
        assert!(!processor.is_running());
    }
}
