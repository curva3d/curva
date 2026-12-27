//! `Opening` (VisualARQ's opening, in its plainest form): a rectangular hole in a wall, with no door
//! or window in it, placed as `Window` places one (`Width`, `Height` and `Sill`). Its mode
//! `FromCurves` instead makes holes in slabs from the closed curves picked in them. The curves stay
//! in the model. A curve that is open, that crosses a slab's edge or another hole, or that lies in
//! no slab is skipped, and the count with the reasons is reported. Every change of one run is one
//! undo step: the changed slabs are replaced together. Only slabs host curve openings for now;
//! `host_of` finds the slab a curve lies in, so walls and roofs can be added beside it later.

use super::window::host;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::doors::DoorSize;
use curva_architecture::kinds::{self, OPENING_NICHE};
use curva_architecture::library_versions;
use curva_architecture::slabs::{self, SLAB_TYPE};
use curva_document::Shape;
use curva_architecture::builder::door_preview;
use curva_document::opo::{BOUNDARY, Host, OpoObject};
use curva_kernel::Point;
use std::collections::BTreeMap;

const WIDTH: &str = "Width";
const HEIGHT: &str = "Height";
const SILL: &str = "Sill";
/// Where the point it is placed at lies across the opening: its left edge, its centre or its right edge.
const HORIZONTAL: &str = "Horizontal";
/// The mode that makes holes from the curves picked in slabs.
const FROM_CURVES: &str = "FromCurves";

/// The default opening size, in millimetres.
/// The size an opening starts with, in millimetres (width, height, sill), as tried in VisualARQ 3.2.
const TYPE_SIZE: [f64; 3] = [900.0, 1000.0, 0.0];

/// The recipe.
#[derive(Default)]
pub struct Opening;

impl Recipe for Opening {
    const NAME: &'static str = "opening";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(WIDTH, TYPE_SIZE[0], false),
        OptionDef::distance(HEIGHT, TYPE_SIZE[1], false),
        OptionDef::distance(SILL, TYPE_SIZE[2], true),
        OptionDef::name(HORIZONTAL, "Centre"),
        OptionDef::mode(FROM_CURVES),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let names: &[&str] = match option {
            HORIZONTAL => &["Left", "Centre", "Right"],
            _ => return None,
        };
        Some(names.iter().map(|&name| name.to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(FROM_CURVES) {
            return vec![StepDef::objects("prompt.openingfromcurves.curves").curves()];
        }
        vec![StepDef::point_or_number("prompt.window.place").offering(&[WIDTH, HEIGHT, SILL, HORIZONTAL])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(FROM_CURVES) {
            return curve_holes(cx);
        }
        let unit = cx.doc.state().unit.millimetres();
        let size = DoorSize {
            width: Some(cx.number(WIDTH) * unit),
            height: Some(cx.number(HEIGHT) * unit),
            opo_type: Some(OPENING_NICHE.to_owned()),
            version: Some(library_versions::CURRENT.to_owned()),
            ..DoorSize::default()
        };
        let Some(host) = host(cx, &size, cx.values.first()) else {
            return if cx.previewing || cx.values.is_empty() {
                Ok(Made::default())
            } else {
                Err(Message::new("error.door.no_wall"))
            };
        };
        let host = aligned(host, &cx.name(HORIZONTAL), cx.number(WIDTH));
        if cx.previewing {
            let add = door_preview(cx.doc, host.wall, host, size)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        let base = cx
            .doc
            .opo_object(host.wall)
            .and_then(|wall| wall.values.get("base_offset"))
            .and_then(|value| value.as_f64())
            .map_or(0.0, |metres| metres * 1000.0);
        let stored = kinds::stored_sill(cx.number(SILL) * unit, base)
            .map_err(|_| Message::new("error.opening.sill_below_base"))?;
        let mut opening = OpoObject::new(OPENING_NICHE).hosted(host);
        opening.values = kinds::niche_values(cx.number(WIDTH) * unit, cx.number(HEIGHT) * unit, stored);
        Ok(Made {
            add: vec![Shape::Opo(opening)],
            message: Some(Message::new("done.window")),
            ..Made::default()
        })
    }
}

/// Moves a host so that the point it was placed at is the opening's left edge (seen along the wall),
/// its centre or its right edge. `width` is the opening's width in the model's unit.
/// The distance along the wall that the point at `distance` moves to for a `alignment` of its
/// opening: its left edge, centre or right edge. `width` is the opening's width in the model's unit.
pub(crate) fn aligned_distance(distance: f64, alignment: &str, width: f64) -> f64 {
    let half = width / 2.0;
    distance
        + match alignment {
            "Left" => half,
            "Right" => -half,
            _ => 0.0,
        }
}

fn aligned(host: Host, alignment: &str, width: f64) -> Host {
    Host {
        distance: aligned_distance(host.distance, alignment, width),
        ..host
    }
}

/// The holes made from the picked closed curves, one run's worth.
fn curve_holes(cx: &Context<'_>) -> Result<Made, Message> {
    // The slabs changed so far in this run, each with the holes it now has.
    let mut changed: BTreeMap<u64, OpoObject> = BTreeMap::new();
    let mut made = 0usize;
    let mut skipped: Vec<String> = Vec::new();
    for &id in objects(cx, 0) {
        let Some(curve) = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
        else {
            skipped.push(format!("{id}: not a curve"));
            continue;
        };
        let ring = match (curve.control_points(), curve.is_closed()) {
            (Ok(points), Ok(true)) => without_repeat(points),
            _ => {
                skipped.push(format!("{id}: open or not a polyline"));
                continue;
            }
        };
        if ring.len() < 3 {
            skipped.push(format!("{id}: fewer than three points"));
            continue;
        }
        let Some(slab) = host_of(cx, &ring, &changed) else {
            skipped.push(format!("{id}: lies in no slab"));
            continue;
        };
        let mut next = changed
            .get(&slab)
            .cloned()
            .or_else(|| cx.doc.opo_object(slab).cloned())
            .unwrap_or_else(|| OpoObject::new(SLAB_TYPE));
        let outline = next.inputs.get(BOUNDARY).cloned().unwrap_or_default();
        if let Err(reason) = fits(&outline, &ring) {
            skipped.push(format!("{id}: {reason}"));
            continue;
        }
        let holes = existing_holes(&next);
        if holes.iter().any(|hole| overlaps(hole, &ring)) {
            skipped.push(format!("{id}: overlaps another hole"));
            continue;
        }
        next.inputs.insert(slabs::hole(holes.len()), ring);
        changed.insert(slab, next);
        made += 1;
    }
    if made == 0 && skipped.is_empty() {
        return Ok(Made::default());
    }
    let replace = changed
        .into_iter()
        .map(|(slab, opo)| (slab, Shape::Opo(opo)))
        .collect();
    Ok(Made {
        replace,
        message: Some(Message::with(
            "done.openingfromcurves",
            vec![made.to_string(), skipped.len().to_string(), skipped.join("; ")],
        )),
        ..Made::default()
    })
}

/// The points of a closed polyline without its repeated last point.
fn without_repeat(mut points: Vec<Point>) -> Vec<Point> {
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    points
}

/// The slab a closed ring lies in, counting the holes made earlier in this run: the first slab whose
/// outline holds the ring's first point.
fn host_of(cx: &Context<'_>, ring: &[Point], changed: &BTreeMap<u64, OpoObject>) -> Option<u64> {
    let first = xy(ring[0]);
    cx.doc
        .state()
        .objects
        .iter()
        .map(|o| o.id)
        .find(|&id| {
            let object = changed.get(&id).or_else(|| cx.doc.opo_object(id));
            object.is_some_and(|object| {
                object.opo_type == SLAB_TYPE
                    && object
                        .inputs
                        .get(BOUNDARY)
                        .is_some_and(|outline| inside(outline, first))
            })
        })
}

/// The holes a slab has, in order.
fn existing_holes(object: &OpoObject) -> Vec<Vec<Point>> {
    (0..)
        .map_while(|n| object.inputs.get(&slabs::hole(n)).cloned())
        .collect()
}

/// Whether a ring can be a hole in this outline: all its points inside, and no edge crossing it.
fn fits(outline: &[Point], ring: &[Point]) -> Result<(), &'static str> {
    if outline.len() < 3 {
        return Err("the slab has no outline");
    }
    if ring.iter().any(|&p| !inside(outline, xy(p))) || crosses(outline, ring) {
        return Err("crosses the slab edge");
    }
    Ok(())
}

/// Whether two rings overlap: an edge crosses, or one lies inside the other.
fn overlaps(a: &[Point], b: &[Point]) -> bool {
    crosses(a, b) || inside(a, xy(b[0])) || inside(b, xy(a[0]))
}

fn xy(p: Point) -> [f64; 2] {
    [p[0], p[1]]
}

/// Whether a point lies inside a closed ring in plan (even–odd rule).
fn inside(ring: &[Point], p: [f64; 2]) -> bool {
    let mut inside = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (a, b) = (xy(ring[i]), xy(ring[j]));
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Whether any edge of ring `a` properly crosses any edge of ring `b`, in plan.
fn crosses(a: &[Point], b: &[Point]) -> bool {
    let edges = |ring: &[Point]| -> Vec<([f64; 2], [f64; 2])> {
        (0..ring.len())
            .map(|i| (xy(ring[i]), xy(ring[(i + 1) % ring.len()])))
            .collect()
    };
    let (ea, eb) = (edges(a), edges(b));
    ea.iter().any(|&(p1, p2)| {
        eb.iter()
            .any(|&(q1, q2)| segments_cross(p1, p2, q1, q2))
    })
}

fn segments_cross(p1: [f64; 2], p2: [f64; 2], q1: [f64; 2], q2: [f64; 2]) -> bool {
    let side = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let d1 = side(q1, q2, p1);
    let d2 = side(q1, q2, p2);
    let d3 = side(p1, p2, q1);
    let d4 = side(p1, p2, q2);
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(lo: f64, hi: f64) -> Vec<Point> {
        vec![
            [lo, lo, 0.0],
            [hi, lo, 0.0],
            [hi, hi, 0.0],
            [lo, hi, 0.0],
        ]
    }

    #[test]
    fn an_opening_aligned_left_or_right_starts_or_ends_at_its_point() {
        let host = Host::new(1, 2000.0);
        assert_eq!(aligned(host, "Left", 900.0).distance, 2450.0);
        assert_eq!(aligned(host, "Centre", 900.0).distance, 2000.0);
        assert_eq!(aligned(host, "Right", 900.0).distance, 1550.0);
    }

    #[test]
    fn a_ring_inside_the_outline_fits_and_one_across_the_edge_does_not() {
        let outline = square(0.0, 10.0);
        assert!(fits(&outline, &square(2.0, 4.0)).is_ok());
        assert_eq!(
            fits(&outline, &square(8.0, 12.0)),
            Err("crosses the slab edge")
        );
        assert_eq!(
            fits(&outline, &square(20.0, 30.0)),
            Err("crosses the slab edge")
        );
    }

    #[test]
    fn a_hole_inside_another_or_crossing_it_overlaps() {
        let a = square(0.0, 4.0);
        assert!(overlaps(&a, &square(1.0, 2.0)));
        assert!(overlaps(&a, &square(3.0, 6.0)));
        assert!(!overlaps(&a, &square(5.0, 7.0)));
    }

    #[test]
    fn a_repeated_last_point_is_dropped() {
        let mut closed = square(0.0, 1.0);
        closed.push(closed[0]);
        assert_eq!(without_repeat(closed), square(0.0, 1.0));
    }
}

#[cfg(test)]
mod doc_tests {
    use super::FROM_CURVES;
    use crate::Processor;
    use crate::commands::run;
    use curva_architecture::slabs::hole;
    use curva_document::Document;

    fn last(doc: &Document) -> u64 {
        doc.state().objects.last().expect("an object").id
    }

    /// Two slabs, each made from its outline, with a curve in it to make a hole from.
    fn two_slabs() -> (Document, [u64; 2], [u64; 2]) {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        let mut slabs = [0; 2];
        let mut curves = [0; 2];
        for (i, origin) in [0.0, 10000.0].into_iter().enumerate() {
            run(&mut doc, &["rectangle", &format!("{origin},0"), &format!("{},4000", origin + 6000.0)]);
            let outline = last(&doc);
            run(&mut doc, &["rectangle", &format!("{},1000", origin + 1000.0), &format!("{},2000", origin + 2000.0)]);
            curves[i] = last(&doc);
            processor.submit(&mut doc, "slab");
            processor.submit(&mut doc, "curves");
            doc.select(&[outline]);
            processor.submit(&mut doc, "");
            slabs[i] = last(&doc);
        }
        (doc, slabs, curves)
    }

    fn holes_of(doc: &Document, slab: u64) -> usize {
        doc.opo_object(slab)
            .map_or(0, |o| (0..).map_while(|n| o.inputs.get(&hole(n)).map(|_| n)).count())
    }

    #[test]
    fn one_run_over_two_slabs_is_one_undo_step() {
        let (mut doc, slabs, curves) = two_slabs();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "opening");
        processor.submit(&mut doc, FROM_CURVES);
        doc.select(&curves);
        processor.submit(&mut doc, "");
        assert_eq!(holes_of(&doc, slabs[0]), 1, "the first slab has its hole");
        assert_eq!(holes_of(&doc, slabs[1]), 1, "the second slab has its hole");
        assert!(doc.undo(), "one undo step");
        assert_eq!(holes_of(&doc, slabs[0]), 0, "the first slab is back");
        assert_eq!(holes_of(&doc, slabs[1]), 0, "the second slab is back");
    }

    #[test]
    fn a_hole_follows_its_slab_when_the_slab_moves() {
        let (mut doc, slabs, curves) = two_slabs();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "opening");
        processor.submit(&mut doc, FROM_CURVES);
        doc.select(&curves);
        processor.submit(&mut doc, "");
        let before = doc.opo_object(slabs[0]).expect("slab").inputs[&hole(0)][0];
        doc.translate(&[slabs[0]], [1000.0, 0.0, 0.0]);
        let after = doc.opo_object(slabs[0]).expect("slab").inputs[&hole(0)][0];
        assert!((after[0] - before[0] - 1000.0).abs() < 1e-6, "the hole moved with its slab");
    }
}

#[cfg(test)]
mod placed_tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn a_placed_opening_keeps_its_width_and_sill_in_its_values() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        run(&mut doc, &["opening", "2000,300"]);
        let opening = doc
            .state()
            .objects
            .iter()
            .filter(|o| doc.opo_object(o.id).is_some_and(|opo| opo.opo_type == curva_architecture::kinds::OPENING_NICHE))
            .last()
            .and_then(|o| doc.opo_object(o.id))
            .expect("an opening in the wall");
        assert_eq!(opening.values["width"], 0.9, "the default width");
        assert_eq!(opening.values["sill_height"], 0.0, "the default sill");
    }
}

#[cfg(test)]
mod sill_tests {
    use crate::commands::run;
    use curva_architecture::kinds::OPENING_NICHE;
    use curva_document::{Document, Unit};

    fn sill_of_the_opening(doc: &Document) -> f64 {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|opo| opo.opo_type == OPENING_NICHE)
            .last()
            .and_then(|opo| opo.values["sill_height"].as_f64())
            .expect("an opening with a sill")
    }

    #[test]
    fn a_sill_of_900_mm_set_through_the_option_is_kept_in_millimetres() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        run(&mut doc, &["opening", "sill", "900", "2000,300"]);
        assert!((sill_of_the_opening(&doc) - 0.9).abs() < 1e-9);
    }

    #[test]
    fn a_sill_of_0_9_m_set_through_the_option_is_kept_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        run(&mut doc, &["wall", "0,0", "5,0", ""]);
        run(&mut doc, &["opening", "sill", "0.9", "2,0.3"]);
        assert!((sill_of_the_opening(&doc) - 0.9).abs() < 1e-9);
    }
}
