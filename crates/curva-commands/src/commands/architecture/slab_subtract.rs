//! `SlabSubtract` and `SlabAdd`: a closed curve cuts slabs, or joins them. Inside a slab it is a
//! hole (subtract); across the edge the slab's outline changes, and a slab cut in two becomes two.

use super::slab_cut::{Cut, Keep, cut_piece};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::slabs;
use curva_document::Shape;
use curva_kernel::Point;

/// The slabs to cut, then the closed curves that cut them.
#[derive(Default)]
pub struct SlabSubtract;

impl Recipe for SlabSubtract {
    const NAME: &'static str = "slabsubtract";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.slabsubtract.slab"),
            StepDef::objects("prompt.slabsubtract.curve").curves(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        cut_made(cx, Keep::Subtract)
    }
}

/// `SlabAdd`: a closed curve that overlaps a slab joins it, and the slab grows by that area.
#[derive(Default)]
pub struct SlabAdd;

impl Recipe for SlabAdd {
    const NAME: &'static str = "slabadd";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.slabadd.slab"),
            StepDef::objects("prompt.slabadd.curve").curves(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        cut_made(cx, Keep::Add)
    }
}

/// The result of cutting each picked slab by each picked curve, in one undo step. Each curve cuts
/// the pieces that the curves before it left, so two holes in one slab are two holes, and curves
/// that overlap make one.
fn cut_made(cx: &Context<'_>, keep: Keep) -> Result<Made, Message> {
    if objects(cx, 0).is_empty() || objects(cx, 1).is_empty() {
        if cx.previewing {
            return Ok(Made::default());
        }
        return Err(Message::new("error.slabsubtract.nothing"));
    }
    let mut cutters: Vec<Vec<Point>> = Vec::new();
    for &id in objects(cx, 1) {
        let ring = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
            .and_then(|c| match c.is_closed() {
                Ok(true) => c.sample().ok(),
                _ => None,
            })
            .ok_or_else(|| Message::new("error.slabsubtract.closed"))?;
        cutters.push(ring);
    }
    let mut made = Made::default();
    let (mut holes, mut replaced, mut added) = (0, 0, 0);
    for &slab in objects(cx, 0) {
        let Some(object) = cx.doc.opo_object(slab) else {
            continue;
        };
        let mut pieces = vec![object.clone()];
        let mut new_holes: Vec<Vec<Point>> = Vec::new();
        let mut split = false;
        for cutter in &cutters {
            let mut next = Vec::new();
            for piece in pieces {
                match cut_piece(&piece, cutter, keep)? {
                    None => next.push(piece),
                    Some(Cut::Hole(ring)) => {
                        let mut piece = piece;
                        let mut slot = 0;
                        while piece.inputs.contains_key(&slabs::hole(slot)) {
                            slot += 1;
                        }
                        piece.inputs.insert(slabs::hole(slot), ring.clone());
                        new_holes.push(ring);
                        next.push(piece);
                    }
                    Some(Cut::Replace { add }) => {
                        split = true;
                        replaced += 1;
                        added += add.len();
                        next.extend(add);
                    }
                }
            }
            pieces = next;
        }
        if split {
            made.remove.push(slab);
            made.add.extend(pieces.into_iter().map(Shape::Opo));
        } else {
            holes += new_holes.len();
            for ring in new_holes {
                made.edits.push(Edit::SlabHole(slab, ring));
            }
        }
    }
    if holes + replaced == 0 {
        return Err(Message::new(match keep {
            Keep::Subtract => "error.slabsubtract.outside",
            Keep::Add => "error.slabadd.nothing",
        }));
    }
    made.message = Some(match keep {
        Keep::Subtract if replaced == 0 => {
            Message::with("done.slabsubtract.holes", vec![holes.to_string()])
        }
        Keep::Subtract if added == 0 => Message::new("done.slabsubtract.used_up"),
        Keep::Subtract => Message::with("done.slabsubtract.cut", vec![added.to_string()]),
        Keep::Add => Message::new("done.slabadd.joined"),
    });
    Ok(made)
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::slabs::SLAB_TYPE;
    use curva_document::opo::OpoObject;
    use curva_document::{Document, Shape, Unit};
    use curva_kernel::Curve;

    fn slabs(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .cloned()
            .collect()
    }

    fn subtract_with(cutter: Curve) -> Document {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = doc.state().objects.last().expect("the slab").id;
        let curve = doc.add(cutter);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slabsubtract");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        doc.select(&[curve]);
        processor.submit(&mut doc, "");
        doc
    }

    fn subtract_with_all(cutters: Vec<Curve>) -> Document {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = doc.state().objects.last().expect("the slab").id;
        let curves: Vec<_> = cutters.into_iter().map(|c| doc.add(c)).collect();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slabsubtract");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        doc.select(&curves);
        processor.submit(&mut doc, "");
        doc
    }

    fn holes_of(doc: &Document) -> usize {
        slabs(doc)
            .iter()
            .map(|s| s.inputs.keys().filter(|k| k.starts_with("hole")).count())
            .sum()
    }

    #[test]
    fn two_separate_holes_in_one_slab_are_two_holes() {
        let doc = subtract_with_all(vec![
            Curve::circle([1500.0, 2000.0, 0.0], 300.0).unwrap(),
            Curve::circle([4500.0, 2000.0, 0.0], 300.0).unwrap(),
        ]);
        assert_eq!(slabs(&doc).len(), 1, "still one slab");
        assert_eq!(holes_of(&doc), 2, "one hole for each shaft");
    }

    #[test]
    fn two_overlapping_holes_make_one_hole() {
        let doc = subtract_with_all(vec![
            Curve::circle([2800.0, 2000.0, 0.0], 400.0).unwrap(),
            Curve::circle([3200.0, 2000.0, 0.0], 400.0).unwrap(),
        ]);
        assert_eq!(slabs(&doc).len(), 1, "still one slab");
        assert_eq!(holes_of(&doc), 1, "the two circles join into one hole");
    }

    #[test]
    fn a_second_curve_cuts_only_the_half_it_lies_in() {
        let strip = Curve::polyline(
            vec![
                [2900.0, -1000.0, 0.0],
                [3100.0, -1000.0, 0.0],
                [3100.0, 5000.0, 0.0],
                [2900.0, 5000.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let circle = Curve::circle([1500.0, 2000.0, 0.0], 300.0).unwrap();
        let doc = subtract_with_all(vec![strip, circle]);
        assert_eq!(slabs(&doc).len(), 2, "the strip makes two slabs");
        assert_eq!(
            holes_of(&doc),
            1,
            "the circle is a hole in the left slab only"
        );
    }

    #[test]
    fn a_strip_across_a_slab_cuts_it_in_two() {
        let strip = Curve::polyline(
            vec![
                [2900.0, -1000.0, 0.0],
                [3100.0, -1000.0, 0.0],
                [3100.0, 5000.0, 0.0],
                [2900.0, 5000.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let doc = subtract_with(strip);
        assert_eq!(slabs(&doc).len(), 2, "two slabs with the same settings");
    }

    #[test]
    fn a_curve_across_one_edge_changes_the_outline_and_keeps_one_slab() {
        let circle = Curve::circle([6000.0, 2000.0, 0.0], 1000.0).unwrap();
        let doc = subtract_with(circle);
        assert_eq!(slabs(&doc).len(), 1);
        assert!(slabs(&doc)[0].inputs.keys().all(|k| !k.starts_with("hole")));
    }

    #[test]
    fn a_curve_that_covers_the_slab_uses_it_up() {
        let circle = Curve::circle([3000.0, 2000.0, 0.0], 20000.0).unwrap();
        let doc = subtract_with(circle);
        assert!(slabs(&doc).is_empty(), "a slab wholly used up is removed");
    }

    fn slab_ids(doc: &Document) -> Vec<u64> {
        doc.state()
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, Shape::Opo(x) if x.opo_type == SLAB_TYPE))
            .map(|o| o.id)
            .collect()
    }

    fn cut_once(doc: &mut Document, command: &str, slab: u64, curve: u64) {
        let mut processor = crate::Processor::default();
        processor.submit(doc, command);
        doc.select(&[slab]);
        processor.submit(doc, "");
        doc.select(&[curve]);
        processor.submit(doc, "");
    }

    fn holes_of(object: &OpoObject) -> usize {
        object
            .inputs
            .keys()
            .filter(|k| k.starts_with("hole"))
            .count()
    }

    #[test]
    fn slab_add_joins_an_overlapping_curve_and_refuses_one_apart() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = slab_ids(&doc)[0];
        let over = doc.add(Curve::circle([6000.0, 2000.0, 0.0], 1000.0).unwrap());
        cut_once(&mut doc, "slabadd", slab, over);
        let grown = slabs(&doc);
        assert_eq!(grown.len(), 1);
        let widest = grown[0].inputs["boundary"]
            .iter()
            .fold(0.0_f64, |m, p| m.max(p[0]));
        assert!(widest > 6000.5, "the slab grew past its edge");
        let apart = doc.add(Curve::circle([20000.0, 2000.0, 0.0], 1000.0).unwrap());
        let id = slab_ids(&doc)[0];
        cut_once(&mut doc, "slabadd", id, apart);
        assert_eq!(
            slabs(&doc).len(),
            1,
            "a curve apart from the slab changes nothing"
        );
    }

    #[test]
    fn a_hole_stays_in_the_half_it_lies_in_and_a_cut_through_it_opens_it() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = slab_ids(&doc)[0];
        let hole = doc.add(Curve::circle([1500.0, 2000.0, 0.0], 500.0).unwrap());
        cut_once(&mut doc, "slabsubtract", slab, hole);
        let slab = slab_ids(&doc)[0];
        let strip = doc.add(
            Curve::polyline(
                vec![
                    [4000.0, -1000.0, 0.0],
                    [5000.0, -1000.0, 0.0],
                    [5000.0, 5000.0, 0.0],
                    [4000.0, 5000.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        cut_once(&mut doc, "slabsubtract", slab, strip);
        let halves = slabs(&doc);
        assert_eq!(halves.len(), 2);
        assert_eq!(
            halves.iter().map(holes_of).sum::<usize>(),
            1,
            "the hole stays"
        );
        let across = doc.add(
            Curve::polyline(
                vec![
                    [1000.0, -1000.0, 0.0],
                    [2000.0, -1000.0, 0.0],
                    [2000.0, 5000.0, 0.0],
                    [1000.0, 5000.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        let left = slab_ids(&doc)
            .into_iter()
            .find(|&id| doc.opo_object(id).is_some_and(|o| holes_of(o) == 1))
            .expect("the half with the hole");
        cut_once(&mut doc, "slabsubtract", left, across);
        assert!(
            slabs(&doc).iter().all(|o| holes_of(o) == 0),
            "a cut through the hole opens it"
        );
    }

    #[test]
    fn a_metre_model_cuts_a_hole_at_metre_sizes() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        run(&mut doc, &["slab", "0,0", "6,0", "6,4", "0,4", ""]);
        let slab = slab_ids(&doc)[0];
        let hole = doc.add(Curve::circle([3000.0, 2000.0, 0.0], 500.0).unwrap());
        cut_once(&mut doc, "slabsubtract", slab, hole);
        assert_eq!(slabs(&doc).iter().map(holes_of).sum::<usize>(), 1);
    }

    #[test]
    fn slab_subtract_cuts_a_hole_for_a_circle_inside_and_says_so() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = doc.state().objects.last().expect("the slab").id;
        let inside = doc.add(Curve::circle([3000.0, 2000.0, 0.0], 500.0).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slabsubtract");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        doc.select(&[inside]);
        processor.submit(&mut doc, "");
        let holes = slabs(&doc)[0]
            .inputs
            .keys()
            .filter(|k| k.starts_with("hole"))
            .count();
        assert_eq!(holes, 1);
    }
}
