//! `BooleanDifference`, as in Rhino: cuts solids away from others. First the solids to cut from,
//! then the solids to cut with. With `DeleteInput` (on, as in Rhino) the originals and the cutters
//! are used up; with `DeleteCutters` off as well, the cutters stay, as in Rhino 8 (measured).

use crate::Message;
use crate::commands::bodies_of;
use crate::commands::nurbs::solids::boolean_union::{Boxed, DELETE_INPUT, failed, touch, united};
use crate::recipe::{Background, Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Body, Combine, KernelError};

const DELETE_CUTTERS: &str = "DeleteCutters";

/// The recipe.
#[derive(Default)]
pub struct BooleanDifference;

impl Recipe for BooleanDifference {
    const NAME: &'static str = "booleandifference";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(DELETE_INPUT, true),
        OptionDef::toggle(DELETE_CUTTERS, true),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // DeleteCutters does nothing unless DeleteInput is on, so it is not offered without it.
        let offered: &[&str] = if cx.toggle(DELETE_INPUT) {
            &[DELETE_INPUT, DELETE_CUTTERS]
        } else {
            &[DELETE_INPUT]
        };
        let mut steps = vec![
            StepDef::objects("prompt.booleandifference.from")
                .bodies()
                .offering(offered),
        ];
        if !cx.values.is_empty() {
            steps.push(
                StepDef::objects("prompt.booleandifference.with")
                    .bodies()
                    .apart()
                    .offering(offered),
            );
        }
        steps
    }

    /// The boolean runs on its own thread against a copy of the model (see [`Background`]).
    fn background(&self, _cx: &Context<'_>) -> Option<Background> {
        Some(Box::new(
            |cx: &Context<'_>, _stopping: &dyn Fn() -> bool| BooleanDifference.make(cx),
        ))
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(from)), Some(Value::Objects(with))) =
            (cx.values.first(), cx.values.get(1))
        else {
            return Ok(Made::default());
        };
        let cutters = cutter_groups(bodies_of(cx.doc, with)).map_err(|e| failed(&e))?;
        let cutter_ids = || cutters.iter().flat_map(|group| group.ids.iter().copied());
        let mut made = Made::default();
        let delete_input = cx.toggle(DELETE_INPUT);
        let (mut bodies, mut cut) = (0_usize, 0_usize);
        for (id, body) in bodies_of(cx.doc, from) {
            bodies += 1;
            let before = body.volume().map_err(|e| failed(&e))?;
            let boxed = body.bounds().map_err(|e| failed(&e))?;
            let left = match cut_through_grid(&boxed, &body, &cutters).map_err(|e| failed(&e))? {
                Some(done) => Some(done),
                None => cut_in_turn(body, &boxed, &cutters).map_err(|e| failed(&e))?,
            };
            // A solid counts as cut when a cutter took something from it, or took it all.
            let changed = match &left {
                Some(current) => current.volume().map_err(|e| failed(&e))? < before - 1e-9,
                None => true,
            };
            if changed {
                cut += 1;
            }
            // A solid no cutter touched is left exactly as it is: same object, no copy, whatever
            // DeleteInput says. A solid cut away entirely is gone, as in Rhino.
            if changed {
                made.derived.extend(left.map(|body| Derived {
                    shape: Shape::Body(body),
                    from: id,
                    history: None,
                }));
                made.remove.push(id);
            }
        }
        let delete_cutters = delete_input && cx.toggle(DELETE_CUTTERS);
        if delete_cutters {
            made.remove.extend(cutter_ids());
        } else if !delete_input {
            made.remove.clear();
        }
        // One solid cut: it and its cutters are kept inside the result, which follows them.
        if delete_cutters && made.derived.len() == 1 && from.len() == 1 {
            made.remove.clear();
            made.live = Some((
                curva_document::LiveHow::Difference,
                from.clone(),
                cutter_ids().collect(),
            ));
        }
        if bodies == 0 {
            return Err(Message::new("error.boolean_none"));
        }
        if cut == 0 {
            return Err(Message::new("error.boolean_missed"));
        }
        let (missed, left_out) = (bodies - cut, from.len() - bodies);
        made.message = Some(if missed == 0 && left_out == 0 {
            Message::with("done.booleandifference", vec![cut.to_string()])
        } else {
            Message::with(
                "done.booleandifference_detail",
                vec![cut.to_string(), missed.to_string(), left_out.to_string()],
            )
        });
        Ok(made)
    }
}

/// From this many touching cutters on one solid, the solid is cut through a grid instead.
const GRID_FROM: usize = 16;
/// About this many cutters per grid cell.
const PER_CELL: usize = 12;

/// Cuts `body` by each cutter that touches its box, in turn. A cutter whose box misses the box
/// cannot change the solid, so it is not run at all.
fn cut_in_turn(body: Body, boxed: &Boxed, cutters: &[Group]) -> Result<Option<Body>, KernelError> {
    let mut left = Some(body);
    for group in cutters {
        let Some(current) = left.take() else { break };
        left = if touch(boxed, &group.boxed) {
            current.combined(&group.body, Combine::Difference)?
        } else {
            Some(current)
        };
    }
    Ok(left)
}

/// Cuts `body` through a grid of cells over its box: each cell's part is cut by the cutters that
/// touch that cell, and the parts are joined back. Each cut then runs on a small part rather
/// than on one ever larger solid. `None` when there are too few cutters for it, or when the parts
/// cannot be joined; the caller then cuts in turn.
fn cut_through_grid(
    boxed: &Boxed,
    body: &Body,
    cutters: &[Group],
) -> Result<Option<Body>, KernelError> {
    let touching: Vec<&Group> = cutters.iter().filter(|g| touch(boxed, &g.boxed)).collect();
    if touching.len() < GRID_FROM {
        return Ok(None);
    }
    let n = ((touching.len() as f64 / PER_CELL as f64).sqrt().ceil() as usize).max(2);
    let edge = |axis: usize, i: usize| {
        if i == n {
            boxed.1[axis]
        } else {
            boxed.0[axis] + (boxed.1[axis] - boxed.0[axis]) * i as f64 / n as f64
        }
    };
    let mut parts = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let lo = [edge(0, i), edge(1, j), boxed.0[2] - 1.0];
            let hi = [edge(0, i + 1), edge(1, j + 1), boxed.1[2] + 1.0];
            let cell = Body::cuboid(lo, [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]])?;
            let cell_box = cell.bounds()?;
            let Some(part) = body.combined(&cell, Combine::Intersection)? else {
                continue;
            };
            let mut left = Some(part);
            for group in touching.iter().filter(|g| touch(&cell_box, &g.boxed)) {
                let Some(current) = left.take() else { break };
                left = current.combined(&group.body, Combine::Difference)?;
            }
            parts.extend(left.map(|body| (0u64, body)));
        }
    }
    if parts.is_empty() {
        return Ok(None);
    }
    // The cells leave a seam where two parts met: merge the flat faces so the result has the
    // faces of one cut.
    match united(&parts)? {
        Some(body) => Ok(Some(body.faces_merged()?)),
        None => Ok(None),
    }
}

/// A solid to cut with, and the ids of the inputs it stands for.
struct Group {
    ids: Vec<u64>,
    body: Body,
    boxed: Boxed,
}

/// The cutters, with those that touch each other joined into one solid so that each group is
/// cut once. Cutting by a joined solid is the same as cutting by each in turn, and a cutter that
/// touches nothing stays as it is.
fn cutter_groups(bodies: Vec<(u64, Body)>) -> Result<Vec<Group>, KernelError> {
    let mut boxed = Vec::with_capacity(bodies.len());
    for (_, body) in &bodies {
        boxed.push(body.bounds()?);
    }
    let mut seen = vec![false; bodies.len()];
    let mut groups = Vec::new();
    for start in 0..bodies.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut members = vec![start];
        let mut at = 0;
        while at < members.len() {
            let current = members[at];
            at += 1;
            for other in 0..bodies.len() {
                if !seen[other] && touch(&boxed[current], &boxed[other]) {
                    seen[other] = true;
                    members.push(other);
                }
            }
        }
        let parts: Vec<(u64, Body)> = members.iter().map(|&m| bodies[m].clone()).collect();
        match if parts.len() > 1 {
            united(&parts)?
        } else {
            None
        } {
            Some(body) => groups.push(Group {
                ids: parts.iter().map(|(id, _)| *id).collect(),
                boxed: body.bounds()?,
                body,
            }),
            None => {
                for (id, body) in parts {
                    groups.push(Group {
                        ids: vec![id],
                        boxed: body.bounds()?,
                        body,
                    });
                }
            }
        }
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Body;

    /// A solid no cutter touches is kept once, in place, when DeleteInput is off: no copy of it is made.
    #[test]
    fn a_solid_no_cutter_touches_is_kept_once_when_its_input_is_kept() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let d = doc.add_body(Body::cuboid([20.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        let c = doc.add_body(Body::cuboid([21.0, -1.0, -1.0], [2.0, 4.0, 4.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[a, d]);
        processor.submit(&mut doc, "booleandifference");
        processor.submit(&mut doc, "deleteinput");
        doc.select(&[c]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        let volumes: Vec<f64> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                curva_document::Shape::Body(b) => b.volume().ok(),
                _ => None,
            })
            .collect();
        // A is untouched, so it stays the same object: its id is still there, and no other
        // object sits at its position (no coincident copy). D is an input kept, so it stays too.
        assert!(
            doc.state().objects.iter().any(|o| o.id == a),
            "A was replaced"
        );
        let at_a = doc
            .state()
            .objects
            .iter()
            .filter(|o| match &o.shape {
                curva_document::Shape::Body(b) => b
                    .bounds()
                    .map(|bb| bb.0 == [0.0, 0.0, 0.0])
                    .unwrap_or(false),
                _ => false,
            })
            .count();
        assert_eq!(at_a, 1, "{volumes:?}");
    }

    #[test]
    fn delete_cutters_off_keeps_the_cutter_and_uses_up_the_rest() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let b = doc.add_body(Body::cuboid([1.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[a]);
        processor.submit(&mut doc, "booleandifference");
        processor.submit(&mut doc, "deletecutters");
        doc.select(&[b]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        let left: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        assert_eq!(left.len(), 2, "{left:?}");
        assert!(left.contains(&b) && !left.contains(&a), "{left:?}");
    }

    #[test]
    fn a_cube_cut_by_another_loses_the_overlap() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let b = doc.add_body(Body::cuboid([1.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[a]);
        processor.submit(&mut doc, "booleandifference");
        doc.select(&[b]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.iter().filter(|o| !o.hidden).count(), 1);
        let volume = doc
            .state()
            .objects
            .iter()
            .find(|o| !o.hidden)
            .unwrap()
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((volume - 4.0).abs() < 1e-6);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.iter().filter(|o| !o.hidden).count(), 2);
    }
}

#[cfg(test)]
mod grid_cut_tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Body;

    #[test]
    fn a_base_cut_by_a_grid_of_cutters_loses_each_cutter_volume() {
        let mut doc = Document::default();
        let base = doc.add_body(Body::cuboid([0.0; 3], [40.0, 40.0, 4.0]).unwrap());
        let cutters: Vec<u64> = (0..12)
            .map(|i| {
                let x = (i % 4) as f64 * 2.0 + 0.5;
                let y = (i / 4) as f64 * 4.0 + 0.5;
                doc.add_body(Body::cuboid([x, y, -1.0], [1.0, 1.0, 6.0]).unwrap())
            })
            .collect();
        doc.select(&[base]);
        let mut processor = run(&mut doc, &["booleandifference"]);
        doc.select(&cutters);
        processor.submit(&mut doc, "");
        while processor.working().is_some() {
            processor.poll(&mut doc);
        }
        let live: Vec<_> = doc.state().objects.iter().filter(|o| !o.hidden).collect();
        let volume: f64 = live
            .iter()
            .filter_map(|o| o.shape.body())
            .map(|b| b.volume().unwrap())
            .sum();
        assert!((volume - (6400.0 - 12.0 * 4.0)).abs() < 1e-3, "{volume}");
    }

    #[test]
    fn touching_cutters_are_joined_and_cut_once_with_the_same_volume() {
        let mut doc = Document::default();
        let base = doc.add_body(Body::cuboid([0.0; 3], [10.0, 10.0, 4.0]).unwrap());
        // Two cutters that overlap by 0.5 in x, so they join into one 1.5 x 1 x 6 bar.
        let a = doc.add_body(Body::cuboid([2.0, 2.0, -1.0], [1.0, 1.0, 6.0]).unwrap());
        let b = doc.add_body(Body::cuboid([2.5, 2.0, -1.0], [1.0, 1.0, 6.0]).unwrap());
        doc.select(&[base]);
        let mut processor = run(&mut doc, &["booleandifference"]);
        doc.select(&[a, b]);
        processor.submit(&mut doc, "");
        while processor.working().is_some() {
            processor.poll(&mut doc);
        }
        let volume: f64 = doc
            .state()
            .objects
            .iter()
            .filter(|o| !o.hidden)
            .filter_map(|o| o.shape.body())
            .map(|b| b.volume().unwrap())
            .sum();
        assert!((volume - (400.0 - 1.5 * 4.0)).abs() < 1e-3, "{volume}");
    }

    #[test]
    fn many_cutters_cut_through_a_grid_with_the_same_volume() {
        let mut doc = Document::default();
        let base = doc.add_body(Body::cuboid([0.0; 3], [40.0, 40.0, 4.0]).unwrap());
        // 20 cutters, 1 x 1 each, in rows of 5: enough to take the grid path.
        let cutters: Vec<u64> = (0..20)
            .map(|i| {
                let x = (i % 5) as f64 * 7.0 + 3.0;
                let y = (i / 5) as f64 * 9.0 + 3.0;
                doc.add_body(Body::cuboid([x, y, -1.0], [1.0, 1.0, 6.0]).unwrap())
            })
            .collect();
        doc.select(&[base]);
        let mut processor = run(&mut doc, &["booleandifference"]);
        doc.select(&cutters);
        processor.submit(&mut doc, "");
        while processor.working().is_some() {
            processor.poll(&mut doc);
        }
        let volume: f64 = doc
            .state()
            .objects
            .iter()
            .filter(|o| !o.hidden)
            .filter_map(|o| o.shape.body())
            .map(|b| b.volume().unwrap())
            .sum();
        assert!((volume - (6400.0 - 20.0 * 4.0)).abs() < 1e-3, "{volume}");
    }
}

#[cfg(test)]
mod escape_tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Body;

    #[test]
    fn escape_stops_a_long_difference_at_once_and_leaves_the_model() {
        let mut doc = Document::default();
        doc.set_formats(curva_formats::all());
        let base = doc.add_body(Body::cuboid([0.0; 3], [40.0, 40.0, 4.0]).unwrap());
        let cutters: Vec<u64> = (0..60)
            .map(|i| {
                let x = (i % 10) as f64 * 4.0 + 0.5;
                let y = (i / 10) as f64 * 6.0 + 0.5;
                doc.add_body(Body::cuboid([x, y, -1.0], [1.0, 1.0, 6.0]).unwrap())
            })
            .collect();
        doc.select(&[base]);
        let mut processor = Processor::default();
        processor.use_file_dialogs(true);
        processor.submit(&mut doc, "booleandifference");
        doc.select(&cutters);
        processor.submit(&mut doc, "");
        assert!(processor.working().is_some(), "the difference is running");
        let before = doc.state().clone();
        let start = std::time::Instant::now();
        processor.cancel(&mut doc);
        assert!(
            start.elapsed().as_secs_f64() < 1.0,
            "cancel waits for the work"
        );
        assert_eq!(doc.state(), &before, "Escape leaves the model as it was");
    }
}

#[cfg(test)]
mod seam_tests {
    use super::{Group, cut_in_turn, cut_through_grid, cutter_groups};
    use curva_kernel::{Body, Similarity};

    fn groups(cutters: Vec<Body>) -> Vec<Group> {
        let bodies: Vec<(u64, Body)> = cutters
            .into_iter()
            .enumerate()
            .map(|(i, b)| (i as u64, b))
            .collect();
        cutter_groups(bodies).unwrap()
    }

    /// The grid cut and the one-after-another cut of the same solid, both with flat faces merged.
    fn both(base: &Body, cutters: Vec<Body>) -> ([usize; 3], [usize; 3], f64, f64) {
        let boxed = base.bounds().unwrap();
        let gs = groups(cutters);
        let grid = cut_through_grid(&boxed, base, &gs)
            .unwrap()
            .expect("the grid path was taken");
        let turn = cut_in_turn(base.clone(), &boxed, &gs).unwrap().unwrap();
        (
            grid.faces_merged().unwrap().counts().unwrap(),
            turn.faces_merged().unwrap().counts().unwrap(),
            grid.volume().unwrap(),
            turn.volume().unwrap(),
        )
    }

    fn cubes(n: usize) -> Vec<Body> {
        (0..n)
            .map(|i| {
                let x = (i % 5) as f64 * 7.0 + 3.0;
                let y = (i / 5) as f64 * 9.0 + 3.0;
                Body::cuboid([x, y, -1.0], [1.0, 1.0, 6.0]).unwrap()
            })
            .collect()
    }

    #[test]
    fn the_grid_cut_leaves_no_seams_in_an_axis_aligned_box() {
        let base = Body::cuboid([0.0; 3], [40.0, 40.0, 4.0]).unwrap();
        let (g, t, gv, tv) = both(&base, cubes(20));
        assert_eq!(g, t, "faces, edges, corners");
        assert!((gv - tv).abs() < 1e-3);
    }

    #[test]
    fn the_grid_cut_leaves_no_seams_when_turned() {
        let turn = Similarity::rotation([0.0; 3], [0.0, 0.0, 1.0], 0.4);
        let base = Body::cuboid([0.0; 3], [40.0, 40.0, 4.0])
            .unwrap()
            .mapped(&turn);
        let cutters = cubes(20).into_iter().map(|c| c.mapped(&turn)).collect();
        let (g, t, gv, tv) = both(&base, cutters);
        assert_eq!(g, t, "faces, edges, corners");
        assert!((gv - tv).abs() < 1e-2);
    }

    #[test]
    fn the_grid_cut_leaves_no_seams_with_curved_cutters() {
        let base = Body::cuboid([0.0; 3], [40.0, 40.0, 4.0]).unwrap();
        let cutters: Vec<Body> = (0..20)
            .map(|i| {
                let x = (i % 5) as f64 * 7.0 + 3.0;
                let y = (i / 5) as f64 * 9.0 + 3.0;
                Body::sphere([x, y, 2.0], 1.2).unwrap()
            })
            .collect();
        let (g, t, gv, tv) = both(&base, cutters);
        assert_eq!(g, t, "faces, edges, corners");
        assert!((gv - tv).abs() < 1e-2);
    }
}
