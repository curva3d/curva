//! The parts of an object's plan: its regions, sampled outlines, lines and texts, and the placed sheet made
//! from them.

use super::*;
use curva_document::plan::{PlanCurve, PlanRole};

/// The medium-detail plan of an object's built copy, placed by the instance that draws it; `None`
/// for an object with no plan at that level.
#[must_use]
pub fn placed(state: &State, object: &Object) -> Option<Placed> {
    placed_sheet(state, None, &[object], &|_: &[Point]| true)
        .into_iter()
        .next()
        .flatten()
}

/// The parts of one object's plan, placed, before any joint between objects is left out.
#[derive(Debug)]
pub(super) struct Parts {
    pub(super) regions: Vec<PlanHatch>,
    /// Each region's loops, sampled; `None` where a loop could not be sampled.
    pub(super) samples: Vec<Vec<Option<Vec<Point>>>>,
    pub(super) lines: Vec<PlanLine>,
    /// The lines of parts wholly below the cut height, drawn thinner.
    pub(super) below: Vec<Curve>,
    pub(super) texts: Vec<Text>,
}

/// The role a plan line takes: a part of a roof, a beam or an upper fitting lies over the cut, so its
/// lines are `Above` (dashed), unless they are below the cut. Other lines keep their own role.
fn role_of(line: &PlanCurve) -> PlanRole {
    match line.category.as_str() {
        "roof" | "beam" | "upper" if line.role != PlanRole::Below => PlanRole::Above,
        _ => line.role,
    }
}

/// The placed curves split into those at full weight (`lines`, each with its role and category) and
/// those wholly below the cut height (`below`), each once. `curves` are the medium-level curves of the
/// plan, in order.
pub(super) fn split_below<'a>(
    curves: impl Iterator<Item = &'a PlanCurve>,
    place: impl Fn(&Curve) -> Option<Curve>,
) -> (Vec<PlanLine>, Vec<Curve>) {
    let mut lines: Vec<PlanLine> = Vec::new();
    let mut below: Vec<Curve> = Vec::new();
    for line in curves {
        let Some(curve) = place(&line.curve) else {
            continue;
        };
        if line.role == PlanRole::Below {
            push_line(&mut below, curve);
            continue;
        }
        // Where the same curve comes twice, the heavier of the two lines keeps it.
        let role = role_of(line);
        let weight = crate::print::paper_weights::line_weight(role, &line.category);
        match lines.iter_mut().find(|kept| kept.curve == curve) {
            Some(kept) => {
                if weight > crate::print::paper_weights::line_weight(kept.role, &kept.category) {
                    kept.role = role;
                    kept.category.clone_from(&line.category);
                }
            }
            None => lines.push(PlanLine {
                curve,
                role,
                category: line.category.clone(),
            }),
        }
    }
    (lines, below)
}

/// The level an OPO object stands on, by id, if it has one.
fn level_of(object: &Object) -> Option<u64> {
    match &object.shape {
        Shape::Opo(opo) => opo.level.map(|level| level.id),
        _ => None,
    }
}

/// The level a plan at `cut` shows: the highest level at or below it, or none when the model has no
/// levels or none lies that low.
#[must_use]
pub fn shown_level(levels: &curva_document::levels::Levels, cut: f64) -> Option<u64> {
    levels
        .highest_first()
        .into_iter()
        .find(|level| level.elevation <= cut)
        .map(|level| level.id)
}

pub(super) fn parts_of(
    state: &State,
    object: &Object,
    shown: Option<u64>,
    cached: bool,
) -> Option<Parts> {
    let plan = of(state, object)?;
    let instance = object.shape.as_instance()?;
    let object_level = level_of(object);
    let set = shown_on_plan(plan, object_level, shown, &state.levels);
    let hatches = hatches_on(plan, object_level, shown)?;
    let place =
        |curve: &Curve| match shape_placed(&Shape::Curve(curve.clone()), &instance.placement) {
            Some(Shape::Curve(placed)) => Some(placed),
            _ => None,
        };
    let placing = std::time::Instant::now();
    let regions: Vec<PlanHatch> = hatches
        .iter()
        .map(|region| {
            let loops: Vec<Curve> = region.loops.iter().filter_map(place).collect();
            PlanHatch {
                category: String::new(),
                loops,
                ..PlanHatch::clone(region)
            }
        })
        .collect();
    add(
        "place regions (ms)",
        placing.elapsed().as_secs_f64() * 1000.0,
    );
    let samples = sampled_loops(object.id, &regions, cached);
    let (lines, below) = split_below(
        set.curves.iter().filter(|line| line.level == Level::Medium),
        place,
    );
    let texts: Vec<Text> = set
        .texts
        .iter()
        .filter(|text| text.level == Level::Medium)
        .filter_map(|text| {
            let shape = Shape::Annotation(Annotation::Text(text.text.clone()));
            match shape_placed(&shape, &instance.placement) {
                Some(Shape::Annotation(Annotation::Text(placed))) => Some(placed),
                _ => None,
            }
        })
        .collect();
    Some(Parts {
        regions,
        samples,
        lines,
        below,
        texts,
    })
}

/// The hatches an object shows on the shown level: its own plan, or nothing where a stair's
/// cut-through hatches belong to another level. `None` for an object with no medium plan.
fn hatches_on(
    plan: &PlanData,
    object_level: Option<u64>,
    shown: Option<u64>,
) -> Option<Vec<PlanHatch>> {
    let medium = plan.at(Level::Medium).ok()?;
    // What the object shows on the shown level: its own plan, or the set seen from above on the
    // level above it, or nothing. A stair's cut-through hatches show only on its own level.
    let own_only = !plan.from_above.is_empty()
        && shown.is_some()
        && object_level.is_some()
        && shown != object_level;
    Some(if own_only {
        Vec::new()
    } else {
        medium.hatches.iter().map(|h| (*h).clone()).collect()
    })
}

/// The sampled outlines of an object's placed regions, from the cache when `cached` and it is there.
fn sampled_loops(id: u64, regions: &[PlanHatch], cached: bool) -> Samples {
    let sampling = std::time::Instant::now();
    let key = sample_key(id, regions);
    let known = cached
        .then(|| SAMPLES.with(|known| known.borrow().get(&key).cloned()))
        .flatten();
    let samples: Samples = match known {
        Some(samples) => samples,
        None => {
            let samples: Samples = regions
                .iter()
                .map(|region| {
                    region
                        .loops
                        .iter()
                        .map(|outline| outline.sample().ok())
                        .collect()
                })
                .collect();
            if cached {
                SAMPLES.with(|known| known.borrow_mut().insert(key, samples.clone()));
            }
            samples
        }
    };
    add(
        "sample outlines (ms)",
        sampling.elapsed().as_secs_f64() * 1000.0,
    );
    samples
}

/// The placed plans of `objects`, drawn on one sheet: one entry for each object, `None` where it has
/// no plan. A joint between two objects' regions of one material is left out of both outlines, so
/// two walls that meet read as one region, with no line through the joint. `compare` is given each
/// object's sampled outline points and says whether its regions take part in that comparison, so
/// the caller can leave out what the sheet does not show. Every object still gets its own output.
#[must_use]
pub fn placed_sheet(
    state: &State,
    shown: Option<u64>,
    objects: &[&Object],
    compare: &dyn Fn(&[Point]) -> bool,
) -> Vec<Option<Placed>> {
    placed_sheet_with(state, shown, objects, compare, JointRule::default())
}

/// The placed sheet as `placed_sheet`, with its joints matched by `rule` (see [`JointRule`]).
#[must_use]
pub fn placed_sheet_with(
    state: &State,
    shown: Option<u64>,
    objects: &[&Object],
    compare: &dyn Fn(&[Point]) -> bool,
    rule: JointRule,
) -> Vec<Option<Placed>> {
    let parts: Vec<Option<Parts>> = objects
        .iter()
        .map(|object| parts_of(state, object, shown, false))
        .collect();
    placed_from_parts(parts, compare, rule)
}

/// The placed sheet of objects whose parts are already built, in the order given.
fn placed_from_parts(
    parts: Vec<Option<Parts>>,
    compare: &dyn Fn(&[Point]) -> bool,
    rule: JointRule,
) -> Vec<Option<Placed>> {
    let compared = compared_of(&parts, compare);
    let indexing = std::time::Instant::now();
    let (offsets, sheet_edges) = sheet_index(&parts, &compared, rule);
    add(
        "sheet index (ms)",
        indexing.elapsed().as_secs_f64() * 1000.0,
    );
    parts
        .into_iter()
        .zip(offsets)
        .map(|(part, offset)| {
            let part = part?;
            let cut_outlines = cut_outlines_of(&part, offset, &sheet_edges, rule);
            Some(Placed {
                lines: part.lines,
                below: part.below,
                cut_outlines,
                regions: part.regions,
                texts: part.texts,
            })
        })
        .collect()
}

/// Whether each object's outline points take part in the sheet's joints, as `compare` says.
pub(super) fn compared_of(
    parts: &[Option<Parts>],
    compare: &dyn Fn(&[Point]) -> bool,
) -> Vec<bool> {
    parts
        .iter()
        .map(|part| {
            part.as_ref().is_some_and(|part| {
                let points: Vec<Point> = part
                    .samples
                    .iter()
                    .flat_map(|loops| loops.iter().flatten().flatten().copied())
                    .collect();
                compare(&points)
            })
        })
        .collect()
}

/// The placed sheet of one object, its outlines cut by the joints the sheet's edges make.
pub(super) fn placed_of(
    part: &Parts,
    offset: usize,
    sheet_edges: &EdgeIndex,
    rule: JointRule,
) -> Placed {
    Placed {
        lines: part.lines.clone(),
        below: part.below.clone(),
        cut_outlines: cut_outlines_of(part, offset, sheet_edges, rule),
        regions: part.regions.clone(),
        texts: part.texts.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::plan::Level;

    #[test]
    fn a_roof_beam_or_upper_line_over_the_cut_is_above_and_a_wall_line_is_not() {
        let line = |role: PlanRole, category: &str| PlanCurve {
            curve: Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap(),
            role,
            category: category.to_owned(),
            level: Level::Medium,
            hatch: None,
        };
        assert_eq!(role_of(&line(PlanRole::Cut, "roof")), PlanRole::Above);
        assert_eq!(role_of(&line(PlanRole::Projected, "beam")), PlanRole::Above);
        assert_eq!(role_of(&line(PlanRole::Cut, "upper")), PlanRole::Above);
        assert_eq!(role_of(&line(PlanRole::Cut, "structure")), PlanRole::Cut);
        assert_eq!(role_of(&line(PlanRole::Below, "roof")), PlanRole::Below);
    }
}
