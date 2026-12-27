//! `Clash`: finds the pairs of objects that share solid volume, and selects them. Boxes are
//! compared first, then the solids themselves, so that objects which only touch are not clashes.
//! A door in its own wall, and two walls joined at an end, are not clashes either.

use crate::Message;
use crate::ViewRequest;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef, Value};
use curva_architecture::walls::WALL_TYPE;
use curva_document::{Document, Shape};
use curva_kernel::{Body, Combine, Point};
use std::cell::RefCell;

/// One clashing pair kept for Next and Previous: its two ids and the box round both objects.
#[derive(Clone)]
struct Found {
    a: u64,
    b: u64,
    lo: Point,
    hi: Point,
}

/// The pairs the last Clash found, and which one Next and Previous are on.
struct Pairs {
    found: Vec<Found>,
    at: usize,
}

thread_local! {
    /// The last list, kept in the session only: it is not saved with the document.
    static LIST: RefCell<Option<Pairs>> = const { RefCell::new(None) };
}

/// Keeps the pairs of a Clash for Next and Previous, each with the box round its two objects.
/// An empty list clears the old one, so that Next finds nothing to step through.
fn keep_list(found: &[(f64, u64, u64)], all: &[Solid<'_>]) {
    let bounds = |id: u64| all.iter().find(|s| s.id == id).map(|s| s.bounds);
    let kept: Vec<Found> = found
        .iter()
        .filter_map(|&(_, a, b)| {
            let (lo_a, hi_a) = bounds(a)?;
            let (lo_b, hi_b) = bounds(b)?;
            let lo = [0, 1, 2].map(|k| lo_a[k].min(lo_b[k]));
            let hi = [0, 1, 2].map(|k| hi_a[k].max(hi_b[k]));
            Some(Found { a, b, lo, hi })
        })
        .collect();
    LIST.with(|list| {
        *list.borrow_mut() = (!kept.is_empty()).then_some(Pairs { found: kept, at: 0 });
    });
}

/// Moves Next (`step` 1) or Previous (`step` -1) through the kept pairs: selects the pair and
/// zooms the view to the box round it.
fn step_through(step: isize) -> Made {
    LIST.with(|list| {
        let mut list = list.borrow_mut();
        let Some(pairs) = list.as_mut() else {
            return Made {
                message: Some(Message::new("done.clash_no_list")),
                ..Made::default()
            };
        };
        let count = pairs.found.len();
        // `count` is never zero: an empty list is not kept.
        pairs.at = (pairs.at as isize + step).rem_euclid(count as isize) as usize;
        let pair = pairs.found[pairs.at].clone();
        let pad = [0, 1, 2].map(|k| 0.25 * (pair.hi[k] - pair.lo[k]).max(1.0e-6));
        let lo = [0, 1, 2].map(|k| pair.lo[k] - pad[k]);
        let hi = [0, 1, 2].map(|k| pair.hi[k] + pad[k]);
        Made {
            message: Some(Message::with(
                "done.clash_step",
                vec![
                    (pairs.at + 1).to_string(),
                    count.to_string(),
                    pair.a.to_string(),
                    pair.b.to_string(),
                ],
            )),
            edits: vec![Edit::Select(vec![pair.a, pair.b])],
            view: Some(ViewRequest::ZoomWindow(lo, hi)),
            ..Made::default()
        }
    })
}

/// `ClashNext`: the next pair of the last Clash, selected and zoomed to.
#[derive(Default)]
pub struct ClashNext;
impl Recipe for ClashNext {
    const NAME: &'static str = "ClashNext";
    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        Vec::new()
    }
    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        Ok(step_through(1))
    }
}

/// `ClashPrevious`: the pair before the current one of the last Clash.
#[derive(Default)]
pub struct ClashPrevious;
impl Recipe for ClashPrevious {
    const NAME: &'static str = "ClashPrevious";
    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        Vec::new()
    }
    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        Ok(step_through(-1))
    }
}

/// The smallest shared volume that counts, in cubic millimetres.
const MIN_VOLUME_MM3: f64 = 1000.0;

/// One solid taking part: its id, its body, its box, its volume, whether it is a wall and, for a
/// wall, its path and thickness in the model's unit; and the wall a door sits in, if it is one.
pub(crate) struct Solid<'a> {
    /// The object's id.
    pub id: u64,
    /// Its solid.
    pub body: &'a Body,
    /// Its lowest and highest corners.
    pub bounds: (Point, Point),
    /// Its volume.
    pub volume: f64,
    /// Whether it is a wall.
    pub wall: bool,
    /// A wall's path, if it is one.
    pub path: Option<Vec<Point>>,
    /// A wall's thickness, in the model's unit.
    pub thickness: f64,
    /// The id of the wall a door sits in, if it is one.
    pub host: Option<u64>,
}

/// Whether two boxes overlap by more than `tolerance` in every direction. Boxes that only touch
/// do not overlap.
pub(crate) fn boxes_overlap(a: (Point, Point), b: (Point, Point), tolerance: f64) -> bool {
    (0..3).all(|k| a.1[k].min(b.1[k]) - a.0[k].max(b.0[k]) > tolerance)
}

/// The volume two solids share, or `None` when the kernel cannot tell.
pub(crate) fn shared_volume(a: &Body, b: &Body) -> Option<f64> {
    match a.combined(b, Combine::Intersection).ok()? {
        Some(common) => common.volume().ok(),
        None => Some(0.0),
    }
}

/// The distance in plan from `p` to the straight piece from `a` to `b`.
fn distance_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (d, w) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let len2 = d[0] * d[0] + d[1] * d[1];
    let t = if len2 > 0.0 {
        ((w[0] * d[0] + w[1] * d[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (dx, dy) = (w[0] - t * d[0], w[1] - t * d[1]);
    dx.hypot(dy)
}

/// The distance in plan from `p` to the nearest point of a path.
fn distance_to_path(p: Point, path: &[Point]) -> f64 {
    path.windows(2)
        .map(|s| distance_to_segment(p, s[0], s[1]))
        .fold(f64::INFINITY, f64::min)
}

/// Whether one end of `path` lies within `reach` of `other`.
fn an_end_on(path: &[Point], other: &[Point], reach: f64) -> bool {
    match (path.first(), path.last()) {
        (Some(&start), Some(&end)) => {
            distance_to_path(start, other) <= reach || distance_to_path(end, other) <= reach
        }
        _ => false,
    }
}

/// Whether two wall paths are joined: an end of one lies within half the other's thickness, plus
/// `tolerance`, of the other's path. Walls at any angle join this way; two that cross in the
/// middle, with no end near the other, do not.
pub(crate) fn paths_joined(
    a: &[Point],
    thick_a: f64,
    b: &[Point],
    thick_b: f64,
    tolerance: f64,
) -> bool {
    an_end_on(a, b, thick_b / 2.0 + tolerance) || an_end_on(b, a, thick_a / 2.0 + tolerance)
}

/// Whether two walls meet at a joint, judged on their boxes when a path is not known: their
/// overlap reaches one wall's end, within that wall's thickness.
pub(crate) fn wall_joint(a: (Point, Point), b: (Point, Point), tolerance: f64) -> bool {
    let overlap: (Point, Point) = (
        std::array::from_fn(|k| a.0[k].max(b.0[k])),
        std::array::from_fn(|k| a.1[k].min(b.1[k])),
    );
    at_end(a, overlap, tolerance) || at_end(b, overlap, tolerance)
}

/// Whether `overlap` lies at one end of `wall`, along its long way and within its thickness.
fn at_end(wall: (Point, Point), overlap: (Point, Point), tolerance: f64) -> bool {
    let extent = |k: usize| wall.1[k] - wall.0[k];
    let long = if extent(0) >= extent(1) { 0 } else { 1 };
    let thick = extent(1 - long);
    let from_low = overlap.0[long] - wall.0[long];
    let from_high = wall.1[long] - overlap.1[long];
    from_low <= thick + tolerance || from_high <= thick + tolerance
}

/// Whether two solids are no clash whatever they share: one is a door in the other wall, or both
/// are walls that meet at a joint.
fn allowed(a: &Solid<'_>, b: &Solid<'_>, tolerance: f64) -> bool {
    if a.host == Some(b.id) || b.host == Some(a.id) {
        return true;
    }
    if !(a.wall && b.wall) {
        return false;
    }
    match (&a.path, &b.path) {
        (Some(pa), Some(pb)) => paths_joined(pa, a.thickness, pb, b.thickness, tolerance),
        _ => wall_joint(a.bounds, b.bounds, tolerance),
    }
}

/// The clashing pairs with the volume they share, in model units, biggest first. `unit_mm` is how
/// many millimetres one model unit is.
#[cfg(test)]
pub(crate) fn clashes(solids: &[Solid<'_>], unit_mm: f64) -> Vec<(f64, u64, u64)> {
    let tolerance = 1.0 / unit_mm;
    let min_volume = MIN_VOLUME_MM3 / unit_mm.powi(3);
    let mut found = Vec::new();
    for (i, a) in solids.iter().enumerate() {
        for b in &solids[i + 1..] {
            if !boxes_overlap(a.bounds, b.bounds, tolerance) {
                continue;
            }
            let Some(shared) = shared_volume(a.body, b.body) else {
                continue;
            };
            if shared > min_volume && !allowed(a, b, tolerance) {
                found.push((shared, a.id, b.id));
            }
        }
    }
    found.sort_by(|x, y| y.0.total_cmp(&x.0));
    found
}

/// The clashing pairs with one object from each set, biggest overlap first. A pair is listed once,
/// and two objects that are both in `first` are not compared with each other.
pub(crate) fn clashes_between(
    first: &[Solid<'_>],
    second: &[Solid<'_>],
    unit_mm: f64,
) -> Vec<(f64, u64, u64)> {
    let tolerance = 1.0 / unit_mm;
    let min_volume = MIN_VOLUME_MM3 / unit_mm.powi(3);
    let mut seen = std::collections::HashSet::new();
    let mut found = Vec::new();
    for a in first {
        for b in second {
            if a.id == b.id {
                continue;
            }
            if !boxes_overlap(a.bounds, b.bounds, tolerance) {
                continue;
            }
            let key = (a.id.min(b.id), a.id.max(b.id));
            if seen.contains(&key) {
                continue;
            }
            let Some(shared) = shared_volume(a.body, b.body) else {
                continue;
            };
            if shared > min_volume && !allowed(a, b, tolerance) {
                seen.insert(key);
                found.push((shared, a.id, b.id));
            }
        }
    }
    found.sort_by(|x, y| y.0.total_cmp(&x.0));
    found
}

/// `Clash`: the selection's objects, or all of them when nothing is selected, checked in pairs.
#[derive(Default)]
pub struct Clash;

/// The layer thicknesses of a wall, summed, in metres as the wall's layers keep them.
fn wall_thickness_m(opo: &curva_document::opo::OpoObject) -> f64 {
    opo.values
        .get("layers")
        .and_then(|v| v.as_array())
        .map(|layers| {
            layers
                .iter()
                .filter_map(|l| l.get("thickness").and_then(|t| t.as_f64()))
                .sum()
        })
        .unwrap_or(0.0)
}

/// The solids the objects make: a body, or an OPO object's built copy. Built copies are left out
/// as objects of their own, so that each solid is counted once.
fn solids<'a>(doc: &'a Document, ids: &[u64], unit_mm: f64) -> Vec<Solid<'a>> {
    let objects = &doc.state().objects;
    let built: Vec<u64> = objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(opo) => opo.built,
            _ => None,
        })
        .collect();
    ids.iter()
        .filter(|&&id| !built.contains(&id))
        .filter_map(|&id| {
            let object = objects.iter().find(|o| o.id == id && !o.hidden)?;
            let (body, wall, path, thickness, host) = match &object.shape {
                Shape::Body(body) => (body, false, None, 0.0, None),
                Shape::Opo(opo) => {
                    let copy = objects.iter().find(|o| Some(o.id) == opo.built)?;
                    let body = copy.shape.body()?;
                    let wall = opo.opo_type == WALL_TYPE;
                    let path = opo.inputs.get("path").cloned();
                    let thickness = wall_thickness_m(opo) * 1000.0 / unit_mm;
                    (
                        body,
                        wall,
                        path,
                        thickness,
                        opo.host.as_ref().map(|h| h.wall),
                    )
                }
                _ => return None,
            };
            Some(Solid {
                id,
                body,
                bounds: body.bounds().ok()?,
                volume: body.volume().ok()?,
                wall,
                path,
                thickness,
                host,
            })
        })
        .collect()
}

impl Recipe for Clash {
    const NAME: &'static str = "Clash";

    /// A first set, then a second: Enter with nothing picked means everything for the first set,
    /// and the rest of the model (all but the first set) for the second.
    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.clash.first").optional(),
            StepDef::objects("prompt.clash.second").apart().optional(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let everything = cx.doc.selectable();
        let first: Vec<u64> = match cx.values.first() {
            Some(Value::Objects(ids)) if !ids.is_empty() => ids.clone(),
            _ => everything.clone(),
        };
        let second: Vec<u64> = match cx.values.get(1) {
            Some(Value::Objects(ids)) if !ids.is_empty() => ids.clone(),
            _ => everything
                .iter()
                .copied()
                .filter(|id| !first.contains(id))
                .collect(),
        };
        let unit_mm = cx.doc.state().unit.millimetres();
        let mut union = first.clone();
        union.extend(second.iter().copied());
        union.sort_unstable();
        union.dedup();
        let all = solids(cx.doc, &union, unit_mm);
        let (set_a, set_b): (Vec<Solid<'_>>, Vec<Solid<'_>>) =
            all.into_iter().partition(|s| first.contains(&s.id));
        let set_b: Vec<Solid<'_>> = set_b
            .into_iter()
            .filter(|s| second.contains(&s.id))
            .collect();
        let found = clashes_between(&set_a, &set_b, unit_mm);
        let all: Vec<Solid<'_>> = set_a.into_iter().chain(set_b).collect();
        keep_list(&found, &all);
        if found.is_empty() {
            return Ok(Made {
                message: Some(Message::new("done.clash_none")),
                ..Made::default()
            });
        }
        let (biggest, a, b) = found[0];
        let volume = |id: u64| {
            all.iter()
                .find(|s| s.id == id)
                .map_or(f64::NAN, |s| s.volume)
        };
        let smaller = volume(a).min(volume(b));
        // The first pair is the one selected; the list in the message gives the rest.
        let both = vec![a, b];
        let list = found
            .iter()
            .map(|(_, a, b)| format!("{a}-{b}"))
            .collect::<Vec<_>>()
            .join(", ");
        let mm3 = biggest * unit_mm.powi(3);
        let share = 100.0 * biggest / smaller;
        Ok(Made {
            message: Some(Message::with(
                "done.clash",
                vec![
                    found.len().to_string(),
                    list,
                    format!("{mm3:.0}"),
                    format!("{share:.0}"),
                ],
            )),
            edits: vec![Edit::Select(both)],
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The clashing pairs, in the order `clashes` finds them.
    fn pairs(solids: &[Solid<'_>], unit_mm: f64) -> Vec<(u64, u64)> {
        clashes(solids, unit_mm)
            .into_iter()
            .map(|(_, a, b)| (a, b))
            .collect()
    }

    fn cube(at: [f64; 3], size: f64) -> Body {
        Body::cuboid(at, [size, size, size]).expect("a cube")
    }

    /// A box `size` long, `wide` across, and `tall`, from `at`.
    fn block(at: [f64; 3], size: [f64; 3]) -> Body {
        Body::cuboid(at, size).expect("a box")
    }

    fn solid(id: u64, body: &Body) -> Solid<'_> {
        Solid {
            id,
            body,
            bounds: body.bounds().expect("bounds"),
            volume: body.volume().expect("volume"),
            wall: false,
            path: None,
            thickness: 0.0,
            host: None,
        }
    }

    fn wall<'a>(id: u64, body: &'a Body, path: &[Point], thickness: f64) -> Solid<'a> {
        Solid {
            wall: true,
            path: Some(path.to_vec()),
            thickness,
            ..solid(id, body)
        }
    }

    fn p(x: f64, y: f64) -> Point {
        [x, y, 0.0]
    }

    #[test]
    fn two_sets_clash_only_across_them() {
        // A and B overlap by 500 x 1000 x 1000 mm = 5e8 mm³; C is far away.
        let a = cube([0.0, 0.0, 0.0], 1000.0);
        let b = cube([500.0, 0.0, 0.0], 1000.0);
        let c = cube([5000.0, 0.0, 0.0], 1000.0);
        let set_a = [solid(1, &a)];
        let set_b = [solid(2, &b), solid(3, &c)];
        let across = clashes_between(&set_a, &set_b, 1.0);
        assert_eq!(across.len(), 1, "{across:?}");
        assert!((across[0].0 - 5.0e8).abs() < 1.0, "{across:?}");
        assert_eq!((across[0].1, across[0].2), (1, 2));
        // The same pair the other way round is found once.
        let reversed = clashes_between(&set_b, &set_a, 1.0);
        assert_eq!(reversed.len(), 1, "{reversed:?}");
        // Two objects that are both in the first set are not compared with each other.
        let both_in_first = [solid(1, &a), solid(2, &b)];
        let rest = [solid(3, &c)];
        assert!(clashes_between(&both_in_first, &rest, 1.0).is_empty());
    }

    #[test]
    fn next_and_previous_step_through_the_pairs_and_wrap() {
        let a = cube([0.0, 0.0, 0.0], 1000.0);
        let b = cube([500.0, 0.0, 0.0], 1000.0);
        let c = cube([5000.0, 0.0, 0.0], 1000.0);
        let d = cube([5500.0, 0.0, 0.0], 1000.0);
        let all = [solid(1, &a), solid(2, &b), solid(3, &c), solid(4, &d)];
        keep_list(&[(5.0e8, 1, 2), (5.0e8, 3, 4)], &all);
        let selected = |m: &Made| match m.edits.first() {
            Some(Edit::Select(ids)) => ids.clone(),
            _ => Vec::new(),
        };
        assert_eq!(selected(&step_through(1)), vec![3, 4]);
        assert_eq!(selected(&step_through(1)), vec![1, 2], "wraps to the first");
        assert_eq!(selected(&step_through(-1)), vec![3, 4], "back to the last");
        // A Clash that finds nothing clears the list, so Next has nothing to step through.
        keep_list(&[], &all);
        assert!(step_through(1).edits.is_empty());
    }

    #[test]
    fn a_deleted_object_leaves_its_pair_to_step_to_without_breaking() {
        // The pairs are kept when the Clash runs; deleting one of their objects afterwards must
        // not break Next: the selection keeps only what still exists, and the view still zooms.
        let a = cube([0.0, 0.0, 0.0], 1000.0);
        let b = cube([500.0, 0.0, 0.0], 1000.0);
        let all = [solid(1, &a), solid(2, &b)];
        keep_list(&[(5.0e8, 1, 2)], &all);
        let mut doc = curva_document::Document::default();
        let step = step_through(1);
        if let Some(Edit::Select(ids)) = step.edits.first() {
            doc.select(ids);
        }
        assert!(
            doc.selection().is_empty(),
            "no object in the document has these ids"
        );
        assert!(step.view.is_some(), "Next still zooms to the pair's box");
    }

    #[test]
    fn a_thousand_boxes_are_checked_quickly() {
        // A 10 x 10 x 10 grid of 1 m boxes, 2 m apart: none touch. One extra box, 500 mm into the
        // first, overlaps it by 500 x 1000 x 1000 mm³ = 5e8 mm³ and nothing else.
        // One body serves every grid box: only the planted box's solid differs, so the check
        // is timed on the boxes, as the solids are placed by their bounds.
        let base = cube([0.0, 0.0, 0.0], 1000.0);
        let planted = cube([500.0, 0.0, 0.0], 1000.0);
        let base_bounds = base.bounds().expect("bounds");
        let base_volume = base.volume().expect("volume");
        let mut all: Vec<Solid<'_>> = (0..1000)
            .map(|n| {
                let at = [n % 10, (n / 10) % 10, n / 100].map(|k| 2000.0 * k as f64);
                let (lo, hi) = base_bounds;
                Solid {
                    id: n as u64 + 1,
                    body: &base,
                    bounds: (
                        [0, 1, 2].map(|k| lo[k] + at[k]),
                        [0, 1, 2].map(|k| hi[k] + at[k]),
                    ),
                    volume: base_volume,
                    wall: false,
                    path: None,
                    thickness: 0.0,
                    host: None,
                }
            })
            .collect();
        all.push(solid(1001, &planted));
        let start = std::time::Instant::now();
        let found = clashes_between(&all, &all, 1.0);
        let elapsed = start.elapsed();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!((found[0].0 - 5.0e8).abs() < 1.0, "{found:?}");
        // A generous bound: the check is about a million box comparisons, and only one pair
        // needs the solids themselves.
        assert!(elapsed.as_secs() < 60, "took {elapsed:?}");
    }

    #[test]
    fn boxes_that_only_touch_do_not_overlap() {
        let a = ([0.0; 3], [1.0; 3]);
        let touching = ([1.0, 0.0, 0.0], [2.0, 1.0, 1.0]);
        let apart = ([3.0, 0.0, 0.0], [4.0, 1.0, 1.0]);
        let across = ([0.5, 0.5, 0.5], [1.5, 1.5, 1.5]);
        assert!(!boxes_overlap(a, touching, 1e-6));
        assert!(!boxes_overlap(a, apart, 1e-6));
        assert!(boxes_overlap(a, across, 1e-6));
    }

    #[test]
    fn overlapping_solids_clash_and_touching_ones_do_not() {
        let a = cube([0.0; 3], 1000.0);
        let overlapping = cube([500.0, 0.0, 0.0], 1000.0);
        let touching = cube([1000.0, 0.0, 0.0], 1000.0);
        let solids = [solid(1, &a), solid(2, &overlapping), solid(3, &touching)];
        assert_eq!(pairs(&solids, 1.0), vec![(1, 2), (2, 3)]);
    }

    #[test]
    fn clashes_come_biggest_overlap_first() {
        let a = cube([0.0; 3], 1.0);
        let small = cube([0.9, 0.0, 0.0], 1.0);
        let big = cube([0.5, 0.0, 0.0], 1.0);
        let found = clashes(&[solid(1, &a), solid(2, &small), solid(3, &big)], 1000.0);
        assert_eq!(found.len(), 3);
        assert!(found[0].0 >= found[1].0 && found[1].0 >= found[2].0);
        // The two small squares overlap most: 0.6 of a unit against 0.5 and 0.1.
        assert_eq!((found[0].1, found[0].2), (2, 3));
    }

    #[test]
    fn a_metre_model_counts_clashes_in_its_own_unit() {
        let a = cube([0.0; 3], 1.0);
        let half_in = cube([0.5, 0.0, 0.0], 1.0);
        assert_eq!(
            pairs(&[solid(1, &a), solid(2, &half_in)], 1000.0),
            vec![(1, 2)]
        );
        // A 2 mm overlap in each direction shares 8 mm³, under the 1000 mm³ that counts.
        let small = cube([0.0; 3], 0.01);
        let sliver = cube([0.008, 0.008, 0.008], 0.01);
        assert!(pairs(&[solid(1, &small), solid(2, &sliver)], 1000.0).is_empty());
    }

    #[test]
    fn a_door_in_its_own_wall_is_not_a_clash() {
        let wall_body = block([0.0; 3], [5000.0, 200.0, 2700.0]);
        let door = block([1000.0, 0.0, 0.0], [900.0, 200.0, 2100.0]);
        let mut door_solid = solid(2, &door);
        door_solid.host = Some(1);
        let path = [p(0.0, 100.0), p(5000.0, 100.0)];
        assert!(pairs(&[wall(1, &wall_body, &path, 200.0), door_solid], 1.0).is_empty());
    }

    #[test]
    fn walls_at_a_corner_join_at_thirty_and_forty_five_degrees() {
        let a = [p(0.0, 0.0), p(5000.0, 0.0)];
        let thirty = [
            p(5000.0, 0.0),
            p(5000.0 + 3000.0 * 30f64.to_radians().cos(), 1500.0),
        ];
        let forty_five = [p(5000.0, 0.0), p(7121.3, 2121.3)];
        assert!(paths_joined(&a, 200.0, &thirty, 200.0, 1.0));
        assert!(paths_joined(&a, 200.0, &forty_five, 200.0, 1.0));
    }

    #[test]
    fn a_wall_ending_on_another_makes_a_t_joint() {
        let a = [p(0.0, 0.0), p(5000.0, 0.0)];
        let t = [p(2500.0, 0.0), p(2500.0, 3000.0)];
        assert!(paths_joined(&a, 200.0, &t, 200.0, 1.0));
        let off = [p(2500.0, 150.0), p(2500.0, 3000.0)];
        assert!(!paths_joined(&a, 200.0, &off, 200.0, 1.0));
    }

    #[test]
    fn two_angled_walls_that_really_cross_are_not_joined() {
        let a = [p(0.0, 0.0), p(5000.0, 0.0)];
        let crossing = [p(2000.0, -1500.0), p(3000.0, 1500.0)];
        assert!(!paths_joined(&a, 200.0, &crossing, 200.0, 1.0));
    }

    #[test]
    fn walls_joined_at_their_ends_are_not_clashes_but_crossing_walls_are() {
        let along_body = block([0.0; 3], [5000.0, 200.0, 2700.0]);
        let corner_body = block([4800.0, 0.0, 0.0], [200.0, 3000.0, 2700.0]);
        let along = [p(0.0, 100.0), p(5000.0, 100.0)];
        let corner = [p(5000.0, 100.0), p(5000.0, 3000.0)];
        let joined = [
            wall(1, &along_body, &along, 200.0),
            wall(2, &corner_body, &corner, 200.0),
        ];
        assert!(pairs(&joined, 1.0).is_empty());
        let crossing_body = block([2400.0, -1000.0, 0.0], [200.0, 2200.0, 2700.0]);
        let crossing = [p(2500.0, -1000.0), p(2500.0, 1200.0)];
        let crossed = [
            wall(1, &along_body, &along, 200.0),
            wall(2, &crossing_body, &crossing, 200.0),
        ];
        assert_eq!(pairs(&crossed, 1.0), vec![(1, 2)]);
    }
}
