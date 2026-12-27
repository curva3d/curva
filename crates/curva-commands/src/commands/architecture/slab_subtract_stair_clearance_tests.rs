use crate::commands::run;
use curva_document::Document;

#[test]
fn the_slab_gets_a_hole_where_the_stair_needs_head_room() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "0,0", "4500,0", ""]);
    let stair = doc.state().objects.last().expect("the stair").id;
    // The floor above: its top at 3 m, 290 thick as OPO's slab is.
    run(
        &mut doc,
        &[
            "slab",
            "-500,-2000,3000",
            "6000,-2000,3000",
            "6000,2000,3000",
            "-500,2000,3000",
            "",
            "",
        ],
    );
    let slab = doc.state().objects.last().expect("the slab").id;
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "slabsubtractstairclearance");
    doc.select(&[slab]);
    processor.submit(&mut doc, "");
    doc.select(&[stair]);
    processor.submit(&mut doc, "");
    let (lo, hi) = hole_span(&doc, slab);
    let cut = doc.opo_object(slab).expect("the slab");
    // Underside at 2710: treads above 610 mm, from the fourth (964 mm along: 3 of 14 treads of 4500 / 14 mm).
    assert!(
        (lo - 964.29).abs() < 1.0 && (hi - 4500.0).abs() < 1.0,
        "{lo} {hi}"
    );
    assert!(cut.built.is_some(), "the slab is built again with its hole");
}

/// The x span of the slab's first hole, in millimetres, as the stair makes it now.
fn hole_span(doc: &Document, slab: u64) -> (f64, f64) {
    let unit = doc.state().unit.millimetres();
    let cut = doc.opo_object(slab).expect("the slab");
    let holes = curva_architecture::slabs::stair_holes(doc, cut, unit).expect("the holes");
    holes[0].iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
        (lo.min(p[0]), hi.max(p[0]))
    })
}

#[test]
fn the_hole_follows_its_stair_when_the_stair_moves() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "0,0", "4500,0", ""]);
    let stair = doc.state().objects.last().expect("the stair").id;
    run(
        &mut doc,
        &[
            "slab",
            "-500,-2000,3000",
            "6000,-2000,3000",
            "6000,2000,3000",
            "-500,2000,3000",
            "",
            "",
        ],
    );
    let slab = doc.state().objects.last().expect("the slab").id;
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "slabsubtractstairclearance");
    doc.select(&[slab]);
    processor.submit(&mut doc, "");
    doc.select(&[stair]);
    processor.submit(&mut doc, "");
    let before = hole_span(&doc, slab);
    doc.translate(&[stair], [1000.0, 0.0, 0.0]);
    let after = hole_span(&doc, slab);
    assert!(
        (after.1 - before.1 - 1000.0).abs() < 1.0,
        "the hole moved with the stair: {before:?} {after:?}"
    );
}

#[test]
fn something_that_is_not_a_slab_is_refused() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "0,0", "4500,0", ""]);
    let stair = doc.state().objects.last().expect("the stair").id;
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "slabsubtractstairclearance");
    doc.select(&[stair]);
    processor.submit(&mut doc, "");
    doc.select(&[stair]);
    processor.submit(&mut doc, "");
    assert!(
        !doc.opo_object(stair)
            .expect("the stair")
            .inputs
            .contains_key("hole 0")
    );
}
