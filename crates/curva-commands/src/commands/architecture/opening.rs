//! `Opening` (VisualARQ's opening, in its plainest form): a rectangular hole in a wall, with no door
//! or window in it, placed as `Window` places one: `Width`, `Height` and `Sill`, and `Horizontal`
//! for where the point sits across it.

use super::window::host;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::doors::DoorSize;
use curva_architecture::kinds::{self, OPENING_NICHE};
use curva_architecture::slabs::{self, SLAB_TYPE};
use curva_document::Shape;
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

/// The size an opening starts with, in millimetres (width, height, sill).
const TYPE_SIZE: [f64; 3] = [900.0, 2100.0, 0.0];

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
        vec![StepDef::point_or_number("prompt.opening.place").offering(&[
            WIDTH,
            HEIGHT,
            SILL,
            HORIZONTAL,
            FROM_CURVES,
        ])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(FROM_CURVES) {
            return curve_holes(cx);
        }
        let unit = cx.doc.state().unit.millimetres();
        let size = DoorSize {
            width: Some(cx.number(WIDTH) * unit),
            height: Some(cx.number(HEIGHT) * unit),
            ..DoorSize::default()
        };
        let Some(host) = host(cx, &size) else {
            return if cx.previewing || cx.values.is_empty() {
                Ok(Made::default())
            } else {
                Err(Message::new("error.door.no_wall"))
            };
        };
        // A niche is a hole, drawn once it is placed: no preview.
        if cx.previewing {
            return Ok(Made::default());
        }
        let host = aligned(host, &cx.name(HORIZONTAL), cx.number(WIDTH));
        let base = cx
            .doc
            .opo_object(host.wall)
            .and_then(|wall| wall.values.get("base_offset"))
            .and_then(|value| value.as_f64())
            .map_or(0.0, |metres| metres * 1000.0);
        let stored = kinds::stored_sill(cx.number(SILL) * unit, base)
            .map_err(|_| Message::new("error.opening.sill_below_base"))?;
        let mut opening = OpoObject::new(OPENING_NICHE).hosted(host);
        opening.values =
            kinds::niche_values(cx.number(WIDTH) * unit, cx.number(HEIGHT) * unit, stored);
        Ok(Made {
            add: vec![Shape::Opo(opening)],
            message: Some(Message::new("done.opening")),
            ..Made::default()
        })
    }
}

/// The distance along the wall that the point at `distance` moves to for an `alignment` of its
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
    let mut niches: Vec<Shape> = Vec::new();
    let unit = cx.doc.state().unit.millimetres();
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
        // An upright curve on a wall is a niche in it, at its own place and size.
        match wall_niche(cx, &ring, unit) {
            Ok(Some(niche)) => {
                if let Some(wall) = niche.host.map(|host| host.wall) {
                    crate::commands::arguments::refuse_locked(cx, &[wall])?;
                }
                niches.push(Shape::Opo(niche));
                made += 1;
                continue;
            }
            Ok(None) => {}
            Err(reason) => {
                skipped.push(format!("{id}: {reason}"));
                continue;
            }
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
        let number = holes.len();
        next.inputs.insert(slabs::hole(number), ring);
        next.hole_curves.resize(number, None);
        next.link_hole(number, id);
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
        add: niches,
        replace,
        message: Some(Message::with(
            "done.openingfromcurves",
            vec![
                made.to_string(),
                skipped.len().to_string(),
                skipped.join("; "),
            ],
        )),
        ..Made::default()
    })
}

/// The niche an upright closed curve makes in the wall it stands on, at its own place and size.
/// `None` when it is not upright or no wall is near it, so a slab may take it; an `Err` gives the
/// reason when it sits below that wall's floor.
fn wall_niche(
    cx: &Context<'_>,
    ring: &[Point],
    unit: f64,
) -> Result<Option<OpoObject>, &'static str> {
    // A curve that is not upright is a slab's, so its refusal is not a reason here.
    let Ok(outline) = super::door::curve_outline(cx, ring, unit) else {
        return Ok(None);
    };
    let width = outline.width * unit;
    let height = outline.height * unit;
    let size = DoorSize {
        width: Some(width),
        height: Some(height),
        ..DoorSize::default()
    };
    let Some(host) = super::window::host_at(cx, outline.at, None, &size) else {
        return Ok(None);
    };
    let sill = (outline.low - outline.floor) * unit;
    let base = cx
        .doc
        .opo_object(host.wall)
        .and_then(|wall| wall.values.get("base_offset"))
        .and_then(|value| value.as_f64())
        .map_or(0.0, |metres| metres * 1000.0);
    let stored = kinds::stored_sill(sill, base).map_err(|_| "below its wall's floor")?;
    let mut niche = OpoObject::new(OPENING_NICHE).hosted(host);
    niche.values = kinds::niche_values(width, height, stored);
    Ok(Some(niche))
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
    cx.doc.state().objects.iter().map(|o| o.id).find(|&id| {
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
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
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
    ea.iter()
        .any(|&(p1, p2)| eb.iter().any(|&(q1, q2)| segments_cross(p1, p2, q1, q2)))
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
    use super::{OPENING_NICHE, aligned_distance};
    use crate::commands::run;
    use curva_document::Document;

    fn wall() -> Document {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        doc
    }

    #[test]
    fn a_plain_opening_is_a_niche_in_the_wall() {
        let mut doc = wall();
        run(&mut doc, &["opening", "2000,300"]);
        let niches = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == OPENING_NICHE)
            .count();
        assert_eq!(niches, 1, "one niche for one click");
    }

    #[test]
    fn left_centre_and_right_move_the_point_to_the_opening_centre() {
        assert_eq!(aligned_distance(1000.0, "Left", 900.0), 1450.0);
        assert_eq!(aligned_distance(1000.0, "Centre", 900.0), 1000.0);
        assert_eq!(aligned_distance(1000.0, "Right", 900.0), 550.0);
    }
}

#[cfg(test)]
mod from_curves_tests {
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
            run(
                &mut doc,
                &[
                    "rectangle",
                    &format!("{origin},0"),
                    &format!("{},4000", origin + 6000.0),
                ],
            );
            let outline = last(&doc);
            run(
                &mut doc,
                &[
                    "rectangle",
                    &format!("{},1000", origin + 1000.0),
                    &format!("{},2000", origin + 2000.0),
                ],
            );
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
        doc.opo_object(slab).map_or(0, |o| {
            (0..)
                .map_while(|n| o.inputs.get(&hole(n)).map(|_| n))
                .count()
        })
    }

    #[test]
    fn a_rectangle_in_a_slab_makes_a_hole_of_its_size_and_place() {
        let (mut doc, slabs, curves) = two_slabs();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "opening");
        processor.submit(&mut doc, FROM_CURVES);
        doc.select(&curves);
        processor.submit(&mut doc, "");
        let ring = doc.opo_object(slabs[0]).expect("slab").inputs[&hole(0)].clone();
        let xs = ring.iter().map(|p| p[0]);
        let ys = ring.iter().map(|p| p[1]);
        let (x_lo, x_hi) = (
            xs.clone().fold(f64::MAX, f64::min),
            xs.fold(f64::MIN, f64::max),
        );
        let (y_lo, y_hi) = (
            ys.clone().fold(f64::MAX, f64::min),
            ys.fold(f64::MIN, f64::max),
        );
        assert!(
            (x_lo - 1000.0).abs() < 1e-6 && (x_hi - 2000.0).abs() < 1e-6,
            "x 1000 to 2000"
        );
        assert!(
            (y_lo - 1000.0).abs() < 1e-6 && (y_hi - 2000.0).abs() < 1e-6,
            "y 1000 to 2000"
        );
    }

    /// The smallest x of a slab's first hole.
    fn hole_min_x(doc: &Document, slab: u64) -> f64 {
        doc.opo_object(slab).expect("slab").inputs[&hole(0)]
            .iter()
            .map(|p| p[0])
            .fold(f64::MAX, f64::min)
    }

    /// A rectangle hole in the first slab, made from its curve.
    fn hole_from_curve(doc: &mut Document, curve: u64) {
        let mut processor = Processor::default();
        processor.submit(doc, "opening");
        processor.submit(doc, FROM_CURVES);
        doc.select(&[curve]);
        processor.submit(doc, "");
    }

    #[test]
    fn a_hole_follows_its_curve_when_it_moves_and_one_undo_takes_it_back() {
        let (mut doc, slabs, curves) = two_slabs();
        hole_from_curve(&mut doc, curves[0]);
        doc.translate(&[curves[0]], [1000.0, 0.0, 0.0]);
        assert!(
            (hole_min_x(&doc, slabs[0]) - 2000.0).abs() < 1e-6,
            "moved with its curve"
        );
        assert!(doc.undo(), "the move is one step");
        assert!(
            (hole_min_x(&doc, slabs[0]) - 1000.0).abs() < 1e-6,
            "one undo takes it back"
        );
    }

    #[test]
    fn a_hole_keeps_its_last_outline_when_its_curve_is_deleted() {
        let (mut doc, slabs, curves) = two_slabs();
        hole_from_curve(&mut doc, curves[0]);
        doc.remove(&[curves[0]]);
        assert_eq!(holes_of(&doc, slabs[0]), 1, "the hole stays");
        assert!(
            (hole_min_x(&doc, slabs[0]) - 1000.0).abs() < 1e-6,
            "at its last outline"
        );
        assert!(
            doc.opo_object(slabs[0]).expect("slab").hole_curves[0].is_none(),
            "and no longer follows anything"
        );
    }

    #[test]
    fn a_copy_with_its_curve_follows_the_copied_curve_and_a_copy_alone_does_not() {
        let (mut doc, slabs, curves) = two_slabs();
        hole_from_curve(&mut doc, curves[0]);
        let with = doc.copy(&[slabs[0], curves[0]], [0.0, 5000.0, 0.0]);
        let copied_slab = with
            .iter()
            .copied()
            .find(|id| doc.opo_object(*id).is_some())
            .expect("the slab copy");
        let copied_curve = with
            .iter()
            .copied()
            .find(|id| doc.opo_object(*id).is_none())
            .expect("the curve copy");
        doc.translate(&[copied_curve], [1000.0, 0.0, 0.0]);
        assert!(
            (hole_min_x(&doc, copied_slab) - 2000.0).abs() < 1e-6,
            "the copy follows its copy"
        );
        assert!(
            (hole_min_x(&doc, slabs[0]) - 1000.0).abs() < 1e-6,
            "the original does not"
        );
        let alone = doc.copy(&[slabs[0]], [0.0, 10000.0, 0.0]);
        let alone = alone[0];
        assert!(doc.opo_object(alone).expect("copy").hole_curves[0].is_none());
        doc.translate(&[curves[0]], [500.0, 0.0, 0.0]);
        assert!(
            (hole_min_x(&doc, alone) - 1000.0).abs() < 1e-6,
            "a copy alone keeps its hole"
        );
        assert!(
            (hole_min_x(&doc, slabs[0]) - 1500.0).abs() < 1e-6,
            "the original follows its curve"
        );
    }

    #[test]
    fn a_hole_whose_curve_leaves_its_slab_keeps_its_last_outline_and_comes_back() {
        let (mut doc, slabs, curves) = two_slabs();
        hole_from_curve(&mut doc, curves[0]);
        doc.translate(&[curves[0]], [500.0, 0.0, 0.0]);
        assert!(
            (hole_min_x(&doc, slabs[0]) - 1500.0).abs() < 1e-6,
            "moved inside: follows"
        );
        doc.translate(&[curves[0]], [10000.0, 0.0, 0.0]);
        assert!(
            (hole_min_x(&doc, slabs[0]) - 1500.0).abs() < 1e-6,
            "outside: last valid outline"
        );
        let slab = doc.state().object(slabs[0]).expect("slab");
        assert!(
            slab.user_text
                .contains_key(curva_document::HOLE_OUT_OF_DATE),
            "the slab says so"
        );
        doc.translate(&[curves[0]], [-10000.0, 0.0, 0.0]);
        assert!(
            (hole_min_x(&doc, slabs[0]) - 1500.0).abs() < 1e-6,
            "back inside: follows again"
        );
        let slab = doc.state().object(slabs[0]).expect("slab");
        assert!(
            !slab
                .user_text
                .contains_key(curva_document::HOLE_OUT_OF_DATE),
            "the mark goes"
        );
    }

    #[test]
    fn a_curve_above_a_slab_projects_down_onto_it_and_makes_its_hole() {
        let (mut doc, slabs, curves) = two_slabs();
        doc.translate(&curves[..1], [0.0, 0.0, 3000.0]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "opening");
        processor.submit(&mut doc, FROM_CURVES);
        doc.select(&curves[..1]);
        processor.submit(&mut doc, "");
        assert_eq!(holes_of(&doc, slabs[0]), 1, "the curve above makes a hole");
        let ring = doc.opo_object(slabs[0]).expect("slab").inputs[&hole(0)].clone();
        let x_lo = ring.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        let y_lo = ring.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        assert!(
            (x_lo - 1000.0).abs() < 1e-6 && (y_lo - 1000.0).abs() < 1e-6,
            "same place in plan"
        );
    }

    #[test]
    fn a_curve_in_no_slab_is_skipped_and_the_run_says_so() {
        let (mut doc, slabs, _) = two_slabs();
        run(&mut doc, &["rectangle", "50000,0", "51000,1000"]);
        let far = last(&doc);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "opening");
        processor.submit(&mut doc, FROM_CURVES);
        doc.select(&[far]);
        processor.submit(&mut doc, "");
        assert_eq!(holes_of(&doc, slabs[0]), 0, "no hole in the first slab");
        assert_eq!(holes_of(&doc, slabs[1]), 0, "no hole in the second slab");
        assert!(
            processor.log().iter().any(|line| line.contains("skipped")),
            "{:?}",
            processor.log()
        );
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
}

#[cfg(test)]
mod wall_tests {
    use super::{FROM_CURVES, OPENING_NICHE};
    use crate::Processor;
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;
    use curva_kernel::Curve;

    fn niches(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == OPENING_NICHE)
            .cloned()
            .collect()
    }

    #[test]
    fn an_upright_curve_on_a_wall_makes_a_niche_in_it() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        let curve = doc.add(
            Curve::polyline(
                vec![
                    [1000.0, 0.0, 900.0],
                    [2000.0, 0.0, 900.0],
                    [2000.0, 0.0, 2100.0],
                    [1000.0, 0.0, 2100.0],
                    [1000.0, 0.0, 900.0],
                ],
                false,
            )
            .expect("a curve"),
        );
        let mut processor = Processor::default();
        processor.submit(&mut doc, "opening");
        processor.submit(&mut doc, FROM_CURVES);
        doc.select(&[curve]);
        processor.submit(&mut doc, "");
        let made = niches(&doc);
        assert_eq!(made.len(), 1, "one niche for one curve");
        assert!(made[0].host.is_some(), "the niche is hosted in the wall");
    }
}

#[cfg(test)]
mod from_curves_table_tests {
    use crate::Processor;
    use crate::commands::run;
    use curva_document::{Document, Unit};
    use curva_kernel::Curve;

    /// The three commands that make openings from curves, and the word their refusal names.
    struct Case {
        command: &'static str,
        refusal: &'static str,
    }

    const CASES: [Case; 3] = [
        Case {
            command: "door",
            refusal: "wall",
        },
        Case {
            command: "window",
            refusal: "wall",
        },
        Case {
            command: "opening",
            refusal: "slab",
        },
    ];

    /// A wall along x, from 0 to 5000 in millimetres, or from 0 to 5 in metres.
    fn wall_doc(metres: bool) -> Document {
        let mut doc = Document::default();
        if metres {
            doc.set_unit(Unit::Metres, false);
            run(&mut doc, &["wall", "0,0", "5,0", ""]);
        } else {
            run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        }
        doc
    }

    /// A closed upright rectangle in the wall's plane (y = 0), from x0 to x1 and z0 to z1.
    fn upright(doc: &mut Document, x0: f64, x1: f64, z0: f64, z1: f64) -> u64 {
        let points = vec![
            [x0, 0.0, z0],
            [x1, 0.0, z0],
            [x1, 0.0, z1],
            [x0, 0.0, z1],
            [x0, 0.0, z0],
        ];
        doc.add(Curve::polyline(points, false).expect("a curve"))
    }

    /// Picks the curve with the command's FromCurves and returns the processor's log.
    fn from_curves(doc: &mut Document, command: &str, curve: u64) -> Vec<String> {
        let mut processor = Processor::default();
        processor.submit(doc, command);
        processor.submit(doc, "fromcurves");
        doc.select(&[curve]);
        processor.submit(doc, "");
        processor.log().to_vec()
    }

    #[test]
    fn from_curves_makes_one_undo_step_for_each_command() {
        for case in CASES {
            let mut doc = wall_doc(false);
            let curve = upright(&mut doc, 1000.0, 2000.0, 900.0, 2100.0);
            let before = doc.state().objects.len();
            from_curves(&mut doc, case.command, curve);
            assert!(
                doc.state().objects.len() > before,
                "{} made one",
                case.command
            );
            assert!(doc.undo(), "{}: an undo", case.command);
            assert_eq!(
                doc.state().objects.len(),
                before,
                "{}: one undo gives back all it made",
                case.command
            );
        }
    }

    #[test]
    fn a_curve_off_any_wall_is_refused_and_says_why() {
        for case in CASES {
            let mut doc = wall_doc(false);
            let curve = upright(&mut doc, 9000.0, 10000.0, 900.0, 2100.0);
            let before = doc.state().objects.len();
            let log = from_curves(&mut doc, case.command, curve);
            assert_eq!(
                doc.state().objects.len(),
                before,
                "{}: nothing made",
                case.command
            );
            assert!(
                log.iter().any(|line| line.contains(case.refusal)),
                "{}: the refusal names {}: {:?}",
                case.command,
                case.refusal,
                log
            );
        }
    }

    #[test]
    fn from_curves_in_a_metre_model_makes_one_for_each_command() {
        for case in CASES {
            let mut doc = wall_doc(true);
            let curve = upright(&mut doc, 1.0, 2.0, 0.9, 2.1);
            let before = doc.state().objects.len();
            from_curves(&mut doc, case.command, curve);
            assert_eq!(
                doc.state().objects.len(),
                before + 1,
                "{}: one made from a metre curve",
                case.command
            );
        }
    }
}
