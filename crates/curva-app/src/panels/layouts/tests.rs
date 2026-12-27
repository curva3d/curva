//! Tests of the Layouts panel.

use super::*;
use curva_document::layouts::PaperUnit;

#[test]
fn print_takes_a_layout_or_a_folders_layouts() {
    let mut doc = Document::default();
    let [a, b, c] = ["A", "B", "C"].map(|name| {
        doc.add_layout_sized(name.to_owned(), [297.0, 210.0], PaperUnit::Millimetres)
    });
    let folder = doc.add_layout_folder("Set");
    doc.place_layout(a, Some(&folder), None);
    doc.place_layout(c, Some(&folder), None);
    assert_eq!(layouts_of(&doc, &Row::Layout(b)), [b]);
    let mut in_folder = layouts_of(&doc, &Row::Folder(folder));
    in_folder.sort_unstable();
    assert_eq!(in_folder, [a, c]);
}
}
