use super::*;
use crate::Shape;
use crate::annotation::{Annotation, AnnotationStyle, Text, TextAlign};
use crate::sheet::{NorthArrow, ScaleBar, Table, TableKind, table_rows};
use curva_kernel::Curve;

mod annotations;
mod details;
mod numbering;
mod paste;
mod revisions;
mod sheets;

/// Three sheets, Plan, Section and Elevation, in that order.
fn three_sheets() -> (Document, u64, u64, u64) {
    let mut doc = Document::default();
    let paper = || paper_size("A3").unwrap();
    let plan = doc.add_layout("Plan".to_owned(), paper(), true);
    let section = doc.add_layout("Section".to_owned(), paper(), true);
    let elevation = doc.add_layout("Elevation".to_owned(), paper(), true);
    (doc, plan, section, elevation)
}

fn order(doc: &Document) -> Vec<u64> {
    doc.layouts().iter().map(|layout| layout.id).collect()
}

fn group_of(doc: &Document, id: u64) -> Option<u64> {
    doc.state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .and_then(|o| o.group)
}

fn groups_on(doc: &Document, space: u64) -> Vec<Option<u64>> {
    doc.state()
        .objects
        .iter()
        .filter(|o| o.space == Some(space))
        .map(|o| o.group)
        .collect()
}

fn line() -> Curve {
    Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap()
}

/// A detail that looks down on the model's centre, drawn in the frame `frame`, at `scale`.
fn top_detail(frame: u64, scale: f64) -> Detail {
    Detail {
        frame,
        projection: "Top".to_owned(),
        target: [5_000.0, 2_500.0, 0.0],
        distance: 200.0,
        scale: Some(scale),
        display: "Wireframe".to_owned(),
        locked: false,
        hidden_layers: Vec::new(),
        look: None,
    }
}

/// A 90 by 70 mm rectangle on the sheet, its low corner at `x`.
fn frame_at(doc: &mut Document, x: f64) -> u64 {
    doc.add(
        Curve::polyline(
            vec![
                [x, 10.0, 0.0],
                [x + 90.0, 10.0, 0.0],
                [x + 90.0, 80.0, 0.0],
                [x, 80.0, 0.0],
            ],
            true,
        )
        .unwrap(),
    )
}

/// A saved view looking down, as the named-view command saves one.
fn top_view(name: &str) -> crate::SavedView {
    crate::SavedView {
        name: name.to_owned(),
        kind: "Top".to_owned(),
        target: [5_000.0, 2_500.0, 0.0],
        yaw: 0.0,
        pitch: 0.0,
        distance: 200.0,
        axes: None,
        parallel: true,
        lens: None,
        style: None,
        hidden_layers: None,
        sun: None,
        locked: false,
    }
}

/// A sheet index's corner on a sheet: its words are not used.
fn index_corner() -> Text {
    Text {
        content: String::new(),
        origin: [10.0, 20.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 3.5,
        font: None,
        align: TextAlign::Left,
        style: 0,
    }
}

/// Six sheets in order (cover, three plans, a section, an elevation), numbered A-101 to A-106 as
/// they are listed, with a sheet index on the cover. Returns the ids: cover, the plans, section, elevation.
fn six_sheets() -> (Document, Vec<u64>) {
    let mut doc = Document::default();
    let paper = || paper_size("A3").unwrap();
    let names = [
        "Cover",
        "Plan 1",
        "Plan 2",
        "Plan 3",
        "Section",
        "Elevation",
    ];
    let ids: Vec<u64> = names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let id = doc.add_layout((*name).to_owned(), paper(), true);
            doc.set_layout_text(
                id,
                crate::layout_folders::NUMBER,
                &format!("A-{}", 101 + index),
            );
            id
        })
        .collect();
    doc.set_space(Some(ids[0]));
    doc.add_annotation(Annotation::Table(Table {
        at: index_corner(),
        kind: TableKind::SheetIndex,
        headings: vec![
            "No.".into(),
            "Sheet".into(),
            "Title".into(),
            "Scale".into(),
            "Date".into(),
        ],
        title: Some("Sheet index".into()),
        width: None,
        unnamed: None,
    }));
    doc.set_space(None);
    (doc, ids)
}
