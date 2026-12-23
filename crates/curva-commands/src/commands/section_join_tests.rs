//! Cut faces of touching solids in one plane: one outline when the solids share a section style
//! and a drawn colour, two when a style differs or they are apart (step 3). Written, not run.

use crate::commands::run;
use curva_document::Document;
use curva_document::clipping::{PlaneCut, SectionFill};
use curva_document::cutting::sections;
use curva_document::section::SectionStyle;

/// The plane z = 1.5 keeping the side above, through the boxes made below (0 to 3 high).
fn cut() -> PlaneCut {
    PlaneCut {
        frame: 0,
        origin: [0.0, 0.0, 1.5],
        keep: [0.0, 0.0, 1.0],
        section: SectionFill::Solid([1.0, 0.0, 0.0]),
    }
}

fn grey(fill: [f32; 3]) -> SectionStyle {
    SectionStyle {
        fill: SectionFill::Solid(fill),
        hatch: None,
    }
}

/// The ids of the objects made so far, in order.
fn ids(doc: &Document) -> Vec<u64> {
    doc.state().objects.iter().map(|o| o.id).collect()
}

#[test]
fn touching_boxes_of_one_style_and_colour_cut_as_one_outline() {
    let mut doc = Document::default();
    run(&mut doc, &["box", "0,0", "2,2", "3"]);
    run(&mut doc, &["box", "2,0", "4,2", "3"]);
    let both = ids(&doc);
    doc.set_section_style(&both, Some(grey([0.5, 0.5, 0.5])));
    let cuts = sections(doc.state(), &[cut()], |_| true);
    assert_eq!(cuts.len(), 1, "the shared edge leaves no line");
    assert_eq!(cuts[0].loops.len(), 1, "one outer outline");
}

#[test]
fn touching_boxes_with_different_styles_stay_two() {
    let mut doc = Document::default();
    run(&mut doc, &["box", "0,0", "2,2", "3"]);
    run(&mut doc, &["box", "2,0", "4,2", "3"]);
    let all = ids(&doc);
    doc.set_section_style(&all[..1], Some(grey([0.5, 0.5, 0.5])));
    doc.set_section_style(&all[1..], Some(grey([0.0, 1.0, 0.0])));
    let cuts = sections(doc.state(), &[cut()], |_| true);
    assert_eq!(cuts.len(), 2, "a different style keeps its line");
}

#[test]
fn boxes_of_one_style_apart_stay_two() {
    let mut doc = Document::default();
    run(&mut doc, &["box", "0,0", "2,2", "3"]);
    run(&mut doc, &["box", "10,0", "12,2", "3"]);
    let both = ids(&doc);
    doc.set_section_style(&both, Some(grey([0.5, 0.5, 0.5])));
    let cuts = sections(doc.state(), &[cut()], |_| true);
    assert_eq!(cuts.len(), 2, "boxes apart stay apart");
}
