use super::*;

/// The numbers in the order the sheets are in.
fn numbers_in_order(doc: &Document) -> Vec<String> {
    doc.layouts()
        .iter()
        .map(|layout| layout.number().unwrap_or("").to_owned())
        .collect()
}

/// The (number, name) rows of the sheet index on the cover, read from the cover's table.
fn index_rows(doc: &Document, cover: u64) -> Vec<(String, String)> {
    let table = doc
        .state()
        .objects
        .iter()
        .filter(|object| object.space == Some(cover))
        .find_map(|object| match &object.shape {
            Shape::Annotation(Annotation::Table(table)) => Some(table.clone()),
            _ => None,
        })
        .expect("the cover has a sheet index");
    table_rows(&table, doc.state())
        .into_iter()
        .map(|row| (row[0].clone(), row[1].clone()))
        .collect()
}

fn row(number: &str, name: &str) -> (String, String) {
    (number.to_owned(), name.to_owned())
}

#[test]
fn a_reorder_keeps_the_numbers_and_the_cover_index_follows() {
    let (mut doc, ids) = six_sheets();
    let (cover, plan_1, plan_2, plan_3, section, elevation) =
        (ids[0], ids[1], ids[2], ids[3], ids[4], ids[5]);
    assert_eq!(
        index_rows(&doc, cover)[..2],
        [row("A-101", "Cover"), row("A-102", "Plan 1")]
    );
    // The elevation moves up past the section: the numbers stay with the sheets they were issued to.
    assert!(doc.step_layout(elevation, false));
    assert_eq!(
        order(&doc),
        vec![cover, plan_1, plan_2, plan_3, elevation, section]
    );
    assert_eq!(
        numbers_in_order(&doc),
        vec!["A-101", "A-102", "A-103", "A-104", "A-106", "A-105"],
        "a move does not renumber"
    );
    assert!(!doc.numbers_follow_order());
    assert_eq!(index_rows(&doc, cover)[4], row("A-106", "Elevation"));
    assert_eq!(index_rows(&doc, cover)[5], row("A-105", "Section"));
    // The section moves to second place: its number stays, and the index shows the new order.
    doc.move_layout(section, 1);
    assert_eq!(
        order(&doc),
        vec![cover, section, plan_1, plan_2, plan_3, elevation]
    );
    assert_eq!(
        index_rows(&doc, cover),
        vec![
            row("A-101", "Cover"),
            row("A-105", "Section"),
            row("A-102", "Plan 1"),
            row("A-103", "Plan 2"),
            row("A-104", "Plan 3"),
            row("A-106", "Elevation"),
        ]
    );
}

#[test]
fn renumbering_after_a_move_gives_the_numbers_in_the_new_order() {
    let (mut doc, ids) = six_sheets();
    let (cover, plan_1, plan_2, plan_3, section, elevation) =
        (ids[0], ids[1], ids[2], ids[3], ids[4], ids[5]);
    doc.move_layout(section, 1);
    assert!(!doc.numbers_follow_order());
    // The renumber action: the same numbering NumberSheets runs, in the panel's order.
    assert_eq!(doc.number_in_panel_order("A-", 101), 6);
    assert!(doc.numbers_follow_order());
    assert_eq!(
        order(&doc),
        vec![cover, section, plan_1, plan_2, plan_3, elevation]
    );
    assert_eq!(
        numbers_in_order(&doc),
        vec!["A-101", "A-102", "A-103", "A-104", "A-105", "A-106"]
    );
    assert_eq!(
        index_rows(&doc, cover)[1],
        row("A-102", "Section"),
        "the index follows the renumbered sheets"
    );
}

#[test]
fn a_sheet_numbered_by_hand_is_not_renumbered_by_a_reorder() {
    let (mut doc, ids) = six_sheets();
    let (plan_2, elevation) = (ids[2], ids[5]);
    doc.set_layout_text(plan_2, crate::layout_folders::NUMBER, "B-7");
    assert!(doc.step_layout(elevation, false));
    assert_eq!(
        numbers_in_order(&doc),
        vec!["A-101", "A-102", "B-7", "A-104", "A-106", "A-105"],
        "the series is broken, so the numbers stay"
    );
}

#[test]
fn numbering_from_the_largest_number_does_not_overflow() {
    let mut doc = Document::default();
    for name in ["Cover", "Plan", "Section"] {
        doc.add_layout(name.to_owned(), paper_size("A3").unwrap(), true);
    }
    // A typed first number can saturate to u64::MAX; numbering from just below it must not panic.
    assert_eq!(doc.number_in_panel_order("A-", u64::MAX - 1), 3);
    assert_eq!(
        numbers_in_order(&doc),
        vec![
            format!("A-{}", u64::MAX - 1),
            format!("A-{}", u64::MAX),
            format!("A-{}", u64::MAX),
        ]
    );
    assert!(doc.number_series().is_some());
}
