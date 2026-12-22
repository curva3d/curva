//! The plan data of an OPO object's built copy as a detail prints it (#987). On a plan (a detail
//! cut by level planes only) the copy's solids print as its plan says, and the plan prints its own
//! marks: each region in its material, a solid fill in its colour or a hatch of lines at the
//! sheet's scale, and the lines it adds (a jamb, a swing, the outline of each region), each once.
//! Plan data is read at medium detail, the only level the builder makes yet.

use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::blocks::shape_placed;
use curva_document::clipping::PlaneCut;
use curva_document::drawing::Mark;
use curva_document::hatch::pattern_pieces;
use curva_document::plan::{
    HatchDef, HatchSpec, Level, LineFamily, PlanData, PlanHatch, ScaleMode, shown_on_plan,
};
use curva_document::shape_store::{Box2, Footprint, ShapeKeeper, Viewpoint};
use curva_document::{Object, Shape, State};
use curva_kernel::{Curve, Point};
use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;

use super::{Placing, PrintColour, Style};
use crate::page_hatch::{OpoHatch, OpoLine, OpoScale, colour_of, pattern_of, sheet_scale};

/// A plane's kept side is level when its first two components are within this of zero.
const LEVEL_TOLERANCE: f64 = 1e-9;

/// What a plan at medium detail does with a part of a category (OPO proposal 0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// Drawn from the part's solid: its cut prints, and the solid hides what is behind it.
    Show,
    /// Left out of the plan: the solid neither prints nor hides what is behind it.
    Hide,
    /// Left out of the solid's cut, and drawn in its place by the copy's own overlay (a door leaf
    /// drawn open). Shown when the copy has no overlay to draw.
    Symbol,
}

/// The default table of OPO proposal 0005 (`proposals/0005-lod-part-categories.md`, the second
/// table), plan column at medium detail. Membrane, trim, lintel and hardware are hidden; leaf and
/// sash are symbols. Every other category is shown, and so is one the table does not name.
#[must_use]
pub fn medium_plan(category: &str) -> Shown {
    match category {
        "membrane" | "trim" | "lintel" | "hardware" => Shown::Hide,
        "leaf" | "sash" => Shown::Symbol,
        _ => Shown::Show,
    }
}

/// A copy's plan at medium detail, placed where the copy's shapes are: the plan and the shapes are
/// both in the copy's own frame, and the instance that draws the copy places them alike.
#[derive(Clone, Debug)]
pub struct Placed {
    /// The plan's own lines, each once: its curves.
    pub lines: Vec<Curve>,
    /// The outlines of its regions, each once, with the parts that lie inside another region of their
    /// material left out (so joined regions read as one area, with no line through their joint).
    /// Drawn as cut outlines, heavier than `lines`.
    pub cut_outlines: Vec<Curve>,
    /// Its hatched regions, with their outlines placed.
    pub regions: Vec<PlanHatch>,
    /// Its text, placed; each one's height is its height on paper, in millimetres.
    pub texts: Vec<Text>,
}

/// The height a plan text takes in the model, in the model's units, so that it is `paper_mm` tall
/// on the sheet at a plan whose denominator is `denominator` (1 to `denominator`); `unit_mm` is
/// how many millimetres a model unit is.
#[must_use]
pub fn text_model_height(paper_mm: f64, denominator: f64, unit_mm: f64) -> f64 {
    paper_mm * denominator / unit_mm
}

/// The text as a plan at `denominator` draws it: the same text, its height in the model's units.
#[must_use]
pub fn text_at_scale(text: &Text, denominator: f64, unit_mm: f64) -> Text {
    Text {
        height: text_model_height(text.height, denominator, unit_mm),
        ..text.clone()
    }
}

/// Two 64-bit hashes of the same words, one from a different start, so that the halves differ. The
/// words are the bits of every coordinate and every style field, hashed directly: no text is built.
struct PlanHash(DefaultHasher, DefaultHasher);

impl PlanHash {
    fn new() -> Self {
        let mut second = DefaultHasher::new();
        second.write_u8(1);
        Self(DefaultHasher::new(), second)
    }

    fn word(&mut self, value: u64) {
        self.0.write_u64(value);
        self.1.write_u64(value);
    }

    fn number(&mut self, value: f64) {
        self.word(value.to_bits());
    }

    fn count(&mut self, value: usize) {
        self.word(value as u64);
    }

    fn text(&mut self, value: &str) {
        self.count(value.len());
        self.0.write(value.as_bytes());
        self.1.write(value.as_bytes());
    }

    fn point(&mut self, point: &Point) {
        for value in point {
            self.number(*value);
        }
    }

    fn points(&mut self, points: &[Point]) {
        self.count(points.len());
        for point in points {
            self.point(point);
        }
    }

    fn finish(&self) -> u128 {
        (u128::from(self.0.finish()) << 64) | u128::from(self.1.finish())
    }
}

/// Every word of a curve, by its kind: each variant is taken apart in full.
fn hash_curve(hash: &mut PlanHash, curve: &Curve) {
    match curve {
        Curve::Point { at } => {
            hash.word(0);
            hash.point(at);
        }
        Curve::Line { start, end } => {
            hash.word(1);
            hash.point(start);
            hash.point(end);
        }
        Curve::Polyline { points, closed } => {
            hash.word(2);
            hash.points(points);
            hash.word(u64::from(*closed));
        }
        Curve::Circle {
            centre,
            radius,
            x,
            y,
        } => {
            hash.word(3);
            hash.point(centre);
            hash.number(*radius);
            hash.point(x);
            hash.point(y);
        }
        Curve::Arc {
            centre,
            radius,
            x,
            y,
            sweep,
        } => {
            hash.word(4);
            hash.point(centre);
            hash.number(*radius);
            hash.point(x);
            hash.point(y);
            hash.number(*sweep);
        }
        Curve::Nurbs {
            degree,
            knots,
            points,
            weights,
        } => {
            hash.word(5);
            hash.count(*degree);
            hash.count(knots.len());
            for knot in knots {
                hash.number(*knot);
            }
            hash.points(points);
            hash.count(weights.len());
            for weight in weights {
                hash.number(*weight);
            }
        }
        Curve::Compound { segments } => {
            hash.word(6);
            hash.count(segments.len());
            for segment in segments {
                hash_curve(hash, segment);
            }
        }
        Curve::Interpolated { points, closed } => {
            hash.word(7);
            hash.points(points);
            hash.word(u64::from(*closed));
        }
    }
}

/// The hatch's line families or solid colour, and its scale mode, every word.
fn hash_spec(hash: &mut PlanHash, spec: &Option<HatchSpec>) {
    match spec {
        None => hash.word(0),
        Some(HatchSpec::Lines { scale, families }) => {
            hash.word(1);
            hash.word(match scale {
                ScaleMode::Paper => 0,
                ScaleMode::Model => 1,
            });
            hash.count(families.len());
            for family in families {
                let LineFamily {
                    angle,
                    origin,
                    offset,
                    dashes,
                } = family;
                hash.number(*angle);
                hash.number(origin[0]);
                hash.number(origin[1]);
                hash.number(offset[0]);
                hash.number(offset[1]);
                hash.count(dashes.len());
                for dash in dashes {
                    hash.number(*dash);
                }
            }
        }
        Some(HatchSpec::Solid { colour }) => {
            hash.word(2);
            hash.text(colour);
        }
    }
}

/// A 128-bit fingerprint of an object's plan parts, hashed directly from every coordinate and style
/// field, so a change to any of them changes it. Each struct is taken apart in full: a field added
/// later does not compile until it is hashed too.
fn fingerprint(part: &Option<Parts>) -> u128 {
    let mut hash = PlanHash::new();
    let Some(Parts {
        regions,
        samples,
        lines,
        texts,
    }) = part
    else {
        hash.word(0);
        return hash.finish();
    };
    hash.word(1);
    hash.count(regions.len());
    for region in regions {
        let PlanHatch {
            loops,
            layer,
            level,
            hatch,
        } = region;
        hash.count(loops.len());
        for outline in loops {
            hash_curve(&mut hash, outline);
        }
        hash.word(u64::from(*layer));
        hash.word(match level {
            Level::Low => 0,
            Level::Medium => 1,
            Level::High => 2,
        });
        let HatchDef { material, spec } = hatch;
        hash.text(material);
        hash_spec(&mut hash, spec);
    }
    hash.count(samples.len());
    for loops in samples {
        hash.count(loops.len());
        for sample in loops {
            match sample {
                None => hash.word(0),
                Some(points) => {
                    hash.word(1);
                    hash.points(points);
                }
            }
        }
    }
    hash.count(lines.len());
    for line in lines {
        hash_curve(&mut hash, line);
    }
    hash.count(texts.len());
    for text in texts {
        let Text {
            content,
            origin,
            x,
            y,
            height,
            font,
            align,
            style,
        } = text;
        hash.text(content);
        hash.point(origin);
        hash.point(x);
        hash.point(y);
        hash.number(*height);
        match font {
            None => hash.word(0),
            Some(name) => {
                hash.word(1);
                hash.text(name);
            }
        }
        hash.word(match align {
            TextAlign::Left => 0,
            TextAlign::Centre => 1,
            TextAlign::Right => 2,
        });
        hash.word(*style);
    }
    hash.finish()
}

/// The box of an object's sampled plan points in the sheet's plane, or a point at the origin when it
/// has none. The store uses it to find the objects that can meet this one.
fn plan_box(parts: Option<&Parts>) -> Box2 {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    if let Some(parts) = parts {
        for point in parts.samples.iter().flatten().flatten().flatten() {
            for (axis, value) in point[..2].iter().enumerate() {
                lo[axis] = lo[axis].min(*value);
                hi[axis] = hi[axis].max(*value);
            }
        }
    }
    if lo[0] > hi[0] {
        return [[0.0; 2]; 2];
    }
    [lo, hi]
}

// How many objects the kept sheet made again, counted by the tests.
#[cfg(test)]
thread_local! {
    static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// How many edges the point tests looked at, counted by the tests.
#[cfg(test)]
thread_local! {
    static EDGES_LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// The stale object ids of the last kept sheet, and (now none) the made ones, counted by the tests.
#[cfg(test)]
thread_local! {
    static STALE_LOG: std::cell::RefCell<(Vec<u64>, Vec<u64>)> = const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
}

// The phases of the kept sheet being timed, when recording; see `record_phases`.
thread_local! {
    static PHASES: std::cell::RefCell<Option<Vec<(&'static str, f64)>>> = const { std::cell::RefCell::new(None) };
}

/// The sampled outlines of an object's placed regions, as `parts_of` makes them.
type Samples = Vec<Vec<Option<Vec<Point>>>>;

// The sampled outlines, by `sample_key`. Sampling reads only the object's placed loops, so a kept
// sheet samples an object again only when its loops change, whichever keeper asks for it.
thread_local! {
    static SAMPLES: std::cell::RefCell<std::collections::HashMap<u128, Samples>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The key of an object's sampled outlines: its id and every loop of its placed regions.
fn sample_key(id: u64, regions: &[PlanHatch]) -> u128 {
    let mut hash = PlanHash::new();
    hash.word(id);
    hash.count(regions.len());
    for region in regions {
        hash.count(region.loops.len());
        for curve in &region.loops {
            hash_curve(&mut hash, curve);
        }
    }
    hash.finish()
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
    let prints: Vec<u128> = parts.iter().map(fingerprint).collect();
    phase("fingerprint (ms)", &mut clock);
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
        // Only the stale objects are made again. Every object's parts are built already, and they
        // give the edges the joints are looked up in, so a neighbour that is not stale is only read.
        // A neighbour whose result could change is stale itself, through its revisions.
        let compared = compared_of(&parts, compare);
        let (offsets, sheet_edges) = sheet_index(&parts, &compared);
        let made: Vec<Option<Placed>> = stale
            .iter()
            .map(|&i| {
                parts[i]
                    .as_ref()
                    .map(|part| placed_of(part, offsets[i], &sheet_edges))
            })
            .collect();
        let sheet_ms = phase("sheet run (ms)", &mut clock);
        record("objects made (count)", stale.len() as f64);
        record("per object (ms)", sheet_ms / stale.len() as f64);
        for (&i, placed) in stale.iter().zip(made) {
            keeper.put(view, objects[i].id, (prints[i], placed));
        }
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

/// The phase recorder: starts (`true`) or stops (`false`) recording the time of each phase of a
/// kept sheet, for timing runs. Off by default; a sheet made while it is off records nothing.
pub fn record_phases(on: bool) {
    PHASES.with(|phases| *phases.borrow_mut() = on.then(Vec::new));
}

/// The phases recorded since the last call, each with its time in milliseconds, in the order they ran.
pub fn take_phases() -> Vec<(&'static str, f64)> {
    PHASES.with(|phases| {
        phases
            .borrow_mut()
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    })
}

/// Records the time since `clock` as the phase `name`, when recording, and restarts `clock`.
fn phase(name: &'static str, clock: &mut std::time::Instant) -> f64 {
    let now = std::time::Instant::now();
    let ms = now.duration_since(*clock).as_secs_f64() * 1000.0;
    record(name, ms);
    *clock = now;
    ms
}

/// Records `value` as `name`, when recording.
fn record(name: &'static str, value: f64) {
    PHASES.with(|phases| {
        if let Some(list) = phases.borrow_mut().as_mut() {
            list.push((name, value));
        }
    });
}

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
struct Parts {
    regions: Vec<PlanHatch>,
    /// Each region's loops, sampled; `None` where a loop could not be sampled.
    samples: Vec<Vec<Option<Vec<Point>>>>,
    lines: Vec<Curve>,
    texts: Vec<Text>,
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

fn parts_of(state: &State, object: &Object, shown: Option<u64>, cached: bool) -> Option<Parts> {
    let plan = of(state, object)?;
    let instance = object.shape.as_instance()?;
    let medium = plan.at(Level::Medium).ok()?;
    // What the object shows on the shown level: its own plan, or the set seen from above on the
    // level above it, or nothing. A stair's cut-through hatches show only on its own level.
    let object_level = level_of(object);
    let set = shown_on_plan(plan, object_level, shown, &state.levels);
    let own_only = !plan.from_above.is_empty()
        && shown.is_some()
        && object_level.is_some()
        && shown != object_level;
    let hatches: Vec<PlanHatch> = if own_only {
        Vec::new()
    } else {
        medium.hatches.iter().map(|h| (*h).clone()).collect()
    };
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
    let sampling = std::time::Instant::now();
    let key = sample_key(object.id, &regions);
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
    let mut lines: Vec<Curve> = Vec::new();
    for curve in set
        .curves
        .iter()
        .filter(|line| line.level == Level::Medium)
        .map(|line| &line.curve)
        .filter_map(place)
    {
        push_line(&mut lines, curve);
    }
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
        texts,
    })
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
    let parts: Vec<Option<Parts>> = objects
        .iter()
        .map(|object| parts_of(state, object, shown, false))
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
                cut_outlines,
                regions: part.regions,
                texts: part.texts,
            })
        })
        .collect()
}

/// Every region of the sheet, numbered across the objects, with the edges of its loops: the index
/// the joints are looked up in, and the first region number of each object. An object whose
/// regions are not compared adds none of its edges.
fn sheet_index(parts: &[Option<Parts>], compared: &[bool]) -> (Vec<usize>, EdgeIndex) {
    let mut edges: Vec<OutlineEdge> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    let mut next = 0;
    for (part, &compare_it) in parts.iter().zip(compared) {
        offsets.push(next);
        let Some(part) = part else {
            continue;
        };
        if !compare_it {
            next += part.regions.len();
            continue;
        }
        for (index, (region, samples)) in part.regions.iter().zip(&part.samples).enumerate() {
            for points in samples.iter().flatten() {
                for (a, b) in edges_of(points) {
                    edges.push(OutlineEdge {
                        region: next + index,
                        material: region.hatch.material.clone(),
                        a,
                        b,
                    });
                }
            }
        }
        next += part.regions.len();
    }
    (offsets, EdgeIndex::new(edges))
}

/// The outlines of one object's regions with the joints with the sheet's other regions left out:
/// each region's loop, or the runs of it that lie outside the others of its material.
fn cut_outlines_of(part: &Parts, offset: usize, sheet_edges: &EdgeIndex) -> Vec<Curve> {
    let mut cut_outlines: Vec<Curve> = Vec::new();
    for (index, (region, samples)) in part.regions.iter().zip(&part.samples).enumerate() {
        for (outline, points) in region.loops.iter().zip(samples) {
            let searching = std::time::Instant::now();
            let runs = points.as_ref().and_then(|points| {
                open_runs(points, offset + index, &region.hatch.material, sheet_edges)
            });
            add(
                "joint search (ms)",
                searching.elapsed().as_secs_f64() * 1000.0,
            );
            match runs {
                None => push_line(&mut cut_outlines, outline.clone()),
                Some(runs) => {
                    for run in runs {
                        if let Ok(curve) = Curve::polyline(run, false) {
                            push_line(&mut cut_outlines, curve);
                        }
                    }
                }
            }
        }
    }
    cut_outlines
}

/// Adds `curve` to `lines` unless it is there already.
fn push_line(lines: &mut Vec<Curve>, curve: Curve) {
    if !lines.contains(&curve) {
        lines.push(curve);
    }
}

/// Two edges count as one line when their ends are within this distance, in metres, of it.
const COLLINEAR_TOLERANCE: f64 = 1.0e-6;

/// The edges of a closed loop of points, each as its two ends; a zero-length edge is left out.
fn edges_of(points: &[Point]) -> Vec<(Point, Point)> {
    let mut edges = Vec::new();
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        if a != b {
            edges.push((a, b));
        }
    }
    edges
}

fn sub(p: Point, q: Point) -> Point {
    [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
}

fn dot(u: Point, v: Point) -> f64 {
    u[0] * v[0] + u[1] * v[1] + u[2] * v[2]
}

fn cross(u: Point, v: Point) -> Point {
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

/// One edge of a region's outline, with the region it belongs to and that region's material.
struct OutlineEdge {
    region: usize,
    material: String,
    a: Point,
    b: Point,
}

/// The side of a grid cell, in model units, that the sheet's outline edges are binned by.
const CELL_SIZE: f64 = 500.0;

fn cell_of(v: f64) -> i64 {
    (v / CELL_SIZE).floor() as i64
}

/// The sheet's outline edges, binned in a grid, so that the edges near a box are found without
/// comparing every edge with every other.
pub(super) struct EdgeIndex {
    edges: Vec<OutlineEdge>,
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
    /// The edges of each region, by region number, so a point is tested against one region's edges.
    by_region: Vec<Vec<usize>>,
    /// Each region's box, from its lowest corner to its highest; `None` for a region with no edges.
    boxes: Vec<Option<([f64; 2], [f64; 2])>>,
}

impl EdgeIndex {
    fn new(edges: Vec<OutlineEdge>) -> Self {
        let mut cells: std::collections::HashMap<(i64, i64), Vec<usize>> =
            std::collections::HashMap::new();
        let regions = edges.iter().map(|edge| edge.region + 1).max().unwrap_or(0);
        let mut by_region: Vec<Vec<usize>> = vec![Vec::new(); regions];
        let mut boxes: Vec<Option<([f64; 2], [f64; 2])>> = vec![None; regions];
        for (index, edge) in edges.iter().enumerate() {
            let (x0, x1) = (edge.a[0].min(edge.b[0]), edge.a[0].max(edge.b[0]));
            let (y0, y1) = (edge.a[1].min(edge.b[1]), edge.a[1].max(edge.b[1]));
            by_region[edge.region].push(index);
            boxes[edge.region] = Some(match boxes[edge.region] {
                None => ([x0, y0], [x1, y1]),
                Some((lo, hi)) => (
                    [lo[0].min(x0), lo[1].min(y0)],
                    [hi[0].max(x1), hi[1].max(y1)],
                ),
            });
            for cx in cell_of(x0)..=cell_of(x1) {
                for cy in cell_of(y0)..=cell_of(y1) {
                    cells.entry((cx, cy)).or_default().push(index);
                }
            }
        }
        Self {
            edges,
            cells,
            by_region,
            boxes,
        }
    }

    /// The indices of the edges that share a cell with the box from `lo` to `hi`, each once.
    fn near(&self, lo: [f64; 2], hi: [f64; 2]) -> Vec<usize> {
        let mut found = Vec::new();
        for cx in cell_of(lo[0])..=cell_of(hi[0]) {
            for cy in cell_of(lo[1])..=cell_of(hi[1]) {
                if let Some(list) = self.cells.get(&(cx, cy)) {
                    found.extend(list.iter().copied());
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// How far, in model units, the probe beside an outline's edge reaches to tell which side is inside.
const EDGE_PROBE: f64 = 1.0e-5;

/// The point at `t` along the edge `a`-`b`, from `a` at 0 to `b` at 1.
fn point_at(a: Point, b: Point, t: f64) -> Point {
    if t <= 0.0 {
        a
    } else if t >= 1.0 {
        b
    } else {
        [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
    }
}

/// Where `p` lies along the edge `a`-`b`, from 0 at `a` to 1 at `b`, when it is on that edge's line
/// and strictly between its ends.
fn param_on(a: Point, b: Point, p: Point) -> Option<f64> {
    let r = sub(b, a);
    let len2 = dot(r, r);
    if len2 <= 0.0 {
        return None;
    }
    let w = sub(p, a);
    let off = cross(w, r).iter().map(|c| c * c).sum::<f64>().sqrt() / len2.sqrt();
    let t = dot(w, r) / len2;
    (off <= COLLINEAR_TOLERANCE && t > 0.0 && t < 1.0).then_some(t)
}

/// Where the edge `a`-`b` crosses the edge `c`-`d` inside both, as its parameter along `a`-`b`.
fn crossing_param(a: Point, b: Point, c: Point, d: Point) -> Option<f64> {
    let r = sub(b, a);
    let s = sub(d, c);
    let denom = r[0] * s[1] - r[1] * s[0];
    if denom.abs() < 1.0e-12 {
        return None;
    }
    let qp = sub(c, a);
    let t = (qp[0] * s[1] - qp[1] * s[0]) / denom;
    let u = (qp[0] * r[1] - qp[1] * r[0]) / denom;
    (t > 0.0 && t < 1.0 && (0.0..=1.0).contains(&u)).then_some(t)
}

/// Whether the plan point `p` is inside `region`, counting the crossings of a ray to its right with
/// every loop of the region (so a hole is outside).
fn inside_region(p: Point, region: usize, edges: &EdgeIndex) -> bool {
    // A point below, above or to the right of the region's box has no crossing to its right.
    let Some(Some((lo, hi))) = edges.boxes.get(region) else {
        return false;
    };
    if p[1] < lo[1] || p[1] > hi[1] || p[0] >= hi[0] {
        return false;
    }
    let mut inside = false;
    for &index in &edges.by_region[region] {
        #[cfg(test)]
        EDGES_LOOKED.with(|looked| looked.set(looked.get() + 1));
        let edge = &edges.edges[index];
        let (a, b) = (edge.a, edge.b);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if x > p[0] {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether the piece of the edge `a`-`b` at `mid`, of `region`, has another region of its material
/// on its outside: then the piece is a line inside the joined area, and is left out.
fn inside_another(
    a: Point,
    b: Point,
    mid: Point,
    region: usize,
    other_regions: &[usize],
    edges: &EdgeIndex,
) -> bool {
    let d = sub(b, a);
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if len <= 0.0 {
        return false;
    }
    let step = |side: f64| {
        [
            mid[0] - side * d[1] / len * EDGE_PROBE,
            mid[1] + side * d[0] / len * EDGE_PROBE,
            mid[2],
        ]
    };
    let outside = if inside_region(step(1.0), region, edges) {
        step(-1.0)
    } else {
        step(1.0)
    };
    other_regions
        .iter()
        .any(|&other| inside_region(outside, other, edges))
}

/// The pieces of the edge `a`-`b` of `region`, in order along it, each as its start and end and
/// whether it lies inside another region of its material. The edge is cut where the other regions'
/// edges cross or end on it, so each piece is wholly inside or wholly outside.
fn split_edge(
    a: Point,
    b: Point,
    region: usize,
    others: &[&OutlineEdge],
    other_regions: &[usize],
    edges: &EdgeIndex,
) -> Vec<(Point, Point, bool)> {
    let mut ts = vec![0.0, 1.0];
    for other in others {
        ts.extend(crossing_param(a, b, other.a, other.b));
        for p in [other.a, other.b] {
            ts.extend(param_on(a, b, p));
        }
    }
    ts.sort_by(|x, y| x.total_cmp(y));
    ts.dedup_by(|x, y| (*x - *y).abs() < 1.0e-12);
    ts.windows(2)
        .filter(|w| w[0] < w[1])
        .map(|w| {
            let mid = point_at(a, b, (w[0] + w[1]) / 2.0);
            let inside = inside_another(a, b, mid, region, other_regions, edges);
            (point_at(a, b, w[0]), point_at(a, b, w[1]), inside)
        })
        .collect()
}

/// The runs of a region's outline that lie outside every other region of its material. `None` when
/// no part of the outline lies inside one: it is then drawn whole.
fn open_runs(
    points: &[Point],
    region: usize,
    material: &str,
    edges: &EdgeIndex,
) -> Option<Vec<Vec<Point>>> {
    // Only the edges near this outline can meet it, so only those are compared with it.
    let lo = [
        points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
        points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
    ];
    let hi = [
        points
            .iter()
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max),
        points
            .iter()
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max),
    ];
    let others: Vec<&OutlineEdge> = edges
        .near(lo, hi)
        .into_iter()
        .map(|index| &edges.edges[index])
        .filter(|edge| edge.region != region && edge.material == material)
        .collect();
    let mut other_regions: Vec<usize> = others.iter().map(|edge| edge.region).collect();
    other_regions.sort_unstable();
    other_regions.dedup();
    let mut any_inside = false;
    let mut runs: Vec<Vec<Point>> = Vec::new();
    for (a, b) in edges_of(points) {
        for (from, to, inside) in split_edge(a, b, region, &others, &other_regions, edges) {
            if inside {
                any_inside = true;
                continue;
            }
            let continues = runs.last().and_then(|run| run.last()) == Some(&from);
            if continues {
                if let Some(run) = runs.last_mut() {
                    run.push(to);
                }
            } else {
                runs.push(vec![from, to]);
            }
        }
    }
    any_inside.then_some(runs)
}

/// The plan data of an object's built copy, if it has any.
fn of<'a>(state: &'a State, object: &Object) -> Option<&'a PlanData> {
    let definition = object.shape.as_instance()?.definition;
    state
        .blocks
        .iter()
        .find(|block| block.id == definition)?
        .plan
        .as_ref()
}

/// Whether every plane that cuts a detail is level, so that the detail is a plan and its regions
/// lie on the cut. A detail with no plane is not a plan.
#[must_use]
pub fn is_plan(cuts: &[PlaneCut]) -> bool {
    !cuts.is_empty()
        && cuts
            .iter()
            .all(|cut| cut.keep[0].abs() < LEVEL_TOLERANCE && cut.keep[1].abs() < LEVEL_TOLERANCE)
}

/// How a medium-detail plan treats the solids of an object's built copy, by their index among the
/// copy's shapes.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SolidPlan {
    /// The solids whose cut prints: their part is shown.
    pub drawn: Vec<usize>,
    /// The solids the plan leaves out: hidden parts, and symbols the copy draws in their place.
    /// They print nothing and hide nothing. A solid no part names is in neither list: it hides
    /// what is behind it and prints nothing (a door's frame, which its jambs draw; a wall's layers,
    /// which their regions draw).
    pub left_out: Vec<usize>,
}

/// The medium-detail solid plan of an object's built copy. `None` for an object with no plan at
/// that level, whose solids are cut as they are.
#[must_use]
pub fn solid_plan(state: &State, object: &Object) -> Option<SolidPlan> {
    let plan = of(state, object)?.at(Level::Medium).ok()?;
    if plan.hatches.is_empty() && plan.curves.is_empty() && plan.parts.is_empty() {
        return None;
    }
    // A symbol is left out only where the copy draws something in its place.
    let overlay = !plan.hatches.is_empty() || !plan.curves.is_empty();
    let mut solids = SolidPlan::default();
    for part in &plan.parts {
        match medium_plan(&part.category) {
            Shown::Show => solids.drawn.push(part.shape),
            Shown::Hide => solids.left_out.push(part.shape),
            Shown::Symbol if overlay => solids.left_out.push(part.shape),
            Shown::Symbol => solids.drawn.push(part.shape),
        }
    }
    Some(solids)
}

/// Adds the materials of a plan's regions that have no hatch definition to `names`, each once. Such
/// a region has no fill, only its outline (see `region_marks`), so the drawing names the material.
pub(super) fn unhatched(regions: &[PlanHatch], names: &mut Vec<String>) {
    for region in regions {
        let material = &region.hatch.material;
        if region.hatch.spec.is_none() && !region.loops.is_empty() && !names.contains(material) {
            names.push(material.clone());
        }
    }
}

/// Appends the marks of a plan's regions, at the detail's scale `denominator`: a solid fill in its
/// colour, or a hatch of lines in its pattern, starting at the model's origin. A region whose
/// material the object does not define has no fill, and its outline is still drawn as a line.
pub(super) fn region_marks(
    regions: &[PlanHatch],
    placing: &Placing<'_>,
    denominator: f64,
    colour_mode: PrintColour,
    style: &Style,
    source: u64,
    marks: &mut Vec<Mark>,
) {
    for region in regions {
        let rings: Vec<Vec<[f64; 2]>> = region
            .loops
            .iter()
            .filter_map(|outline| outline.sample().ok())
            .filter_map(|points| placing.outline(&points))
            .collect();
        if rings.is_empty() {
            continue;
        }
        match &region.hatch.spec {
            Some(HatchSpec::Solid { colour }) => {
                if let Some(fill) = colour_of(colour) {
                    marks.push(Mark::Fill {
                        contours: rings,
                        colour: colour_mode.ink(fill),
                        source: Some(source),
                    });
                }
            }
            Some(HatchSpec::Lines { scale, families }) => {
                let scale = opo_scale(*scale);
                let Some(factor) = sheet_scale(scale, denominator) else {
                    continue;
                };
                let Some(start) = (placing.project)([0.0; 3]) else {
                    continue;
                };
                let hatch = OpoHatch::Lines {
                    scale,
                    lines: families.iter().map(opo_line).collect(),
                };
                let pattern = pattern_of(&region.hatch.material, &hatch);
                for (from, to) in pattern_pieces(&pattern, &rings, factor, 0.0, start) {
                    marks.push(Mark::Line {
                        points: vec![from, to],
                        closed: false,
                        colour: style.colour,
                        width: super::paper_weights::HATCH_MM,
                        dashes: Vec::new(),
                        source: Some(source),
                    });
                }
            }
            None => {}
        }
    }
}

/// How an OPO hatch's sizes are read on a drawing, as the plan gives them.
fn opo_scale(scale: ScaleMode) -> OpoScale {
    match scale {
        ScaleMode::Paper => OpoScale::Paper,
        ScaleMode::Model => OpoScale::Model,
    }
}

/// One family of an OPO hatch: the plan gives its angle in radians, the hatch takes degrees.
fn opo_line(family: &LineFamily) -> OpoLine {
    OpoLine {
        angle: family.angle.to_degrees(),
        origin: family.origin,
        offset: family.offset,
        dashes: family.dashes.clone(),
    }
}

#[cfg(test)]
mod tests;

/// Whether each object's outline points take part in the sheet's joints, as `compare` says.
fn compared_of(parts: &[Option<Parts>], compare: &dyn Fn(&[Point]) -> bool) -> Vec<bool> {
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
fn placed_of(part: &Parts, offset: usize, sheet_edges: &EdgeIndex) -> Placed {
    Placed {
        lines: part.lines.clone(),
        cut_outlines: cut_outlines_of(part, offset, sheet_edges),
        regions: part.regions.clone(),
        texts: part.texts.clone(),
    }
}

/// Adds `value` to the phase `name`, when recording. A phase that happens once for each object is
/// summed over them, so the total for the sheet is one line.
fn add(name: &'static str, value: f64) {
    PHASES.with(|phases| {
        if let Some(list) = phases.borrow_mut().as_mut() {
            match list.iter_mut().find(|(known, _)| *known == name) {
                Some((_, total)) => *total += value,
                None => list.push((name, value)),
            }
        }
    });
}

#[cfg(test)]
mod joins {
    use super::*;

    fn square(x0: f64) -> Vec<Point> {
        vec![
            [x0, 0.0, 0.0],
            [x0 + 1.0, 0.0, 0.0],
            [x0 + 1.0, 1.0, 0.0],
            [x0, 1.0, 0.0],
        ]
    }

    fn edges(regions: &[(&str, Vec<Point>)]) -> EdgeIndex {
        let mut out = Vec::new();
        for (index, (material, points)) in regions.iter().enumerate() {
            for (a, b) in edges_of(points) {
                out.push(OutlineEdge {
                    region: index,
                    material: (*material).to_owned(),
                    a,
                    b,
                });
            }
        }
        EdgeIndex::new(out)
    }

    fn has_piece(runs: &[Vec<Point>], from: Point, to: Point) -> bool {
        runs.iter()
            .any(|run| run.windows(2).any(|w| w[0] == from && w[1] == to))
    }

    #[test]
    fn a_shared_edge_of_one_material_is_left_out_of_both_outlines() {
        let (a, b) = (square(0.0), square(1.0));
        let all = edges(&[("brick", a.clone()), ("brick", b.clone())]);
        // The right side of the first square, from (1,0) to (1,1), is the second square's left.
        let runs = open_runs(&a, 0, "brick", &all).expect("a shared edge");
        assert!(!has_piece(&runs, [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]));
        assert!(has_piece(&runs, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        let runs = open_runs(&b, 1, "brick", &all).expect("a shared edge");
        assert!(!has_piece(&runs, [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]));
    }

    #[test]
    fn a_short_wall_meeting_a_long_one_in_a_t_leaves_the_long_one_its_ends() {
        // A long wall from (0,0) to (4,1), and a short one standing on its top edge from x 1 to 3.
        let long = vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        let short = vec![
            [1.0, 1.0, 0.0],
            [3.0, 1.0, 0.0],
            [3.0, 2.0, 0.0],
            [1.0, 2.0, 0.0],
        ];
        let all = edges(&[("brick", long.clone()), ("brick", short.clone())]);
        let runs = open_runs(&long, 0, "brick", &all).expect("a shared part");
        // The part of the top edge under the short wall is gone; its two ends remain.
        assert!(!has_piece(&runs, [3.0, 1.0, 0.0], [1.0, 1.0, 0.0]));
        assert!(has_piece(&runs, [4.0, 1.0, 0.0], [3.0, 1.0, 0.0]));
        assert!(has_piece(&runs, [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]));
        // The short wall's bottom, all of it under the long wall's top, is gone.
        let runs = open_runs(&short, 1, "brick", &all).expect("a shared edge");
        assert!(!has_piece(&runs, [1.0, 1.0, 0.0], [3.0, 1.0, 0.0]));
    }

    #[test]
    fn a_mitred_corner_has_no_line_through_the_joined_square() {
        // A horizontal wall mitred at 45 degrees where it meets a vertical wall that covers the
        // corner square. The mitre runs inside the vertical wall, so it is no outline; the outside
        // edges stay.
        let across = vec![
            [0.0, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [4.9, 0.1, 0.0],
            [0.0, 0.1, 0.0],
        ];
        let up = vec![
            [4.9, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [5.1, 3.0, 0.0],
            [4.9, 3.0, 0.0],
        ];
        let all = edges(&[("brick", across.clone()), ("brick", up.clone())]);
        let runs = open_runs(&across, 0, "brick", &all).expect("a shared part");
        assert!(!has_piece(&runs, [5.1, -0.1, 0.0], [4.9, 0.1, 0.0]));
        assert!(has_piece(&runs, [4.9, 0.1, 0.0], [0.0, 0.1, 0.0]));
        // The bottom edge stays where it is outside the vertical wall.
        // Its end is where the vertical wall's edge meets it: 4.9 up to rounding, within the tolerance.
        let near = |p: Point, q: Point| (0..3).all(|i| (p[i] - q[i]).abs() < COLLINEAR_TOLERANCE);
        assert!(runs.iter().any(|run| {
            run.windows(2)
                .any(|w| near(w[0], [0.0, -0.1, 0.0]) && near(w[1], [4.9, -0.1, 0.0]))
        }));
        // The vertical wall's inner side, inside the horizontal one, is gone too.
        let runs = open_runs(&up, 1, "brick", &all).expect("a shared part");
        assert!(!has_piece(&runs, [4.9, 0.1, 0.0], [4.9, -0.1, 0.0]));
        assert!(has_piece(&runs, [5.1, 3.0, 0.0], [4.9, 3.0, 0.0]));
    }

    #[test]
    fn a_mitre_sampled_on_two_grids_is_left_out() {
        // Two plaster layers meet at the 45 degree mitre x + y = 5000 (in mm), from the inner corner
        // (4900, 100) to the outer one (4885, 115). Each samples that mitre on its own grid, as the
        // real outlines do: one walks from the inner corner, the other from the outer one.
        let steps = 37;
        let mitre_from_inner: Vec<Point> = (0..=steps)
            .map(|k| {
                let t = 15.0 * k as f64 / steps as f64;
                [4900.0 - t, 100.0 + t, 0.0]
            })
            .collect();
        let mitre_from_outer: Vec<Point> = (0..=steps)
            .map(|k| {
                let t = 15.0 * k as f64 / steps as f64;
                [4885.0 + t, 115.0 - t, 0.0]
            })
            .collect();
        let mut top = vec![[4800.0, 100.0, 0.0]];
        top.extend(mitre_from_inner.iter().copied());
        top.push([4885.0, 115.0, 0.0]);
        top.push([4800.0, 115.0, 0.0]);
        // The mitre from the outer corner runs to the inner one: the left wall's end.
        let mut left: Vec<Point> = mitre_from_outer.clone();
        left.push([4900.0, 160.0, 0.0]);
        left.push([4885.0, 160.0, 0.0]);
        let all = edges(&[("plaster", top.clone()), ("plaster", left.clone())]);
        let runs = open_runs(&top, 0, "plaster", &all).expect("a shared part");
        let mitre_kept = runs.iter().any(|run| {
            run.windows(2).any(|w| {
                let on_mitre = |p: Point| (p[0] + p[1] - 5000.0).abs() < 1.0e-6;
                on_mitre(w[0]) && on_mitre(w[1])
            })
        });
        assert!(!mitre_kept, "the mitre between the two plasters is drawn");
    }

    #[test]
    fn a_mitre_in_millimetres_between_two_plaster_layers_is_left_out() {
        // The real L's corner, in millimetres: the horizontal wall's top plaster ends in a 45 degree
        // mitre from (900, 100) to (885, 115), and the vertical wall's left plaster ends on it.
        let top = vec![
            [0.0, 100.0, 0.0],
            [900.0, 100.0, 0.0],
            [885.0, 115.0, 0.0],
            [0.0, 115.0, 0.0],
        ];
        let left = vec![
            [885.0, 115.0, 0.0],
            [900.0, 100.0, 0.0],
            [900.0, 160.0, 0.0],
            [885.0, 160.0, 0.0],
        ];
        let all = edges(&[("plaster", top.clone()), ("plaster", left.clone())]);
        let runs = open_runs(&top, 0, "plaster", &all).expect("a shared part");
        assert!(!has_piece(&runs, [885.0, 115.0, 0.0], [900.0, 100.0, 0.0]));
        assert!(!has_piece(&runs, [900.0, 100.0, 0.0], [885.0, 115.0, 0.0]));
    }

    #[test]
    fn an_l_of_two_materials_keeps_the_line_at_its_mitre() {
        // The same mitred corner, the vertical wall of another material: the mitre stays an outline,
        // since the joint is between materials.
        let across = vec![
            [0.0, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [4.9, 0.1, 0.0],
            [0.0, 0.1, 0.0],
        ];
        let up = vec![
            [4.9, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [5.1, 3.0, 0.0],
            [4.9, 3.0, 0.0],
        ];
        let all = edges(&[("brick", across.clone()), ("concrete", up.clone())]);
        assert!(open_runs(&across, 0, "brick", &all).is_none());
        assert!(open_runs(&up, 1, "concrete", &all).is_none());
    }

    #[test]
    fn two_plaster_loops_meeting_at_a_chamfer_lose_it_from_both() {
        let top = vec![
            [0.0, 100.0, 0.0],
            [900.0, 100.0, 0.0],
            [885.0, 115.0, 0.0],
            [0.0, 115.0, 0.0],
        ];
        let left = vec![
            [885.0, 115.0, 0.0],
            [900.0, 100.0, 0.0],
            [900.0, 160.0, 0.0],
            [885.0, 160.0, 0.0],
        ];
        let all = edges(&[("plaster", top.clone()), ("plaster", left.clone())]);
        let left_runs = open_runs(&left, 1, "plaster", &all).expect("a shared chamfer");
        let top_runs = open_runs(&top, 0, "plaster", &all).expect("a shared chamfer");
        assert!(
            !has_piece(&left_runs, [885.0, 115.0, 0.0], [900.0, 100.0, 0.0]),
            "left keeps the chamfer: {left_runs:?}"
        );
        assert!(
            !has_piece(&top_runs, [900.0, 100.0, 0.0], [885.0, 115.0, 0.0]),
            "top keeps the chamfer: {top_runs:?}"
        );
    }

    #[test]
    fn a_curved_wall_meeting_a_straight_one_loses_the_shared_stretch() {
        // A straight wall whose end side lies along a curved wall's side, which is sampled as many
        // short pieces: the shared stretch is left out of both, whatever the samples are.
        let straight = vec![
            [1000.0, 0.0, 0.0],
            [1000.0, 100.0, 0.0],
            [0.0, 100.0, 0.0],
            [0.0, 0.0, 0.0],
        ];
        let mut curved: Vec<Point> = (0..=20)
            .map(|i| [1000.0, 100.0 * i as f64 / 20.0, 0.0])
            .collect();
        curved.push([1100.0, 100.0, 0.0]);
        curved.push([1100.0, 0.0, 0.0]);
        let all = edges(&[("brick", straight.clone()), ("brick", curved.clone())]);
        let runs = open_runs(&straight, 0, "brick", &all).expect("a shared side");
        let on_shared_side = |runs: &[Vec<Point>]| {
            runs.iter().any(|run| {
                run.windows(2)
                    .any(|w| w[0][0] == 1000.0 && w[1][0] == 1000.0)
            })
        };
        assert!(!on_shared_side(&runs));
        assert!(has_piece(&runs, [1000.0, 100.0, 0.0], [0.0, 100.0, 0.0]));
        let runs = open_runs(&curved, 1, "brick", &all).expect("a shared side");
        assert!(!on_shared_side(&runs));
    }

    #[test]
    fn two_thousand_walls_are_joined_in_time() {
        // Two thousand separate walls on a grid: each is compared only with the walls near it.
        let mut walls: Vec<(&str, Vec<Point>)> = Vec::new();
        for i in 0..2000usize {
            let x = (i % 40) as f64 * 1000.0;
            let y = (i / 40) as f64 * 1000.0;
            walls.push((
                "brick",
                vec![
                    [x, y, 0.0],
                    [x + 900.0, y, 0.0],
                    [x + 900.0, y + 200.0, 0.0],
                    [x, y + 200.0, 0.0],
                ],
            ));
        }
        let start = std::time::Instant::now();
        let all = edges(&walls);
        let joined = walls
            .iter()
            .enumerate()
            .filter(|(i, (material, points))| open_runs(points, *i, material, &all).is_some())
            .count();
        let elapsed = start.elapsed();
        eprintln!("joins of 2000 walls: {elapsed:?}");
        assert_eq!(joined, 0);
        assert!(elapsed.as_secs() < 20, "took {elapsed:?}");
    }

    #[test]
    fn different_materials_keep_their_shared_edge() {
        let all = edges(&[("brick", square(0.0)), ("concrete", square(1.0))]);
        assert!(open_runs(&square(0.0), 0, "brick", &all).is_none());
        assert!(open_runs(&square(1.0), 1, "concrete", &all).is_none());
    }
}
