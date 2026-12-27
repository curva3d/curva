use super::{SECTION_DEPTH, SECTION_KIND, SECTION_REFERENCE, SECTION_VIEWER};
use crate::commands::run;
use curva_document::Document;

fn text_of(doc: &Document, key: &str) -> Option<String> {
    doc.state()
        .objects
        .last()
        .and_then(|o| o.user_text.get(key).cloned())
}

#[test]
fn a_section_line_keeps_its_reference_depth_and_viewer_side() {
    let mut doc = Document::default();
    // A line along +X, the viewer below it (to its right going along), the reference "A".
    run(
        &mut doc,
        &["sectionline", "0,0", "4000,0", "", "2000,-3000", "A"],
    );
    assert_eq!(doc.state().objects.len(), 1);
    assert_eq!(text_of(&doc, SECTION_KIND).as_deref(), Some("section"));
    assert_eq!(text_of(&doc, SECTION_REFERENCE).as_deref(), Some("A"));
    assert_eq!(text_of(&doc, SECTION_VIEWER).as_deref(), Some("right"));
    assert_eq!(text_of(&doc, SECTION_DEPTH).as_deref(), Some("5000"));
}

#[test]
fn reverse_puts_the_viewer_on_the_other_side_and_depth_sets_the_look() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "sectionline",
            "depth",
            "8000",
            "reverse",
            "0,0",
            "4000,0",
            "",
            "2000,-3000",
            "",
        ],
    );
    assert_eq!(text_of(&doc, SECTION_VIEWER).as_deref(), Some("left"));
    assert_eq!(text_of(&doc, SECTION_DEPTH).as_deref(), Some("8000"));
    assert_eq!(text_of(&doc, SECTION_REFERENCE), None);
}

#[test]
fn a_jogged_section_line_is_one_polyline() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "sectionline",
            "0,0",
            "2000,0",
            "2000,1000",
            "4000,1000",
            "",
            "0,-500",
            "B",
        ],
    );
    assert_eq!(doc.state().objects.len(), 1);
    assert_eq!(text_of(&doc, SECTION_VIEWER).as_deref(), Some("right"));
}
