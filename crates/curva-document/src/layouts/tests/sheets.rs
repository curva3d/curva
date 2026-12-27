use super::*;

#[test]
fn a_sheet_is_renamed_to_a_new_name_but_not_an_empty_or_used_one() {
    let (mut doc, plan, section, _) = three_sheets();
    assert_eq!(
        doc.layout_name_problem(plan, "   "),
        Some(NameProblem::Empty)
    );
    assert_eq!(
        doc.layout_name_problem(plan, " Section "),
        Some(NameProblem::Used)
    );
    assert_eq!(
        doc.layout_name_problem(plan, "Plan"),
        None,
        "a sheet keeps its own name"
    );
    assert_eq!(doc.layout_name_problem(section, "Plan 2"), None);
    let unnamed = doc.add_layout(String::new(), paper_size("A3").unwrap(), true);
    assert_eq!(doc.layout_name_problem(unnamed, ""), None);
    doc.rename_layout(plan, "Ground plan".to_owned());
    assert_eq!(
        doc.layout(plan).map(|l| l.name.as_str()),
        Some("Ground plan")
    );
}

#[test]
fn a_rename_and_a_move_are_undone() {
    let (mut doc, plan, section, elevation) = three_sheets();
    let before = doc.state().clone();
    doc.rename_layout(plan, "Ground plan".to_owned());
    doc.record_change(before);
    assert!(doc.undo());
    assert_eq!(doc.layout(plan).map(|l| l.name.as_str()), Some("Plan"));
    let before = doc.state().clone();
    assert!(doc.step_layout(section, false));
    doc.record_change(before);
    assert_eq!(order(&doc), vec![section, plan, elevation]);
    assert!(doc.undo());
    assert_eq!(order(&doc), vec![plan, section, elevation]);
}

#[test]
fn a_sheet_moves_up_and_down_past_its_neighbour() {
    let (mut doc, plan, section, elevation) = three_sheets();
    assert!(
        !doc.can_move_layout(plan, false),
        "the first has nothing above"
    );
    assert!(doc.step_layout(elevation, false));
    assert_eq!(order(&doc), vec![plan, elevation, section]);
    assert!(doc.step_layout(plan, true));
    assert_eq!(order(&doc), vec![elevation, plan, section]);
    assert!(
        !doc.step_layout(section, true),
        "the last has nothing below"
    );
}

#[test]
fn a_sheet_moves_within_its_folder_and_print_follows_the_panel() {
    let mut doc = Document::default();
    let paper = || paper_size("A3").unwrap();
    let n1 = doc.add_layout("N1".to_owned(), paper(), true);
    let x1 = doc.add_layout("X1".to_owned(), paper(), true);
    let n2 = doc.add_layout("N2".to_owned(), paper(), true);
    doc.set_layout_text(x1, crate::layout_folders::FOLDER, "X");
    assert_eq!(order(&doc), vec![n1, x1, n2]);
    // The panel lists the unfiled sheets first, then folder X.
    assert_eq!(doc.panel_order(), vec![n1, n2, x1]);
    // N2 moves up past N1, the sheet beside it in the panel. X1 stays after them.
    assert!(doc.step_layout(n2, false));
    assert_eq!(doc.panel_order(), vec![n2, n1, x1]);
    assert_eq!(order(&doc), vec![n2, n1, x1], "the model follows the panel");
    assert_eq!(
        order(&doc),
        doc.panel_order(),
        "print and the index read the model order, which is the panel's"
    );
}

#[test]
fn a_sheet_moves_past_its_folder_neighbour_and_not_past_another_folder() {
    let mut doc = Document::default();
    let paper = || paper_size("A3").unwrap();
    let n1 = doc.add_layout("N1".to_owned(), paper(), true);
    let x1 = doc.add_layout("X1".to_owned(), paper(), true);
    let n2 = doc.add_layout("N2".to_owned(), paper(), true);
    let x2 = doc.add_layout("X2".to_owned(), paper(), true);
    doc.set_layout_text(x1, crate::layout_folders::FOLDER, "X");
    doc.set_layout_text(x2, crate::layout_folders::FOLDER, "X");
    assert_eq!(doc.panel_order(), vec![n1, n2, x1, x2]);
    // X2 moves up past X1 only, so the unfiled sheets keep their place.
    assert!(doc.step_layout(x2, false));
    assert_eq!(doc.panel_order(), vec![n1, n2, x2, x1]);
    assert_eq!(order(&doc), vec![n1, n2, x2, x1]);
    assert!(
        !doc.can_move_layout(x2, false),
        "X2 is first in its folder now, so nothing above it is in the folder"
    );
    assert_eq!(order(&doc), doc.panel_order());
}

#[test]
fn the_order_is_saved_and_kept_when_the_file_is_reopened() {
    let (mut doc, plan, section, elevation) = three_sheets();
    doc.step_layout(elevation, false);
    let text = serde_json::to_string(doc.state()).unwrap();
    let back: crate::State = serde_json::from_str(&text).unwrap();
    let reopened: Vec<u64> = back.layouts.iter().map(|layout| layout.id).collect();
    assert_eq!(reopened, vec![plan, elevation, section]);
}

#[test]
fn scales_are_read_in_every_usual_form() {
    let close = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-12);
    assert!(close(parse_scale("1:50"), 0.02));
    assert!(close(parse_scale("2:1"), 2.0));
    assert!(close(parse_scale("1/4\" = 1'-0\""), 0.25 / 12.0));
    assert!(close(parse_scale("1\" = 20'"), 1.0 / 240.0));
    assert_eq!(parse_scale("50"), None);
    assert_eq!(parse_scale("0:5"), None);
    assert_eq!(scale_text(0.02), "1:50");
    assert_eq!(scale_text(2.0), "2:1");
    assert_eq!(scale_text(1.0 / 240.0), "1:240");
}

#[test]
fn a_layout_cannot_be_renamed_to_nothing() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
    assert!(!doc.rename_layout(sheet, "   ".to_owned()));
    assert_eq!(doc.layout(sheet).unwrap().name, "Sheet");
    assert!(doc.rename_layout(sheet, "  Plan  ".to_owned()));
    assert_eq!(doc.layout(sheet).unwrap().name, "Plan");
}

#[test]
fn a_number_another_sheet_has_is_taken() {
    let mut doc = Document::default();
    let a = doc.add_layout("A".to_owned(), paper_size("A3").unwrap(), true);
    let b = doc.add_layout("B".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_layout_text(a, "Number", "A-01");
    doc.set_layout_text(b, "Number", "A-01");
    assert!(doc.number_taken(a));
    assert!(doc.number_taken(b));
    doc.set_layout_text(b, "Number", "A-02");
    assert!(!doc.number_taken(a));
    assert!(!doc.number_taken(b));
}

#[test]
fn deleting_a_sheet_takes_the_objects_on_it_and_no_others() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
    let square = || {
        Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
            ],
            true,
        )
        .unwrap()
    };
    doc.set_space(Some(sheet));
    let on_sheet = doc.add(square());
    doc.set_space(None);
    let in_model = doc.add(square());
    doc.delete_layout(sheet);
    assert!(doc.layout(sheet).is_none());
    assert!(doc.state().object(on_sheet).is_none());
    assert!(doc.state().object(in_model).is_some());
}

#[test]
fn a_copied_layout_keeps_its_details_on_the_copied_frames() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(sheet));
    let frame = doc.add(
        Curve::polyline(
            vec![
                [10.0, 10.0, 0.0],
                [100.0, 10.0, 0.0],
                [100.0, 80.0, 0.0],
                [10.0, 80.0, 0.0],
            ],
            true,
        )
        .unwrap(),
    );
    doc.add_detail(
        sheet,
        Detail {
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 100.0,
            scale: Some(0.02),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    assert_eq!(doc.details_on(sheet).len(), 1);
    assert_eq!(doc.details_on(sheet)[0].1, [[10.0, 10.0], [100.0, 80.0]]);
    let copy = doc.copy_layout(sheet, "Copy".to_owned()).unwrap();
    let copied = doc.details_on(copy);
    assert_eq!(copied.len(), 1);
    assert_ne!(copied[0].0.frame, frame);
    // A detail whose frame is deleted is gone.
    doc.remove(&[frame]);
    assert!(doc.details_on(sheet).is_empty());
}

#[test]
fn a_copied_group_becomes_its_own_group_among_the_copies_and_not_the_originals() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A4").unwrap(), false);
    doc.set_space(Some(sheet));
    let a = doc.add(line());
    let b = doc.add(line());
    let loose = doc.add(line());
    doc.group(&[a, b]);
    doc.set_space(None);
    let original = group_of(&doc, a).unwrap();
    assert_eq!(group_of(&doc, b), Some(original));
    let copy = doc.copy_layout(sheet, "Copy".to_owned()).unwrap();
    // The copies of a and b, then of the ungrouped line, in the order they were drawn.
    let copied = groups_on(&doc, copy);
    assert_eq!(copied.len(), 3);
    let (copy_a, copy_b) = (copied[0].unwrap(), copied[1].unwrap());
    assert_ne!(copy_a, original);
    assert_eq!(copy_a, copy_b);
    assert_eq!(copied[2], None);
    // The original's group still holds exactly a and b, and the loose line is still outside it.
    assert_eq!(group_of(&doc, a), Some(original));
    assert_eq!(group_of(&doc, b), Some(original));
    assert_eq!(group_of(&doc, loose), None);
    let members = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.group == Some(original))
        .count();
    assert_eq!(members, 2);
}

#[test]
fn a_layout_is_a_sheet_of_a_standard_size_either_way_round() {
    let mut doc = Document::default();
    let a3 = paper_size("a3").unwrap();
    let id = doc.add_layout("Plans".to_owned(), a3, true);
    let layout = doc.layout(id).unwrap();
    assert_eq!(layout.size, [420.0, 297.0]);
    assert_eq!(layout.paper_name(), Some("A3"));
    let tall = doc.add_layout("Detail".to_owned(), paper_size("ANSI B").unwrap(), false);
    assert_eq!(doc.layout(tall).unwrap().size, [11.0, 17.0]);
    assert_eq!(doc.layout(tall).unwrap().unit, PaperUnit::Inches);
}

#[test]
fn objects_go_into_the_space_being_worked_on_and_only_those_can_be_picked() {
    let mut doc = Document::default();
    let model = doc.add(line());
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A4").unwrap(), false);
    doc.set_space(Some(sheet));
    let on_paper = doc.add(line());
    assert_eq!(doc.state().objects[1].space, Some(sheet));
    assert_eq!(doc.selectable(), vec![on_paper]);
    doc.set_space(None);
    assert_eq!(doc.selectable(), vec![model]);
}

#[test]
fn copying_a_layout_copies_what_is_on_it_and_deleting_removes_it() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A4").unwrap(), false);
    doc.set_space(Some(sheet));
    doc.add(line());
    doc.set_space(None);
    let copy = doc.copy_layout(sheet, "Sheet copy".to_owned()).unwrap();
    assert_eq!(doc.layouts().len(), 2);
    assert_eq!(doc.layouts()[1].id, copy);
    let count = |doc: &Document, id| {
        doc.state()
            .objects
            .iter()
            .filter(|o| o.space == Some(id))
            .count()
    };
    assert_eq!((count(&doc, sheet), count(&doc, copy)), (1, 1));
    doc.move_layout(copy, 0);
    assert_eq!(doc.layouts()[0].id, copy);
    doc.delete_layout(sheet);
    assert_eq!(doc.layouts().len(), 1);
    assert_eq!(count(&doc, sheet), 0);
}

#[test]
fn a_detail_with_no_height_is_left_out_and_the_others_still_count() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(sheet));
    let flat = doc.add(Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap());
    let box_frame = doc.add(
        Curve::polyline(
            vec![
                [0.0, 10.0, 0.0],
                [400.0, 10.0, 0.0],
                [400.0, 80.0, 0.0],
                [0.0, 80.0, 0.0],
            ],
            true,
        )
        .unwrap(),
    );
    for frame in [flat, box_frame] {
        doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 100.0,
                scale: Some(0.02),
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
    }
    assert_eq!(doc.details_left_out(sheet), 1);
    assert_eq!(doc.details_on(sheet).len(), 2);
}
