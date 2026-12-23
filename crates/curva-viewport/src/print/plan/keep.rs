//! The kept sheet: each object's placed plan is kept while it is up to date, and only the stale ones are
//! made again.

use super::*;

// How many objects the kept sheet made again, counted by the tests.
#[cfg(test)]
thread_local! {
    pub(super) static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// The stale object ids of the last kept sheet, and (now none) the made ones, counted by the tests.
#[cfg(test)]
thread_local! {
    pub(super) static STALE_LOG: std::cell::RefCell<(Vec<u64>, Vec<u64>)> = const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
}

/// The sampled outlines of an object's placed regions, as `parts_of` makes them.
pub(super) type Samples = Vec<Vec<Option<Vec<Point>>>>;

// The sampled outlines, by `sample_key`. Sampling reads only the object's placed loops, so a kept
// sheet samples an object again only when its loops change, whichever keeper asks for it.
thread_local! {
    pub(super) static SAMPLES: std::cell::RefCell<std::collections::HashMap<u128, Samples>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The placed sheet of `objects` at `view`, with each object's result kept in `keeper`. A kept result
/// is used while it is up to date. An object without a plan is never kept and never a neighbour: it
/// gives no lines and no joint, so its result is `None`. The stale results are made again together,
/// from the objects near any of them, which gives what `placed_sheet` gives on the whole sheet: the
/// store's neighbour rule is what makes that so, and the tests check it. `keeper`'s cell size is the
/// caller's choice, in the model's units.
#[must_use]
pub fn placed_sheet_kept(
    keeper: &mut ShapeKeeper<(u128, Option<Placed>)>,
    view: Viewpoint,
    state: &State,
    objects: &[&Object],
    compare: &dyn Fn(&[Point]) -> bool,
) -> Vec<Option<Placed>> {
    placed_sheet_kept_with(keeper, view, state, objects, compare, JointRule::default())
}

/// The kept placed sheet as `placed_sheet_kept`, with its joints matched by `rule`. A change of rule
/// makes every kept result stale, since the rule is part of each object's key.
#[must_use]
pub fn placed_sheet_kept_with(
    keeper: &mut ShapeKeeper<(u128, Option<Placed>)>,
    view: Viewpoint,
    state: &State,
    objects: &[&Object],
    compare: &dyn Fn(&[Point]) -> bool,
    rule: JointRule,
) -> Vec<Option<Placed>> {
    let shown = view.shown_level();
    let mut clock = std::time::Instant::now();
    SAMPLES.with(|known| {
        let mut known = known.borrow_mut();
        if known.len() > 4 * objects.len() + 64 {
            known.clear();
        }
    });
    let parts: Vec<Option<Parts>> = objects
        .iter()
        .map(|object| parts_of(state, object, shown, true))
        .collect();
    phase("parts (ms)", &mut clock);
    let planned: Vec<bool> = parts.iter().map(Option::is_some).collect();
    // What each object's placed plan depends on besides its box: its regions' materials and styles
    // and its lines. A change to any of these makes its result and its neighbours' results stale.
    let prints: Vec<u128> = parts
        .iter()
        .map(|part| fingerprint(part) ^ rule.salt())
        .collect();
    phase("fingerprint (ms)", &mut clock);
    update_footprints(keeper, view, objects, &parts, &planned, &prints);
    let stale: Vec<usize> = (0..objects.len())
        .filter(|&i| planned[i])
        .filter(|&i| {
            !keeper
                .get(view, objects[i].id)
                .is_some_and(|(seen, _)| *seen == prints[i])
        })
        .collect();
    #[cfg(test)]
    MADE.with(|made| made.set(made.get() + stale.len()));
    #[cfg(test)]
    STALE_LOG.with(|log| log.borrow_mut().0 = stale.iter().map(|&i| objects[i].id).collect());
    phase("stale lookup (ms)", &mut clock);
    record("stale objects (count)", stale.len() as f64);
    if !stale.is_empty() {
        make_stale(
            keeper, view, objects, &parts, compare, &stale, &prints, rule, &mut clock,
        );
    }
    let out = objects
        .iter()
        .enumerate()
        .map(|(i, object)| {
            if !planned[i] {
                return None;
            }
            keeper
                .get(view, object.id)
                .and_then(|(_, placed)| placed.clone())
        })
        .collect();
    phase("output (ms)", &mut clock);
    out
}

/// Brings the kept store up to date with the objects. An object that left the sheet, or lost its
/// plan, is dropped; one that moved or changed style is set again with its new footprint.
fn update_footprints(
    keeper: &mut ShapeKeeper<(u128, Option<Placed>)>,
    view: Viewpoint,
    objects: &[&Object],
    parts: &[Option<Parts>],
    planned: &[bool],
    prints: &[u128],
) {
    let index: std::collections::HashMap<u64, usize> = objects
        .iter()
        .enumerate()
        .map(|(i, object)| (object.id, i))
        .collect();
    // An object that left the sheet, or lost its plan, leaves the store.
    for id in keeper.shown() {
        let is_planned = index.get(&id).is_some_and(|&i| planned[i]);
        if !is_planned && keeper.footprint_of(view, id).is_some() {
            keeper.set(view, id, None);
        }
    }
    for (i, object) in objects.iter().enumerate() {
        let Some(part) = &parts[i] else {
            continue;
        };
        let footprint = Footprint::plan(plan_box(Some(part)));
        let moved = keeper.footprint_of(view, object.id) != Some(footprint);
        let restyled = keeper
            .kept(view, object.id)
            .is_some_and(|(seen, _)| *seen != prints[i]);
        if moved || restyled {
            // Leaving and rejoining the sheet changes the object and the neighbours it meets.
            keeper.set(view, object.id, None);
            keeper.set(view, object.id, Some(footprint));
        }
    }
}

/// Makes the stale objects again, all together, and puts each result in the store. Every object's
/// parts are built already and give the edges the joints are looked up in, so a neighbour that is
/// not stale is only read; a neighbour whose result could change is stale itself, through revisions.
#[allow(clippy::too_many_arguments)]
fn make_stale(
    keeper: &mut ShapeKeeper<(u128, Option<Placed>)>,
    view: Viewpoint,
    objects: &[&Object],
    parts: &[Option<Parts>],
    compare: &dyn Fn(&[Point]) -> bool,
    stale: &[usize],
    prints: &[u128],
    rule: JointRule,
    clock: &mut std::time::Instant,
) {
    let compared = compared_of(parts, compare);
    let (offsets, sheet_edges) = sheet_index(parts, &compared, rule);
    let made: Vec<Option<Placed>> = stale
        .iter()
        .map(|&i| {
            parts[i]
                .as_ref()
                .map(|part| placed_of(part, offsets[i], &sheet_edges, rule))
        })
        .collect();
    let sheet_ms = phase("sheet run (ms)", clock);
    record("objects made (count)", stale.len() as f64);
    record("per object (ms)", sheet_ms / stale.len() as f64);
    for (&i, placed) in stale.iter().zip(made) {
        keeper.put(view, objects[i].id, (prints[i], placed));
    }
}
