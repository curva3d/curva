//! `Offset`, as in Rhino: a copy of curves at a distance, on the side clicked. A number typed at
//! the side prompt sets `Distance`; `ThroughPoint` makes the copy pass through the point clicked;
//! `BothSides` makes one on each side, and `Cap` closes the two copies of an open curve into one, with
//! flat or round ends. Each copy follows its curve when that changes (`History`); a capped one does
//! not. `Corner` fills the outside corners sharp, round, smooth or chamfered, as Rhino does (#849);
//! joined curves are offset part by part. `OutputLayer` puts the copies on the current layer, or, by
//! default and as before, on their input's layer (#514). `Loose` moves each vertex of a line or
//! polyline along the segment that leaves it, as Rhino does (#514): `Corner` is not used with it,
//! a round `Cap` is not done yet, and other curves are refused. `Trim`, on by default as Rhino's, takes
//! away the loops an open curve's offset crosses itself with (#514); a closed curve is not trimmed
//! yet. `InCPlane` first flattens each curve onto the construction plane, so a curve that is not flat
//! there is offset in it; such copies do not follow their input (`History` is off). What it does to a
//! curve that is not flat is to confirm in Rhino.
//! Rhino's `Tolerance` is still to come (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::commands::curves_of;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Curve, KernelError, OffsetCorner, Point, cross, dot, gap, sub};

const DISTANCE: &str = "Distance";
const LOOSE: &str = "Loose";
const THROUGH_POINT: &str = "ThroughPoint";
const BOTH_SIDES: &str = "BothSides";
const CORNER: &str = "Corner";
const TRIM: &str = "Trim";
const IN_CPLANE: &str = "InCPlane";
/// Rhino's ways of filling an outside corner.
pub(super) const CORNERS: [&str; 4] = ["Sharp", "Round", "Smooth", "Chamfer"];
const CAP: &str = "Cap";
/// Rhino's ways of closing the two copies of an open curve.
const CAPS: [&str; 3] = ["None", "Flat", "Round"];
const OUTPUT_LAYER: &str = "OutputLayer";
/// Rhino's layers for the copies: the current one, or their input's (Curva's default, as before).
const OUTPUT_LAYERS: [&str; 2] = ["Current", "Input"];

/// The affine map that flattens a point onto the plane through `origin` with unit `normal`:
/// each point loses its part along the normal, measured from the origin.
fn flattening(origin: Point, normal: Point) -> [[f64; 4]; 4] {
    // Rows are the images of x, y and z, then the move (see `Curve::mapped_affine`): image j is
    // the j-th row's first three entries, and the move is the last row.
    let mut map = [[0.0; 4]; 4];
    let offset = dot(origin, normal);
    for (j, row) in map.iter_mut().take(3).enumerate() {
        for (i, cell) in row.iter_mut().take(3).enumerate() {
            *cell = f64::from(u8::from(i == j)) - normal[i] * normal[j];
        }
    }
    for (i, cell) in map[3].iter_mut().take(3).enumerate() {
        *cell = offset * normal[i];
    }
    map[3][3] = 1.0;
    map
}

/// The recipe.
#[derive(Default)]
pub struct Offset;

impl Recipe for Offset {
    const NAME: &'static str = "offset";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(DISTANCE, 1.0, false),
        OptionDef::this_run(LOOSE, false),
        OptionDef::name(CORNER, "Sharp"),
        OptionDef::toggle(TRIM, true),
        OptionDef::toggle(IN_CPLANE, false),
        OptionDef::mode(THROUGH_POINT),
        OptionDef::toggle(BOTH_SIDES, false),
        OptionDef::name(CAP, "None"),
        OptionDef::name(OUTPUT_LAYER, "Input"),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            CAP => Some(CAPS.map(str::to_owned).to_vec()),
            CORNER => Some(CORNERS.map(str::to_owned).to_vec()),
            OUTPUT_LAYER => Some(OUTPUT_LAYERS.map(str::to_owned).to_vec()),
            _ => None,
        }
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.offset.objects").offering(&[]),
            StepDef::point("prompt.offset.side").number_sets(DISTANCE),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(ids)), Some(toward)) =
            (cx.values.first(), cx.values.get(1).and_then(Value::point))
        else {
            return Ok(Made::default());
        };
        let [x, y] = cx.plane();
        let normal = cross(x, y);
        let origin = cx.doc.work_frame().0;
        let failed =
            |e: curva_kernel::KernelError| Message::with("error.geometry", vec![e.to_string()]);
        let corner = corner_named(&cx.name(CORNER));
        let loose = cx.toggle(LOOSE);
        let trim = cx.toggle(TRIM);
        let in_plane = cx.toggle(IN_CPLANE);
        let flatten = flattening(origin, normal);
        let mut derived = Vec::new();
        for (source, curve) in curves_of(cx.doc, ids) {
            let curve = if in_plane {
                curve.mapped_affine(flatten).map_err(failed)?
            } else {
                curve
            };
            let distance = if cx.mode == Some(THROUGH_POINT) {
                gap(curve.closest_point(toward).map_err(failed)?, toward)
            } else {
                cx.number(DISTANCE)
            };
            let side = curve.side_of_point(normal, toward).map_err(failed)?;
            let sides: &[f64] = if cx.toggle(BOTH_SIDES) {
                &[1.0, -1.0]
            } else {
                &[side]
            };
            let cap = cx.name(CAP);
            if sides.len() == 2 && cap != "None" && !curve.is_closed().map_err(failed)? {
                // Both copies of an open curve closed into one, with flat or round ends (`Cap`).
                let closed = cap_both_sides(&curve, normal, distance, loose, &cap, [x, y]);
                derived.push(Derived {
                    shape: Shape::Curve(closed.map_err(failed)?),
                    from: source,
                    history: None,
                });
                continue;
            }
            for side in sides {
                let copies = side_copies(&curve, normal, distance, *side, corner, loose, trim)
                    .map_err(failed)?;
                derived.extend(copies.into_iter().enumerate().map(|(piece, copy)| Derived {
                    shape: Shape::Curve(copy),
                    from: source,
                    history: (!in_plane).then(|| {
                        curva_document::Recipe::offset(
                            source,
                            &curva_document::OffsetOptions {
                                normal,
                                distance,
                                side: *side,
                                corner,
                                piece,
                                loose,
                                trim,
                            },
                        )
                    }),
                }));
            }
        }
        let count = derived.len();
        // `OutputLayer` Current: the copies go on the current layer; Input keeps each input's.
        let output_layer =
            (cx.name(OUTPUT_LAYER).as_str() == "Current").then(|| cx.doc.current_layer());
        Ok(Made {
            derived,
            output_layer,
            message: Some(Message::with("done.offset", vec![count.to_string()])),
            ..Made::default()
        })
    }
}

/// The outside corner that `Corner` names: Sharp, unless another is chosen.
pub(super) fn corner_named(name: &str) -> OffsetCorner {
    match name {
        "Round" => OffsetCorner::Round,
        "Smooth" => OffsetCorner::Smooth,
        "Chamfer" => OffsetCorner::Chamfer,
        _ => OffsetCorner::Sharp,
    }
}

/// The copies on one `side` of `curve`: the pieces of its offset, or the one `Loose` copy. Rhino's
/// `Trim` (#514) takes the loops out of an open curve's pieces; a `Loose` copy keeps them.
fn side_copies(
    curve: &Curve,
    normal: Point,
    distance: f64,
    side: f64,
    corner: OffsetCorner,
    loose: bool,
    trim: bool,
) -> Result<Vec<Curve>, KernelError> {
    if loose {
        return Ok(vec![curve.offset_loose(normal, distance, side)?]);
    }
    let pieces = curve.offset_pieces(normal, distance, side, corner)?;
    if !trim {
        return Ok(pieces);
    }
    pieces.iter().map(Curve::without_loops).collect()
}

/// The two copies of an open `curve`, one on each side, joined into one closed curve by `Cap`:
/// flat ends, or round ones drawn on `plane`. A `Loose` copy follows Rhino's Loose rule, and a
/// round end with Loose is not done yet.
fn cap_both_sides(
    curve: &Curve,
    normal: Point,
    distance: f64,
    loose: bool,
    cap: &str,
    plane: [Point; 2],
) -> Result<Curve, KernelError> {
    if loose && cap == "Round" {
        return Err(KernelError(
            "Round caps with Loose are not done yet".to_owned(),
        ));
    }
    let on_side = |s: f64| {
        if loose {
            curve.offset_loose(normal, distance, s)
        } else {
            curve.offset_on_side(normal, distance, s)
        }
    };
    let one = on_side(1.0)?;
    let other = on_side(-1.0)?;
    let ends = (cap == "Round").then_some(plane);
    capped(curve, &one, &other, ends)
}

/// The two copies of an open `curve` joined into one closed curve: straight ends, or half circles
/// about the curve's ends when `round` gives the plane drawn on.
fn capped(
    curve: &Curve,
    one: &Curve,
    other: &Curve,
    round: Option<[Point; 2]>,
) -> Result<Curve, KernelError> {
    let ends = |c: &Curve| -> Result<(Point, Point), KernelError> {
        let path = c.sample()?;
        Ok((path[0], path[path.len() - 1]))
    };
    let path = curve.sample()?;
    let n = path.len();
    // Each end of the curve, and the way out of the curve there.
    let at_start = (path[0], sub(path[0], path[1]));
    let at_end = (path[n - 1], sub(path[n - 1], path[n - 2]));
    let (one_start, one_end) = ends(one)?;
    let (other_start, other_end) = ends(other)?;
    let cap = |(centre, out): (Point, Point), p: Point, q: Point| match round {
        None => Curve::line(p, q),
        Some([x, y]) => {
            // Counterclockwise from p, the half circle bulges where p turned a quarter points;
            // started from whichever end makes that the way out of the curve.
            let turned = cross(cross(x, y), sub(p, centre));
            if dot(turned, out) > 0.0 {
                Curve::arc(centre, p, q, x, y)
            } else {
                Curve::arc(centre, q, p, x, y)
            }
        }
    };
    let parts = [
        one.clone(),
        cap(at_end, one_end, other_end)?,
        other.clone(),
        cap(at_start, one_start, other_start)?,
    ];
    curva_kernel::join_all(&parts)?
        .into_iter()
        .next()
        .ok_or_else(|| KernelError("the capped copies did not join".to_owned()))
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn start() -> (Document, Processor) {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        (doc, processor)
    }

    fn last_start(doc: &Document) -> [f64; 3] {
        doc.state()
            .objects
            .last()
            .unwrap()
            .curve()
            .unwrap()
            .sample()
            .unwrap()[0]
    }

    /// Rhino 8 (#885): two rooms joined by a neck 1 wide, offset inwards by 1, are two curves; each
    /// remembers how it was made.
    #[test]
    fn an_offset_that_falls_apart_is_several_curves() {
        let room = |x: f64| [[x, 0.0], [x + 6.0, 0.0]];
        let mut points = [room(0.0), [[6.0, 2.5], [10.0, 2.5]], room(10.0)].concat();
        let back = points.clone().into_iter().rev();
        points.extend(back.map(|[x, y]| [x, 6.0 - y]));
        let points = points.into_iter().map(|[x, y]| [x, y, 0.0]).collect();
        let mut doc = Document::default();
        let id = doc.add(Curve::polyline(points, true).unwrap());
        doc.select(&[id]);
        doc.set_recording_history(true);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        processor.click(&mut doc, [3.0, 3.0, 0.0]);
        let lowest = |doc: &Document| -> Vec<f64> {
            let copies = doc.state().objects.iter().filter(|o| o.id != id);
            let mut found: Vec<f64> = copies
                .map(|o| o.shape.bounds().unwrap().0[0].round())
                .collect();
            found.sort_by(f64::total_cmp);
            found
        };
        assert_eq!(lowest(&doc), [1.0, 11.0]);
        for object in doc.state().objects.iter().filter(|o| o.id != id) {
            assert!((object.curve().unwrap().length().unwrap() - 16.0).abs() < 1e-6);
            assert!(object.recipe.is_some());
        }
    }

    #[test]
    fn a_click_offsets_to_that_side_at_the_current_distance() {
        let (mut doc, mut processor) = start();
        processor.click(&mut doc, [5.0, -9.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 2);
        assert_eq!(last_start(&doc), [0.0, -1.0, 0.0]);
    }

    #[test]
    fn a_typed_distance_is_used_and_the_prompt_asks_again() {
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "4");
        assert!(processor.is_running());
        assert_eq!(doc.state().objects.len(), 1);
        processor.click(&mut doc, [5.0, 9.0, 0.0]);
        assert_eq!(last_start(&doc), [0.0, 4.0, 0.0]);
    }

    #[test]
    fn the_distance_is_remembered_for_the_next_offset() {
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "4");
        processor.click(&mut doc, [5.0, 9.0, 0.0]);
        processor.submit(&mut doc, "offset");
        processor.click(&mut doc, [5.0, 9.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 3);
        assert_eq!(last_start(&doc), [0.0, 4.0, 0.0]);
    }

    #[test]
    fn a_distance_too_large_makes_nothing() {
        let mut doc = Document::default();
        let id = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        processor.submit(&mut doc, "5");
        processor.click(&mut doc, [0.5, 0.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(!processor.is_running());
    }

    #[test]
    fn the_preview_follows_the_side_and_a_typed_distance() {
        let (doc, processor) = start();
        let shown = processor.preview(&doc, Some([5.0, 9.0, 0.0]), "3");
        assert_eq!(shown[0].sample().unwrap()[0], [0.0, 3.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn through_point_and_both_sides() {
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "throughpoint");
        processor.click(&mut doc, [5.0, 2.5, 0.0]);
        assert_eq!(last_start(&doc), [0.0, 2.5, 0.0]);
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "bothsides");
        processor.click(&mut doc, [5.0, 9.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 3);
    }

    #[test]
    fn an_arc_offsets_to_both_sides_at_a_typed_distance() {
        // The owner's case (#513): an arc, BothSides, 10 typed at the side prompt.
        let mut doc = Document::default();
        let arc = Curve::arc(
            [0.0; 3],
            [0.0, 50.0, 0.0],
            [0.0, -50.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
        )
        .unwrap();
        let id = doc.add(arc);
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        processor.submit(&mut doc, "bothsides");
        let shown = processor.preview(&doc, Some([-30.0, 0.0, 0.0]), "10");
        assert_eq!(shown.len(), 2, "both sides show");
        processor.submit(&mut doc, "10");
        processor.click(&mut doc, [-30.0, 0.0, 0.0]);
        let radii: Vec<f64> = doc.state().objects[1..]
            .iter()
            .map(|o| {
                let p = o.curve().unwrap().sample().unwrap()[0];
                (p[0] * p[0] + p[1] * p[1]).sqrt()
            })
            .collect();
        assert_eq!(radii.len(), 2, "{radii:?}");
        assert!(radii.iter().any(|r| (r - 40.0).abs() < 1e-6), "{radii:?}");
        assert!(radii.iter().any(|r| (r - 60.0).abs() < 1e-6), "{radii:?}");
    }

    #[test]
    fn the_corner_chosen_stays_when_the_curve_changes() {
        // Rhino 8 (#849): a 10 by 6 rectangle offset outwards by 2 with round corners.
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let corners = |w: f64| vec![[0.0; 3], [w, 0.0, 0.0], [w, 6.0, 0.0], [0.0, 6.0, 0.0]];
        let id = doc.add(Curve::polyline(corners(10.0), true).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        for typed in ["offset", "corner", "round", "2"] {
            processor.submit(&mut doc, typed);
        }
        processor.click(&mut doc, [5.0, -9.0, 0.0]);
        let round = 4.0 * std::f64::consts::PI;
        let length = |doc: &Document| doc.state().objects[1].curve().unwrap().length().unwrap();
        assert!(
            (length(&doc) - 32.0 - round).abs() < 1e-5,
            "{}",
            length(&doc)
        );
        doc.replace(id, Curve::polyline(corners(20.0), true).unwrap());
        doc.refresh_history();
        assert!(
            (length(&doc) - 52.0 - round).abs() < 1e-5,
            "{}",
            length(&doc)
        );
    }

    #[test]
    fn cap_closes_both_copies_with_flat_or_round_ends() {
        for (cap, length) in [
            ("flat", 10.0 + 10.0 + 2.0 + 2.0),
            ("round", 20.0 + 2.0 * std::f64::consts::PI),
        ] {
            let (mut doc, mut processor) = start();
            processor.submit(&mut doc, "bothsides");
            processor.submit(&mut doc, "cap");
            processor.submit(&mut doc, cap);
            processor.click(&mut doc, [5.0, 9.0, 0.0]);
            assert_eq!(doc.state().objects.len(), 2, "{cap}: one closed curve");
            let made = doc.state().objects[1].curve().unwrap();
            assert!(made.is_closed().unwrap(), "{cap}");
            let found = made.length().unwrap();
            assert!((found - length).abs() < 1e-3, "{cap}: {found}");
        }
    }

    /// The open corner (0,0), (10,0), (10,10), with the offset started.
    fn corner_doc() -> (Document, Processor) {
        let mut doc = Document::default();
        let corner = vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]];
        let id = doc.add(Curve::polyline(corner, false).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        (doc, processor)
    }

    fn assert_vertices(curve: &Curve, want: &[[f64; 3]]) {
        let got = curve.sample().unwrap();
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!(curva_kernel::gap(*g, *w) < 1e-6, "{got:?}");
        }
    }

    /// Rhino 8 (#514): the corner offset `Loose` by 2 on the side of (5, 3). Each vertex moves along
    /// the segment that leaves it, so the copy is open and its corner is not trimmed.
    #[test]
    fn loose_moves_each_vertex_along_the_segment_that_leaves_it() {
        let (mut doc, mut processor) = corner_doc();
        processor.submit(&mut doc, "loose");
        processor.submit(&mut doc, "2");
        processor.click(&mut doc, [5.0, 3.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 2);
        let copy = doc.state().objects[1].curve().unwrap();
        assert!(!copy.is_closed().unwrap());
        assert_vertices(copy, &[[0.0, 2.0, 0.0], [8.0, 0.0, 0.0], [8.0, 10.0, 0.0]]);
    }

    #[test]
    fn loose_on_the_other_side_ignores_the_corner_chosen() {
        let (mut doc, mut processor) = corner_doc();
        processor.submit(&mut doc, "corner");
        processor.submit(&mut doc, "round");
        processor.submit(&mut doc, "loose");
        processor.submit(&mut doc, "2");
        processor.click(&mut doc, [5.0, -3.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 2);
        let copy = doc.state().objects[1].curve().unwrap();
        assert_vertices(
            copy,
            &[[0.0, -2.0, 0.0], [12.0, 0.0, 0.0], [12.0, 10.0, 0.0]],
        );
    }

    #[test]
    fn loose_with_both_sides_and_flat_caps_is_one_closed_curve() {
        let (mut doc, mut processor) = corner_doc();
        processor.submit(&mut doc, "bothsides");
        processor.submit(&mut doc, "cap");
        processor.submit(&mut doc, "flat");
        processor.submit(&mut doc, "loose");
        processor.submit(&mut doc, "2");
        processor.click(&mut doc, [5.0, 3.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 2);
        let made = doc.state().objects[1].curve().unwrap();
        assert!(made.is_closed().unwrap());
        // Rhino 8: 18.2462 and 22.1655 along the two copies, and 4 across each flat end.
        let want = (68f64.sqrt() + 10.0) + (148f64.sqrt() + 10.0) + 8.0;
        assert!((made.length().unwrap() - want).abs() < 1e-6);
    }

    #[test]
    fn loose_with_round_caps_is_refused_for_now() {
        let (mut doc, mut processor) = corner_doc();
        processor.submit(&mut doc, "bothsides");
        processor.submit(&mut doc, "cap");
        processor.submit(&mut doc, "round");
        processor.submit(&mut doc, "loose");
        processor.submit(&mut doc, "2");
        processor.click(&mut doc, [5.0, 3.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn loose_is_refused_for_a_circle() {
        let mut doc = Document::default();
        let id = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        processor.submit(&mut doc, "loose");
        processor.submit(&mut doc, "1");
        processor.click(&mut doc, [5.0, 0.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn a_loose_copy_follows_its_source() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let corner = vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]];
        let id = doc.add(Curve::polyline(corner, false).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        processor.submit(&mut doc, "loose");
        processor.submit(&mut doc, "2");
        processor.click(&mut doc, [5.0, 3.0, 0.0]);
        let wider = vec![[0.0; 3], [20.0, 0.0, 0.0], [20.0, 10.0, 0.0]];
        doc.replace(id, Curve::polyline(wider, false).unwrap());
        doc.refresh_history();
        let copy = doc.state().objects[1].curve().unwrap();
        assert_vertices(
            copy,
            &[[0.0, 2.0, 0.0], [18.0, 0.0, 0.0], [18.0, 10.0, 0.0]],
        );
    }

    /// `OutputLayer` (#514): Current puts the copy on the current layer; the default Input keeps
    /// it on the input's layer, and the input stays where it was.
    #[test]
    fn output_layer_chooses_the_copys_layer() {
        for (choice, on_current) in [("current", true), ("input", false)] {
            let mut doc = Document::default();
            let walls = doc.layer_at_path("Walls");
            let notes = doc.layer_at_path("Notes");
            let id = doc.add_shape_on(
                curva_document::Shape::Curve(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap()),
                Some(walls),
            );
            doc.set_current_layer(notes);
            doc.select(&[id]);
            let mut processor = Processor::default();
            processor.submit(&mut doc, "offset");
            processor.submit(&mut doc, "outputlayer");
            processor.submit(&mut doc, choice);
            processor.click(&mut doc, [5.0, 1.0, 0.0]);
            let copy = doc.state().objects[1].id;
            let want = if on_current { notes } else { walls };
            assert_eq!(doc.layer_of(copy), Some(want), "{choice}");
            assert_eq!(
                doc.layer_of(id),
                Some(walls),
                "{choice}: the input stays put"
            );
        }
    }

    #[test]
    fn a_distance_of_zero_is_refused() {
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "0");
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.len(), 1);
    }

    /// Rhino 8 (#514): `Loose` is off again for the next Offset, as Rhino starts it; the distance
    /// typed last is kept.
    #[test]
    fn loose_is_off_again_for_the_next_offset() {
        let mut doc = Document::default();
        let corner = vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]];
        let id = doc.add(Curve::polyline(corner, false).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        processor.submit(&mut doc, "loose");
        processor.submit(&mut doc, "2");
        processor.click(&mut doc, [5.0, 3.0, 0.0]);
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        processor.click(&mut doc, [5.0, 3.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 3);
        let copy = doc.state().objects[2].curve().unwrap();
        assert_vertices(copy, &[[0.0, 2.0, 0.0], [8.0, 2.0, 0.0], [8.0, 10.0, 0.0]]);
    }

    /// The bow of Rhino 8's measurements (#514), selected, with `Offset` started and 2 typed. Its
    /// offset to the right of (5, 3) crosses itself at its far corner.
    fn bow_doc() -> (Document, Processor, u64) {
        let mut doc = Document::default();
        let bow = vec![
            [0.0; 3],
            [10.0, 10.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        let id = doc.add(Curve::polyline(bow, false).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        processor.submit(&mut doc, "2");
        (doc, processor, id)
    }

    /// Rhino 8 (#514): Trim is on by default, so the loop at the bow's far corner is taken away:
    /// 18.1421 long, in three points.
    #[test]
    fn trim_takes_the_loop_of_an_open_curves_offset_away() {
        let (mut doc, mut processor, _) = bow_doc();
        processor.click(&mut doc, [5.0, 3.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 2);
        let copy = doc.state().objects[1].curve().unwrap();
        assert_eq!(copy.sample().unwrap().len(), 3);
        let want = 10.0 * 2f64.sqrt() + 4.0;
        assert!((copy.length().unwrap() - want).abs() < 1e-5);
    }

    /// Typed off, Trim keeps the loop, as Offset did before it (#514).
    #[test]
    fn typing_trim_turns_it_off_and_keeps_the_loop() {
        let (mut doc, mut processor, _) = bow_doc();
        processor.submit(&mut doc, "trim");
        assert!(processor.is_running());
        processor.click(&mut doc, [5.0, 3.0, 0.0]);
        let copy = doc.state().objects[1].curve().unwrap();
        assert_eq!(copy.sample().unwrap().len(), 4);
    }

    /// Rhino 8 (#514): Trim is remembered for the next Offset, as Rhino remembers it.
    #[test]
    fn trim_is_remembered_for_the_next_offset() {
        let (mut doc, mut processor, id) = bow_doc();
        processor.submit(&mut doc, "trim");
        processor.click(&mut doc, [5.0, 3.0, 0.0]);
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        processor.click(&mut doc, [5.0, 3.0, 0.0]);
        let copy = doc.state().objects[2].curve().unwrap();
        assert_eq!(copy.sample().unwrap().len(), 4);
    }

    /// A trimmed copy follows its source, and is trimmed again when the source changes (#514).
    #[test]
    fn a_trimmed_copy_follows_its_source_trimmed() {
        let (mut doc, mut processor, id) = bow_doc();
        doc.set_recording_history(true);
        processor.click(&mut doc, [5.0, 3.0, 0.0]);
        let bigger = vec![
            [0.0; 3],
            [20.0, 20.0, 0.0],
            [20.0, 0.0, 0.0],
            [0.0, 20.0, 0.0],
        ];
        doc.replace(id, Curve::polyline(bigger, false).unwrap());
        doc.refresh_history();
        let copy = doc.state().objects[1].curve().unwrap();
        assert_eq!(copy.sample().unwrap().len(), 3);
        let want = 20.0 * 2f64.sqrt() + 4.0;
        assert!((copy.length().unwrap() - want).abs() < 1e-5);
    }

    /// The distance from `p` to the nearest point of `curve`.
    fn distance_to(curve: &Curve, p: [f64; 3]) -> f64 {
        curva_kernel::gap(curve.closest_point(p).unwrap(), p)
    }

    #[test]
    fn flattening_puts_a_tilted_line_in_the_plane() {
        let tilted = Curve::line([0.0; 3], [10.0, 0.0, 10.0]).unwrap();
        let flat = tilted
            .mapped_affine(super::flattening([0.0; 3], [0.0, 0.0, 1.0]))
            .unwrap();
        assert!(distance_to(&flat, [10.0, 0.0, 0.0]) < 1e-6);
        assert!(distance_to(&flat, [10.0, 0.0, 10.0]) > 1.0);
    }

    #[test]
    fn flattening_on_a_floor_three_metres_up_stays_on_that_floor() {
        // The construction plane at z = 3000: a line rising from it is flattened onto it, not
        // onto the ground.
        let tilted = Curve::line([0.0, 0.0, 3000.0], [10.0, 0.0, 3010.0]).unwrap();
        let flat = tilted
            .mapped_affine(super::flattening([0.0, 0.0, 3000.0], [0.0, 0.0, 1.0]))
            .unwrap();
        assert!(distance_to(&flat, [10.0, 0.0, 3000.0]) < 1e-6);
        assert!(distance_to(&flat, [10.0, 0.0, 0.0]) > 2000.0);
    }

    #[test]
    fn flattening_a_plane_that_is_tilted_keeps_points_already_on_it() {
        // A plane through the origin with normal (0, 1, 1)/√2: a line lying in it is unchanged.
        let n = std::f64::consts::FRAC_1_SQRT_2;
        let on = Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap();
        let kept = on
            .mapped_affine(super::flattening([0.0; 3], [0.0, n, n]))
            .unwrap();
        assert!(distance_to(&kept, [10.0, 0.0, 0.0]) < 1e-6);
        assert!(distance_to(&kept, [0.0, 0.0, 0.0]) < 1e-6);
    }
}
