//! The parts of an object's plan: its regions, sampled outlines, lines and texts, and the placed sheet made
//! from them.

use super::*;
use curva_document::plan::PlanRole;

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
/// Whether an object is hidden in plan by its own `plan_visibility` choice: `hidden` shows nothing,
/// and every other value, or none, is the default, which shows its plan as it does now.
pub(super) fn hidden_on_plan(object: &Object) -> bool {
    match &object.shape {
        Shape::Opo(opo) => is_hidden(opo.values.get("plan_visibility").and_then(|v| v.as_str())),
        _ => false,
    }
}

/// Whether an object's own choice is `projection`: its lines are never shown above the cut.
pub(super) fn object_projection(object: &Object) -> bool {
    match &object.shape {
        Shape::Opo(opo) => {
            opo.values.get("plan_visibility").and_then(|v| v.as_str()) == Some("projection")
        }
        _ => false,
    }
}

fn is_hidden(choice: Option<&str>) -> bool {
    choice == Some("hidden")
}

#[cfg(test)]
mod plan_visibility_tests {
    use super::is_hidden;

    #[test]
    fn only_a_hidden_choice_hides_the_plan() {
        assert!(is_hidden(Some("hidden")));
        assert!(!is_hidden(Some("projection")));
        assert!(!is_hidden(None));
    }
}

#[derive(Debug)]
pub(super) struct Parts {
    pub(super) regions: Vec<PlanHatch>,
    /// Each region's loops, sampled; `None` where a loop could not be sampled.
    pub(super) samples: Vec<Vec<Option<Vec<Point>>>>,
    pub(super) lines: Vec<Curve>,
    pub(super) below: Vec<Curve>,
    pub(super) above: Vec<Curve>,
    pub(super) above_choice: AboveChoice,
    pub(super) texts: Vec<PlacedText>,
}

/// The level an OPO object stands on, by id, if it has one.
/// What an object's own `plan_visibility` says about its lines above the cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboveChoice {
    /// The drawing style's Above setting decides (Hide, Dashed or Solid).
    ByStyle,
    /// Dashed whatever the style says (`overhead`).
    Overhead,
}

/// The object's own choice for lines above the cut; `projection` (never when above) is handled by
/// the band, so it reads as `ByStyle` here.
pub(super) fn above_choice_of(object: &Object) -> AboveChoice {
    match &object.shape {
        Shape::Opo(opo)
            if opo.values.get("plan_visibility").and_then(|v| v.as_str()) == Some("overhead") =>
        {
            AboveChoice::Overhead
        }
        _ => AboveChoice::ByStyle,
    }
}

/// Whether an object's plan lies wholly under the cut, wholly above it, or across it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    /// Wholly under the cut.
    Under,
    /// Across the cut.
    Across,
    /// Wholly above the cut.
    Over,
}

/// The lowest and highest sampled heights of a plan's curves; with no points, an empty range
/// (low above high).
pub(super) fn extent_of<'a>(curves: impl Iterator<Item = &'a Curve>) -> (f64, f64) {
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for curve in curves {
        let Ok(points) = curve.divided(8) else {
            continue;
        };
        for point in points {
            low = low.min(point[2]);
            high = high.max(point[2]);
        }
    }
    (low, high)
}

/// The band of a plan's curves at `cut`, from their lowest and highest sampled points. A plan with
/// no points lies across, as before.
pub fn band_of<'a>(curves: impl Iterator<Item = &'a Curve>, cut: f64) -> Band {
    let (low, high) = extent_of(curves);
    if low > high {
        Band::Across
    } else if high <= cut {
        Band::Under
    } else if low >= cut {
        Band::Over
    } else {
        Band::Across
    }
}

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

/// The storey an object stands in: its level's floor, and the next level's floor above it, where
/// known. What hangs in this storey shows above the cut; what lies in the storey above does not.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Storey {
    pub(super) floor: Option<f64>,
    pub(super) ceiling: Option<f64>,
}

pub(super) fn storey_of(state: &State, level: Option<u64>) -> Storey {
    let Some(id) = level else {
        return Storey::default();
    };
    Storey {
        floor: state.levels.get(id).map(|level| level.elevation),
        ceiling: state.levels.above(id).map(|level| level.elevation),
    }
}

/// Sorts an object's placed plan lines into lines, lines below the cut and lines above it. Wholly
/// above the cut, all are above; wholly under it, all below; across it, each is by its role. `None`
/// for a projection wholly above the cut, which is never shown there. Within its storey, what lies
/// wholly above the storey's ceiling, or wholly under its floor, is left out.
fn sort_by_band(
    placed: Vec<(PlanRole, Curve)>,
    cut: Option<f64>,
    projection: bool,
    storey: Storey,
) -> Option<(Vec<Curve>, Vec<Curve>, Vec<Curve>)> {
    let band = cut.map(|cut| band_of(placed.iter().map(|(_, curve)| curve), cut));
    if band == Some(Band::Over) && projection {
        return None;
    }
    let (low, high) = extent_of(placed.iter().map(|(_, curve)| curve));
    if storey.ceiling.is_some_and(|ceiling| low >= ceiling)
        || storey.floor.is_some_and(|floor| high <= floor)
    {
        return Some((Vec::new(), Vec::new(), Vec::new()));
    }
    let (mut lines, mut below, mut above): (Vec<Curve>, Vec<Curve>, Vec<Curve>) =
        (Vec::new(), Vec::new(), Vec::new());
    for (role, curve) in placed {
        let kept = match (band, role) {
            (Some(Band::Over), _) => &mut above,
            (Some(Band::Under), _) => &mut below,
            (_, PlanRole::Projected) => &mut below,
            (_, PlanRole::Hidden) => &mut above,
            _ => &mut lines,
        };
        push_line(kept, curve);
    }
    Some((lines, below, above))
}

pub(super) fn parts_of(
    state: &State,
    object: &Object,
    shown: Option<u64>,
    cached: bool,
    cut: Option<f64>,
) -> Option<Parts> {
    let plan = of(state, object)?;
    if hidden_on_plan(object) {
        return None;
    }
    let instance = object.shape.as_instance()?;
    let object_level = level_of(object);
    let set = shown_on_plan(plan, object_level, shown, &state.levels);
    let window_cut_out = opening_out_of_cut(state, object, cut);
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
    let placed: Vec<(PlanRole, Curve)> = set
        .curves
        .iter()
        .filter(|line| !(window_cut_out && line.role == PlanRole::Cut))
        .filter(|line| line.level == Level::Medium)
        .filter_map(|line| Some((line.role, place(&line.curve)?)))
        .collect();
    let storey = storey_of(state, object_level);
    // A window or door the cut passes through is across it by its own sill and head: its plan lines
    // are flat, so their heights say nothing. Its roles then decide what shows, as a cut does.
    let band_cut = if opening_across_cut(state, object, cut) {
        None
    } else {
        cut
    };
    let (lines, below, above) = sort_by_band(placed, band_cut, object_projection(object), storey)?;
    let above_choice = above_choice_of(object);
    let texts: Vec<PlacedText> = set
        .texts
        .iter()
        .filter(|text| text.level == Level::Medium)
        .filter_map(|text| {
            let shape = Shape::Annotation(Annotation::Text(text.text.clone()));
            match shape_placed(&shape, &instance.placement) {
                Some(Shape::Annotation(Annotation::Text(placed))) => Some(PlacedText {
                    text: placed,
                    room: text.room,
                }),
                _ => None,
            }
        })
        .collect();
    Some(Parts {
        regions,
        samples,
        lines,
        below,
        above,
        above_choice,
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

/// Whether a plan cut at `cut` misses a window that runs from `sill` up to `head` (model units): a
/// window wholly above the cut or wholly below it has no cut lines.
#[must_use]
pub(super) fn misses_cut(cut: f64, sill: f64, head: f64) -> bool {
    cut < sill || cut > head
}

/// Whether an object is a door or window whose cut lines the plan's cut misses. The others keep their
/// lines, and so does every object when there is no cut.
/// Whether an OPO object is a door or a window, the openings the cut can miss.
fn is_opening_type(opo_type: &str) -> bool {
    opo_type.starts_with("door-") || opo_type.starts_with("window-")
}

fn opening_out_of_cut(state: &State, object: &Object, cut: Option<f64>) -> bool {
    let (Some(cut), Shape::Opo(opo)) = (cut, &object.shape) else {
        return false;
    };
    let Some(height) = opo.values.get("height").and_then(|value| value.as_f64()) else {
        return false;
    };
    if !is_opening_type(&opo.opo_type) {
        return false;
    }
    // A window's sill is its own value, in metres; the placement holds it only once built.
    let sill = match opo
        .values
        .get("sill_height")
        .and_then(|value| value.as_f64())
    {
        Some(metres) => metres * 1000.0 / state.unit.millimetres(),
        None => opo.placement[3][2],
    };
    let head = sill + height * 1000.0 / state.unit.millimetres();
    misses_cut(cut, sill, head)
}

/// Whether an opening (a window or a door) is cut through by the plan at `cut`: its sill and head
/// lie on either side of it.
fn opening_across_cut(state: &State, object: &Object, cut: Option<f64>) -> bool {
    let Shape::Opo(opo) = &object.shape else {
        return false;
    };
    is_opening_type(&opo.opo_type) && cut.is_some() && !opening_out_of_cut(state, object, cut)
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
    placed_sheet_cut(state, shown, None, objects, compare)
}

/// The placed sheet on the cut at `cut` (model units, or none): a door or window the cut misses has
/// no cut lines.
pub fn placed_sheet_cut(
    state: &State,
    shown: Option<u64>,
    cut: Option<f64>,
    objects: &[&Object],
    compare: &dyn Fn(&[Point]) -> bool,
) -> Vec<Option<Placed>> {
    let parts: Vec<Option<Parts>> = objects
        .iter()
        .map(|object| parts_of(state, object, shown, false, cut))
        .collect();
    placed_from_parts(parts, compare)
}

/// The placed sheet of objects whose parts are already built, in the order given.
fn placed_from_parts(
    parts: Vec<Option<Parts>>,
    compare: &dyn Fn(&[Point]) -> bool,
) -> Vec<Option<Placed>> {
    let compared = compared_of(&parts, compare);
    let indexing = std::time::Instant::now();
    let (offsets, sheet_edges) = sheet_index(&parts, &compared);
    add(
        "sheet index (ms)",
        indexing.elapsed().as_secs_f64() * 1000.0,
    );
    parts
        .into_iter()
        .zip(offsets)
        .map(|(part, offset)| {
            let part = part?;
            let cut_outlines = cut_outlines_of(&part, offset, &sheet_edges);
            Some(Placed {
                lines: part.lines,
                below: part.below,
                above: part.above,
                above_choice: part.above_choice,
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
pub(super) fn placed_of(part: &Parts, offset: usize, sheet_edges: &EdgeIndex) -> Placed {
    Placed {
        lines: part.lines.clone(),
        below: part.below.clone(),
        above: part.above.clone(),
        above_choice: part.above_choice,
        cut_outlines: cut_outlines_of(part, offset, sheet_edges),
        regions: part.regions.clone(),
        texts: part.texts.clone(),
    }
}

#[cfg(test)]
mod height_tests {
    use super::{Band, band_of};
    use curva_kernel::Curve;

    /// A vertical line from `low` to `high` at the origin.
    fn upright(low: f64, high: f64) -> Curve {
        Curve::Line {
            start: [0.0, 0.0, low],
            end: [0.0, 0.0, high],
        }
    }

    #[test]
    fn a_beam_at_2700_is_above_a_cut_at_1200() {
        let beam = [upright(2700.0, 2900.0)];
        assert_eq!(band_of(beam.iter(), 1200.0), Band::Over);
    }

    #[test]
    fn furniture_under_the_cut_is_below_it() {
        let sofa = [upright(0.0, 900.0)];
        assert_eq!(band_of(sofa.iter(), 1200.0), Band::Under);
    }

    #[test]
    fn a_column_through_the_cut_is_across_it() {
        let column = [upright(0.0, 3000.0)];
        assert_eq!(band_of(column.iter(), 1200.0), Band::Across);
    }

    #[test]
    fn a_plan_with_no_points_is_across() {
        let none: [Curve; 0] = [];
        assert_eq!(band_of(none.iter(), 1200.0), Band::Across);
    }
}

#[cfg(test)]
mod band_sort_tests {
    use super::{Band, PlanRole, Storey, band_of, sort_by_band};
    use curva_kernel::Curve;

    fn at(low: f64, high: f64, role: PlanRole) -> (PlanRole, Curve) {
        (
            role,
            Curve::Line {
                start: [0.0, 0.0, low],
                end: [0.0, 0.0, high],
            },
        )
    }

    #[test]
    fn a_beam_wholly_above_is_above_even_when_its_lines_are_projected() {
        let beam = vec![at(2700.0, 2900.0, PlanRole::Projected)];
        let (lines, below, above) =
            sort_by_band(beam, Some(1200.0), false, Storey::default()).unwrap();
        assert!(lines.is_empty() && below.is_empty());
        assert_eq!(above.len(), 1);
    }

    #[test]
    fn furniture_under_the_cut_is_below_whatever_its_role() {
        let sofa = vec![
            at(0.0, 900.0, PlanRole::Cut),
            at(0.0, 800.0, PlanRole::Hidden),
        ];
        let (lines, below, above) =
            sort_by_band(sofa, Some(1200.0), false, Storey::default()).unwrap();
        assert!(lines.is_empty() && above.is_empty());
        assert_eq!(below.len(), 2);
    }

    #[test]
    fn a_projection_wholly_above_the_cut_is_not_shown() {
        let beam = vec![at(2700.0, 2900.0, PlanRole::Hidden)];
        assert!(sort_by_band(beam, Some(1200.0), true, Storey::default()).is_none());
    }

    #[test]
    fn a_projection_across_the_cut_is_shown_by_role() {
        let column = vec![at(0.0, 3000.0, PlanRole::Projected)];
        let (_, below, _) = sort_by_band(column, Some(1200.0), true, Storey::default()).unwrap();
        assert_eq!(below.len(), 1);
        assert_eq!(
            band_of(
                [at(0.0, 3000.0, PlanRole::Cut)].iter().map(|(_, c)| c),
                1200.0
            ),
            Band::Across
        );
    }

    /// Two storeys: level 0 from 0 to 3000, level 1 from 3000 up.
    const GROUND: Storey = Storey {
        floor: Some(0.0),
        ceiling: Some(3000.0),
    };

    #[test]
    fn a_beam_in_this_storey_is_above_the_cut_but_the_storey_above_is_left_out() {
        let beam = vec![at(2700.0, 2900.0, PlanRole::Projected)];
        let (_, _, above) = sort_by_band(beam, Some(1200.0), false, GROUND).unwrap();
        assert_eq!(above.len(), 1);
        let slab_above = vec![at(3000.0, 3200.0, PlanRole::Projected)];
        let (lines, below, above) = sort_by_band(slab_above, Some(1200.0), false, GROUND).unwrap();
        assert!(lines.is_empty() && below.is_empty() && above.is_empty());
    }

    #[test]
    fn the_storey_below_is_left_out_of_below() {
        let under_floor = vec![at(-300.0, -100.0, PlanRole::Projected)];
        let (lines, below, above) = sort_by_band(under_floor, Some(1200.0), false, GROUND).unwrap();
        assert!(lines.is_empty() && below.is_empty() && above.is_empty());
    }

    #[test]
    fn with_no_level_everything_is_taken() {
        let beam = vec![at(3000.0, 3200.0, PlanRole::Hidden)];
        let (_, _, above) = sort_by_band(beam, Some(1200.0), false, Storey::default()).unwrap();
        assert_eq!(above.len(), 1);
    }
}
