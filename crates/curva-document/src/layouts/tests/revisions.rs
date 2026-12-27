use super::*;

/// A sheet with one revision, and a revision table on it listing that sheet's revisions.
fn sheet_with_revision_table() -> (Document, u64) {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
    doc.add_revision(
        sheet,
        crate::sheet::Revision {
            mark: "A".to_owned(),
            date: "01.12.2026".to_owned(),
            description: "Issued".to_owned(),
            by: "LV".to_owned(),
        },
    );
    doc.set_space(Some(sheet));
    doc.add_annotation(Annotation::Table(Table {
        at: index_corner(),
        kind: TableKind::Revisions(sheet),
        headings: Vec::new(),
        title: None,
        unnamed: None,
        width: None,
    }));
    doc.set_space(None);
    (doc, sheet)
}

/// Each revision table on sheet `id`, with its kind and its rows.
fn revision_tables(doc: &Document, id: u64) -> Vec<(TableKind, Vec<Vec<String>>)> {
    doc.state()
        .objects
        .iter()
        .filter(|o| o.space == Some(id))
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Table(table)) => {
                Some((table.kind, table_rows(table, doc.state())))
            }
            _ => None,
        })
        .collect()
}

/// The row a revision table shows for revision `mark`, dated `date`, with the test's description and initials.
fn revision_row(mark: &str, date: &str) -> Vec<String> {
    vec![
        mark.to_owned(),
        date.to_owned(),
        "Issued".to_owned(),
        "LV".to_owned(),
    ]
}

/// Asserts that copy `copy` of sheet `sheet` lists its own revisions, and that a revision added to the copy
/// shows on the copy only.
fn assert_copy_lists_its_own_revisions(doc: &mut Document, sheet: u64, copy: u64) {
    let copied = revision_tables(doc, copy);
    assert_eq!(copied.len(), 1);
    assert_eq!(copied[0].0, TableKind::Revisions(copy));
    assert_eq!(copied[0].1, vec![revision_row("A", "01.12.2026")]);
    doc.add_revision(
        copy,
        crate::sheet::Revision {
            mark: "B".to_owned(),
            date: "14.12.2026".to_owned(),
            description: "Issued".to_owned(),
            by: "LV".to_owned(),
        },
    );
    let copied = revision_tables(doc, copy);
    assert_eq!(
        copied[0].1,
        vec![
            revision_row("A", "01.12.2026"),
            revision_row("B", "14.12.2026")
        ]
    );
    let original = revision_tables(doc, sheet);
    assert_eq!(original.len(), 1);
    assert_eq!(original[0].0, TableKind::Revisions(sheet));
    assert_eq!(original[0].1, vec![revision_row("A", "01.12.2026")]);
}

#[test]
fn a_copied_sheets_revision_table_lists_the_copy_and_not_the_original() {
    let (mut doc, sheet) = sheet_with_revision_table();
    let copy = doc.copy_layout(sheet, "Copy".to_owned()).unwrap();
    assert_copy_lists_its_own_revisions(&mut doc, sheet, copy);
}

#[test]
fn a_duplicated_sheets_revision_table_lists_the_copy_and_not_the_original() {
    let (mut doc, sheet) = sheet_with_revision_table();
    let copy = doc.duplicate_layout(sheet, "Copy".to_owned()).unwrap();
    assert_copy_lists_its_own_revisions(&mut doc, sheet, copy);
}
