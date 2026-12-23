//! A detail keeps its own view through a `.3dm` file (spec `layouts-and-views-panels.md` §2.3):
//! each detail's frame carries its view's id and the view keeps its id too, so after a file is
//! saved and opened again, each detail still follows its own view.

use curva_document::layouts::{Detail, paper_size};
use curva_document::{Document, SavedView, Shape};
use curva_kernel::Curve;

fn view(name: &str, target: [f64; 3]) -> SavedView {
    SavedView {
        shadows: None,
        id: 0,
        name: name.to_owned(),
        kind: "Top".to_owned(),
        target,
        yaw: 0.0,
        pitch: 0.0,
        distance: 5.0,
        axes: None,
        parallel: true,
        lens: None,
        style: None,
        hidden_layers: None,
        sun: None,
        locked: false,
        folder: None,
        scale: Some(0.02),
        look: None,
        display: None,
    }
}

fn through_a_file(doc: &Document) -> Document {
    let (model, report) = curva_3dm::export::export_document(doc, None);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let bytes = curva_3dm::write::write(&model);
    curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap()).0
}

#[test]
fn each_detail_still_follows_its_own_view_after_a_3dm_round_trip() {
    let mut doc = Document::default();
    doc.save_view(view("One", [1.0, 0.0, 0.0]));
    doc.save_view(view("Two", [2.0, 0.0, 0.0]));
    let one = doc.saved_view("One").unwrap().id;
    let two = doc.saved_view("Two").unwrap().id;
    let mut frames = Vec::new();
    for (name, view_id) in [("A", one), ("B", two)] {
        let sheet = doc.add_layout(name.to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let line = Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap();
        let frame = doc.add_shape(Shape::Curve(line));
        doc.set_space(None);
        doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 5.0,
                scale: Some(0.02),
                display: "Shaded".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        assert!(doc.link_detail_to_view(frame, Some(view_id)));
        frames.push(frame);
    }
    let mut back = through_a_file(&doc);
    assert_eq!(back.detail_view(frames[0]).unwrap().name, "One");
    assert_eq!(back.detail_view(frames[1]).unwrap().name, "Two");
    back.save_view(view("One", [9.0, 0.0, 0.0]));
    assert_eq!(back.detail_view(frames[0]).unwrap().target, [9.0, 0.0, 0.0]);
    assert_eq!(back.detail_view(frames[1]).unwrap().target, [2.0, 0.0, 0.0]);
}

#[test]
fn a_template_is_a_page_in_a_3dm_file_and_comes_back_as_a_template() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Title".to_owned(), paper_size("A3").unwrap(), true);
    assert!(doc.set_template(sheet, true));
    let back = through_a_file(&doc);
    assert_eq!(back.layouts().len(), 1, "the template is written as a page");
    assert!(back.layouts()[0].is_template(), "its mark comes back");
    assert!(back.sheets().is_empty(), "and it is still not a sheet");
}
