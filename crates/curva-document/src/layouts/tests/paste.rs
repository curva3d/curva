use super::*;

/// A sheet on `source`, another file's document, numbered `number` and titled `title`, with two lines on it.
fn foreign_sheet(source: &mut Document, number: &str, title: &str) -> u64 {
    let id = source.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
    source.set_layout_text(id, crate::layout_folders::NUMBER, number);
    source.set_layout_text(id, "Title", title);
    source.set_space(Some(id));
    source.add(line());
    source.add(Curve::line([0.0, 20.0, 0.0], [10.0, 20.0, 0.0]).unwrap());
    source.set_space(None);
    id
}

#[test]
fn a_sheet_pasted_from_another_file_is_one_new_sheet_with_the_next_number() {
    let mut doc = Document::default();
    let plan = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_layout_text(plan, crate::layout_folders::NUMBER, "A-101");
    let mut colleague = Document::default();
    let theirs = foreign_sheet(&mut colleague, "C-500", "Harbour ground floor");

    let pasted = doc.paste_sheet(&colleague, theirs, None).unwrap();

    assert_eq!(doc.layouts().len(), 2);
    let sheet = doc.layout(pasted).unwrap();
    assert_eq!(sheet.number(), Some("A-102"), "the set's series, not C-500");
    assert_eq!(sheet.name, "Plan 2");
    assert_eq!(
        sheet.user_text.get("Title").map(String::as_str),
        Some("Harbour ground floor")
    );
    assert!(!sheet.is_template());
    assert_eq!(doc.layout(plan).unwrap().number(), Some("A-101"));
    let on_it = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.space == Some(pasted))
        .count();
    assert_eq!(on_it, 2, "both lines come over");
    assert_eq!(
        doc.state()
            .objects
            .iter()
            .filter(|o| o.space == Some(plan))
            .count(),
        0
    );
    assert_eq!(
        colleague.layouts().len(),
        1,
        "the other file is not changed"
    );
}

#[test]
fn each_change_to_the_sheet_set_is_one_undo_step_that_restores_it() {
    let (mut doc, ids) = six_sheets();
    let (plan_1, plan_2, plan_3, section, elevation) = (ids[1], ids[2], ids[3], ids[4], ids[5]);

    let before = doc.state().clone();
    assert!(doc.set_template(section, true));
    doc.record_change(before.clone());
    assert!(doc.undo());
    assert_eq!(*doc.state(), before, "marking a template");

    doc.set_space(Some(plan_1));
    let frame = frame_at(&mut doc, 10.0);
    doc.add_detail(plan_1, top_detail(frame, 0.02));
    doc.set_space(None);
    let before = doc.state().clone();
    assert!(doc.move_detail(frame, plan_2));
    doc.record_change(before.clone());
    assert!(doc.undo());
    assert_eq!(*doc.state(), before, "moving a detail");

    let before = doc.state().clone();
    assert!(doc.step_layout(elevation, false));
    doc.record_change(before.clone());
    assert!(doc.undo());
    assert_eq!(*doc.state(), before, "reordering");

    assert!(doc.set_template(plan_3, true));
    let before = doc.state().clone();
    let made = doc.new_from_template(plan_3, None).unwrap();
    doc.record_change(before.clone());
    assert!(doc.undo());
    assert_eq!(*doc.state(), before, "a sheet from a template");
    assert!(doc.layout(made).is_none());

    let mut colleague = Document::default();
    let theirs = foreign_sheet(&mut colleague, "C-500", "Harbour");
    let before = doc.state().clone();
    let pasted = doc.paste_sheet(&colleague, theirs, None).unwrap();
    doc.record_change(before.clone());
    assert!(doc.layout(pasted).is_some());
    assert!(doc.undo());
    assert_eq!(*doc.state(), before, "a sheet pasted from another file");
}

#[test]
fn a_print_mark_is_not_taken_back_by_undo() {
    let (mut doc, ids) = six_sheets();
    let plan = ids[1];
    let before = doc.state().clone();
    assert!(doc.set_layout_text(plan, "Drawn", "AN"));
    doc.record_change(before);
    assert!(doc.mark_sheet_printed(plan));
    let stamp = doc.layout(plan).unwrap().printed_stamp;
    assert!(stamp.is_some());

    assert!(doc.undo());
    let sheet = doc.layout(plan).unwrap();
    assert_eq!(sheet.user_text.get("Drawn"), None, "the change is undone");
    assert_eq!(sheet.printed_stamp, stamp, "the print stays marked");
    assert!(
        doc.sheet_changed_since_print(plan),
        "what is on the sheet is not what was printed"
    );
}

#[test]
fn a_set_with_templates_moved_details_a_reorder_a_print_and_a_paste_reads_back_equal() {
    let (mut doc, ids) = six_sheets();
    let (plan_1, plan_2, section, elevation) = (ids[1], ids[2], ids[4], ids[5]);
    assert!(doc.set_template(section, true));
    doc.set_space(Some(plan_1));
    let frame = frame_at(&mut doc, 10.0);
    doc.add_detail(plan_1, top_detail(frame, 0.02));
    doc.set_space(None);
    assert!(doc.move_detail(frame, plan_2));
    assert!(doc.step_layout(elevation, false));
    assert!(doc.mark_sheet_printed(plan_2));
    let mut colleague = Document::default();
    let theirs = foreign_sheet(&mut colleague, "C-500", "Harbour");
    assert!(doc.paste_sheet(&colleague, theirs, None).is_some());

    let text = serde_json::to_string(doc.state()).unwrap();
    let back: crate::State = serde_json::from_str(&text).unwrap();
    assert_eq!(back, *doc.state());
    assert_eq!(serde_json::to_string(&back).unwrap(), text);
    assert_eq!(order(&doc).len(), 7);
    assert_eq!(
        back.layouts.iter().map(|l| l.id).collect::<Vec<u64>>(),
        order(&doc)
    );
    assert!(back.layouts.iter().any(crate::layouts::Layout::is_template));
    assert!(back.layouts.iter().any(|l| l.printed_stamp.is_some()));
    assert_eq!(
        back.layouts
            .iter()
            .filter(|l| !l.details.is_empty())
            .count(),
        1
    );
}

#[test]
fn a_sheet_copied_and_pasted_in_the_same_file_is_one_new_sheet_after_it_with_the_next_number() {
    let (mut doc, plan, section, elevation) = three_sheets();
    doc.set_layout_text(plan, crate::layout_folders::NUMBER, "A-101");
    doc.set_layout_text(section, crate::layout_folders::NUMBER, "A-102");
    doc.set_layout_text(elevation, crate::layout_folders::NUMBER, "A-103");

    let copy = doc.duplicate_sheet_after(plan, plan).unwrap();

    assert_eq!(order(&doc), vec![plan, copy, section, elevation]);
    let sheet = doc.layout(copy).unwrap();
    assert_eq!(
        sheet.number(),
        Some("A-104"),
        "the next number of the series"
    );
    assert_eq!(sheet.name, "Plan 2");
    assert_eq!(doc.layouts().len(), 4, "one new sheet, no other change");
    assert_eq!(doc.layout(plan).unwrap().number(), Some("A-101"));
}

#[test]
fn a_sheet_kept_on_a_clipboard_keeps_its_layers_and_pastes_into_another_file() {
    let mut source = Document::default();
    let walls = source.add_layer("Walls".to_owned());
    let plan = source.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
    source.set_current_layer(walls);
    source.set_space(Some(plan));
    source.add(line());
    source.set_space(None);

    let clip = source.sheet_copy(plan).unwrap();
    assert_eq!(
        clip.state().layer(walls).map(|l| l.name.as_str()),
        Some("Walls"),
        "the clipboard keeps the layers the sheet's objects use"
    );

    let mut doc = Document::default();
    let walls_here = doc.add_layer("Walls".to_owned());
    let here = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
    let pasted = doc.paste_sheet_after(&clip, plan, here).unwrap();
    assert_eq!(order(&doc), vec![here, pasted]);
    let object = doc
        .state()
        .objects
        .iter()
        .find(|o| o.space == Some(pasted))
        .unwrap();
    assert_eq!(
        object.layer, walls_here,
        "mapped to this file's layer of that name"
    );
}

#[test]
fn a_sheet_pasted_from_a_copy_made_before_a_change_has_the_state_it_had_at_copy() {
    let mut doc = Document::default();
    let plan = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(plan));
    doc.add(line());
    doc.set_space(None);
    let clip = doc.sheet_copy(plan).unwrap();
    let on_plan_at_copy = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.space == Some(plan))
        .count();

    doc.set_space(Some(plan));
    doc.add_annotation(Annotation::Text(Text {
        content: "Added after copy".to_owned(),
        ..index_corner()
    }));
    doc.set_space(None);

    let pasted = doc.paste_sheet_after(&clip, plan, plan).unwrap();

    let on_pasted: Vec<_> = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.space == Some(pasted))
        .collect();
    assert_eq!(
        on_pasted.len(),
        on_plan_at_copy,
        "the pasted sheet has the objects it had at Copy"
    );
    assert!(
        on_pasted.iter().all(|o| !matches!(
            &o.shape,
            Shape::Annotation(Annotation::Text(text)) if text.content == "Added after copy"
        )),
        "the text added after Copy is not on the pasted sheet"
    );
    let on_plan_now = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.space == Some(plan))
        .count();
    assert_eq!(
        on_plan_now,
        on_plan_at_copy + 1,
        "the original keeps its text"
    );
}
