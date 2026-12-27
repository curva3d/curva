use super::*;
use crate::Shape;
use crate::annotation::{Annotation, AnnotationStyle, Text, TextAlign};
use crate::sheet::{NorthArrow, ScaleBar, Table, TableKind, table_rows};
use curva_kernel::Curve;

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
fn a_copied_frame_gets_its_detail_view_on_its_sheet() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(sheet));
    let rectangle = |x: f64| {
        Curve::polyline(
            vec![
                [x, 10.0, 0.0],
                [x + 90.0, 10.0, 0.0],
                [x + 90.0, 80.0, 0.0],
                [x, 80.0, 0.0],
            ],
            true,
        )
        .unwrap()
    };
    let frame = doc.add(rectangle(10.0));
    doc.add_detail(
        sheet,
        Detail {
            frame,
            projection: "Front".to_owned(),
            target: [1.0, 2.0, 3.0],
            distance: 40.0,
            scale: Some(0.02),
            display: "Shaded".to_owned(),
            locked: true,
            hidden_layers: vec![7],
            look: None,
        },
    );
    let copy = doc.add(rectangle(200.0));
    assert!(doc.carry_detail(frame, copy));
    let (made, _) = doc
        .details_on(sheet)
        .into_iter()
        .find(|(d, _)| d.frame == copy)
        .expect("the copy has a detail");
    assert_eq!(made.projection, "Front");
    assert_eq!(made.display, "Shaded");
    assert_eq!(made.scale, Some(0.02));
    assert!(made.locked);
    assert_eq!(made.hidden_layers, vec![7]);
    // The original keeps its own record.
    assert_eq!(doc.detail_of(frame).map(|(_, d)| d.frame), Some(frame));
    // A copy on the model, or from a frame that is gone, carries nothing.
    doc.set_space(None);
    let loose = doc.add(rectangle(400.0));
    assert!(!doc.carry_detail(frame, loose));
    assert!(!doc.carry_detail(u64::MAX, copy));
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

fn line() -> Curve {
    Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap()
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

#[test]
fn a_detail_is_flat_by_its_scale_once_it_looks_its_own_way() {
    let detail = |projection: &str, scale: Option<f64>, look: Option<DetailLook>| Detail {
        frame: 0,
        projection: projection.to_owned(),
        target: [0.0; 3],
        distance: 1.0,
        scale,
        display: "Shaded".to_owned(),
        locked: false,
        hidden_layers: Vec::new(),
        look,
    };
    let look = DetailLook::new([1.0, 1.0, -1.0], [0.0, 0.0, 1.0], Some(35.0));
    assert!(detail("Top", None, None).is_flat());
    assert!(detail("Perspective", Some(0.01), look).is_flat());
    assert!(!detail("Top", None, look).is_flat());
    assert!(!detail("Perspective", None, None).is_flat());
    assert!(!detail("TwoPoint", None, None).is_flat());
}

#[test]
fn a_way_of_looking_finds_its_flat_view_within_a_degree() {
    // From the owner's files (#478): a Back elevation, a Left one, and one a hair off square.
    assert_eq!(flat_view_looking([0.0, -1.0, 0.0]), Some("Back"));
    assert_eq!(flat_view_looking([2.0, 0.0, 0.0]), Some("Left"));
    assert_eq!(flat_view_looking([-0.0003, 1.0, 0.0]), Some("Front"));
    assert_eq!(flat_view_looking([0.0, 0.0, 1.0]), Some("Bottom"));
    assert_eq!(flat_view_looking([1.0, 1.0, -1.0]), None);
    for (key, way, up) in FLAT_VIEWS {
        assert_eq!(flat_view_axes(key), Some((way, up)));
        assert_eq!(flat_view_looking(way), Some(key));
    }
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

#[test]
fn one_view_can_be_shown_at_1_100_and_1_20_on_one_sheet() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(sheet));
    let plan_frame = frame_at(&mut doc, 10.0);
    let detail_frame = frame_at(&mut doc, 200.0);
    doc.add_detail(sheet, top_detail(plan_frame, 0.01));
    doc.add_detail(sheet, top_detail(detail_frame, 0.05));
    let details = doc.details_on(sheet);
    assert_eq!(details.len(), 2);
    let scales: Vec<String> = details
        .iter()
        .map(|(d, _)| scale_text(d.scale.unwrap()))
        .collect();
    assert_eq!(scales, ["1:100", "1:20"]);
    let (plan, detail) = (&details[0].0, &details[1].0);
    assert_ne!(plan.frame, detail.frame);
    assert_eq!(plan.projection, detail.projection);
    assert_eq!(plan.target, detail.target);
    assert_eq!(plan.distance, detail.distance);
}

#[test]
fn renaming_a_saved_view_leaves_the_details_that_show_it_as_they_were() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(sheet));
    doc.save_view(top_view("Entrance"));
    let frame = frame_at(&mut doc, 10.0);
    doc.add_detail(sheet, top_detail(frame, 0.01));
    let before = doc.details_on(sheet);
    assert!(doc.rename_view("Entrance", "Visitor"));
    assert!(doc.saved_view("Visitor").is_some());
    assert!(doc.saved_view("Entrance").is_none());
    assert_eq!(doc.details_on(sheet), before);
}

#[test]
fn deleting_a_saved_view_leaves_the_details_that_showed_it() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(sheet));
    doc.save_view(top_view("Entrance"));
    let frame = frame_at(&mut doc, 10.0);
    doc.add_detail(sheet, top_detail(frame, 0.01));
    let before = doc.details_on(sheet);
    assert!(doc.delete_view("Entrance"));
    assert!(doc.saved_view("Entrance").is_none());
    assert_eq!(doc.details_on(sheet), before);
    assert!(doc.detail_of(frame).is_some());
}

#[test]
fn a_detail_moves_to_another_sheet_keeping_its_view_and_scale() {
    let mut doc = Document::default();
    let plan = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
    let section = doc.add_layout("Section".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(plan));
    let frame = frame_at(&mut doc, 10.0);
    doc.add_detail(plan, top_detail(frame, 0.02));
    let before = doc.details_on(plan).remove(0).0;
    assert!(doc.move_detail(frame, section));
    assert!(doc.details_on(plan).is_empty());
    let moved = doc.details_on(section);
    assert_eq!(moved.len(), 1);
    let (detail, _) = &moved[0];
    assert_eq!(*detail, before);
    assert_eq!(scale_text(detail.scale.unwrap()), "1:50");
    let object = doc.state().objects.iter().find(|o| o.id == frame).unwrap();
    assert_eq!(object.space, Some(section));
    assert!(
        !doc.move_detail(frame, section),
        "it is on that sheet already"
    );
    assert!(!doc.move_detail(frame, 999), "there is no such sheet");
    assert_eq!(doc.details_on(section).len(), 1);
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

/// A rectangle of a detail's frame, from `x` along the sheet.
fn frame_outline(x: f64) -> Curve {
    Curve::polyline(
        vec![
            [x, 10.0, 0.0],
            [x + 90.0, 10.0, 0.0],
            [x + 90.0, 80.0, 0.0],
            [x, 80.0, 0.0],
        ],
        true,
    )
    .unwrap()
}

/// A detail of `scale` framed by `frame`, shown from the top.
fn detail_of_frame(frame: u64, scale: f64) -> Detail {
    Detail {
        frame,
        projection: "Top".to_owned(),
        target: [0.0; 3],
        distance: 100.0,
        scale: Some(scale),
        display: "Wireframe".to_owned(),
        locked: false,
        hidden_layers: Vec::new(),
        look: None,
    }
}

/// The scale bar on sheet `sheet`.
fn scale_bar_on(doc: &Document, sheet: u64) -> ScaleBar {
    doc.state()
        .objects
        .iter()
        .filter(|o| o.space == Some(sheet))
        .find_map(|o| match &o.shape {
            Shape::Annotation(Annotation::ScaleBar(bar)) => Some(bar.clone()),
            _ => None,
        })
        .expect("the sheet has a scale bar")
}

/// The north arrow on sheet `sheet`.
fn north_arrow_on(doc: &Document, sheet: u64) -> NorthArrow {
    doc.state()
        .objects
        .iter()
        .filter(|o| o.space == Some(sheet))
        .find_map(|o| match &o.shape {
            Shape::Annotation(Annotation::NorthArrow(arrow)) => Some(arrow.clone()),
            _ => None,
        })
        .expect("the sheet has a north arrow")
}

/// The scale of the detail that the frame `bar` names is on, found by the frame's id.
fn scale_named_by(doc: &Document, bar: &ScaleBar) -> Option<f64> {
    doc.state()
        .layouts
        .iter()
        .flat_map(|l| &l.details)
        .find(|d| d.frame == bar.detail)
        .and_then(|d| d.scale)
}

#[test]
fn a_copied_scale_bar_and_north_arrow_name_the_copys_own_frame() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(sheet));
    let frame = doc.add(frame_outline(10.0));
    doc.add_detail(sheet, detail_of_frame(frame, 0.02));
    doc.add_annotation(Annotation::ScaleBar(ScaleBar {
        at: index_corner(),
        detail: frame,
        length: None,
        divisions: 0,
    }));
    doc.add_annotation(Annotation::NorthArrow(NorthArrow {
        at: index_corner(),
        detail: Some(frame),
    }));
    doc.set_space(None);

    let copy = doc.copy_layout(sheet, "Copy".to_owned()).unwrap();
    let copy_frame = doc.details_on(copy)[0].0.frame;
    assert_ne!(copy_frame, frame);

    let bar = scale_bar_on(&doc, copy);
    assert_eq!(
        bar.detail, copy_frame,
        "the copy's bar names the copy's frame"
    );
    assert_eq!(scale_named_by(&doc, &bar), Some(0.02));
    assert_eq!(north_arrow_on(&doc, copy).detail, Some(copy_frame));
    // The original keeps naming its own frame.
    assert_eq!(scale_bar_on(&doc, sheet).detail, frame);
    assert_eq!(north_arrow_on(&doc, sheet).detail, Some(frame));
}

#[test]
fn a_duplicated_scale_bar_names_a_frame_on_the_copy_and_not_a_dangling_one() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(sheet));
    let frame = doc.add(frame_outline(10.0));
    doc.add_detail(sheet, detail_of_frame(frame, 0.02));
    doc.add_annotation(Annotation::ScaleBar(ScaleBar {
        at: index_corner(),
        detail: frame,
        length: None,
        divisions: 0,
    }));
    doc.set_space(None);

    let copy = doc.duplicate_layout(sheet, "Copy".to_owned()).unwrap();
    let bar = scale_bar_on(&doc, copy);
    assert_ne!(bar.detail, frame);
    assert_eq!(
        doc.state().object(bar.detail).map(|o| o.space),
        Some(Some(copy)),
        "the bar's frame is on the copy"
    );
}

#[test]
fn a_pasted_scale_bar_names_the_pasted_frame_and_not_another_detail_with_the_same_id() {
    let mut colleague = Document::default();
    let theirs = colleague.add_layout("Theirs".to_owned(), paper_size("A3").unwrap(), true);
    colleague.set_space(Some(theirs));
    let frame = colleague.add(frame_outline(10.0));
    colleague.add_detail(theirs, detail_of_frame(frame, 0.02));
    colleague.add_annotation(Annotation::ScaleBar(ScaleBar {
        at: index_corner(),
        detail: frame,
        length: None,
        divisions: 0,
    }));
    colleague.set_space(None);

    // This file's first object has the same id as their frame, and a detail of another scale.
    let mut doc = Document::default();
    let mine = doc.add_layout("Mine".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(mine));
    let other = doc.add(frame_outline(200.0));
    assert_eq!(other, frame, "both files number their first object alike");
    doc.add_detail(mine, detail_of_frame(other, 0.5));
    doc.set_space(None);

    let pasted = doc.paste_sheet(&colleague, theirs, None).unwrap();
    let bar = scale_bar_on(&doc, pasted);
    assert_ne!(bar.detail, other, "not this file's detail");
    assert_eq!(
        doc.state().object(bar.detail).map(|o| o.space),
        Some(Some(pasted)),
        "the bar names the pasted frame"
    );
    // Their detail comes over with the pasted frame, so the bar shows its scale.
    assert_eq!(scale_named_by(&doc, &bar), Some(0.02));
}

#[test]
fn a_pasted_sheet_keeps_its_detail_at_its_scale_on_the_pasted_frame() {
    let mut colleague = Document::default();
    let theirs = colleague.add_layout("Theirs".to_owned(), paper_size("A3").unwrap(), true);
    colleague.set_space(Some(theirs));
    let frame = colleague.add(frame_outline(10.0));
    colleague.add_detail(theirs, detail_of_frame(frame, 0.02));
    colleague.add_annotation(Annotation::ScaleBar(ScaleBar {
        at: index_corner(),
        detail: frame,
        length: None,
        divisions: 0,
    }));
    colleague.set_space(None);

    let mut doc = Document::default();
    let pasted = doc.paste_sheet(&colleague, theirs, None).unwrap();

    let details = doc.details_on(pasted);
    assert_eq!(details.len(), 1, "the detail comes over");
    let (detail, _) = &details[0];
    assert_eq!(detail.scale, Some(0.02));
    assert_eq!(
        doc.state().object(detail.frame).map(|o| o.space),
        Some(Some(pasted)),
        "its frame is an object on the pasted sheet"
    );
    let bar = scale_bar_on(&doc, pasted);
    assert_eq!(
        bar.detail, detail.frame,
        "the pasted scale bar names that frame"
    );
    assert_eq!(scale_named_by(&doc, &bar), Some(0.02));
}

/// A named annotation style with the given text height, in millimetres.
fn style_named(name: &str, text_height: f64) -> AnnotationStyle {
    AnnotationStyle {
        id: 0,
        name: name.to_owned(),
        font: None,
        text_height,
        imperial: false,
        arrow_size: None,
        extension_offset: None,
        extension_extension: None,
        text_gap: None,
        linear_resolution: None,
    }
}

/// The annotation style of the first annotation on sheet `sheet`.
fn style_of_note_on(doc: &Document, sheet: u64) -> u64 {
    doc.state()
        .objects
        .iter()
        .filter(|o| o.space == Some(sheet))
        .find_map(|o| match &o.shape {
            Shape::Annotation(a) => Some(a.style()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_pasted_note_keeps_the_height_of_its_style_from_the_other_file() {
    // Their style is 4 (the first one they add after the four ISO ones), 4 mm high.
    let mut colleague = Document::default();
    let big = colleague.add_annotation_style(style_named("Notes 4", 4.0));
    assert_eq!(big, 4);
    let theirs = colleague.add_layout("Notes".to_owned(), paper_size("A3").unwrap(), true);
    colleague.set_space(Some(theirs));
    colleague.add_annotation(Annotation::Text(Text {
        content: "Note".to_owned(),
        style: big,
        ..index_corner()
    }));
    colleague.set_space(None);

    // This set lacks "Notes 4", and its own style 4 is another one, 7 mm high.
    let mut doc = Document::default();
    let titles = doc.add_annotation_style(style_named("Titles 7", 7.0));
    assert_eq!(titles, 4, "this set's style 4 is not theirs");

    let pasted = doc.paste_sheet(&colleague, theirs, None).unwrap();

    let style = style_of_note_on(&doc, pasted);
    assert_eq!(style, 5, "added under the next free id");
    assert_eq!(doc.annotation_style(style).name, "Notes 4");
    assert!((doc.annotation_style(style).text_height - 4.0).abs() < 1e-12);
    assert_eq!(
        doc.annotation_styles().len(),
        6,
        "four ISO, Titles 7, Notes 4"
    );
    assert!((doc.annotation_style(titles).text_height - 7.0).abs() < 1e-12);
    assert_eq!(doc.annotation_style(titles).name, "Titles 7");
}

#[test]
fn a_pasted_note_uses_this_sets_style_when_it_has_the_same_name_and_settings() {
    let mut colleague = Document::default();
    let big = colleague.add_annotation_style(style_named("Notes 4", 4.0));
    let theirs = colleague.add_layout("Notes".to_owned(), paper_size("A3").unwrap(), true);
    colleague.set_space(Some(theirs));
    colleague.add_annotation(Annotation::Text(Text {
        content: "Note".to_owned(),
        style: big,
        ..index_corner()
    }));
    colleague.set_space(None);

    let mut doc = Document::default();
    let same = doc.add_annotation_style(style_named("Notes 4", 4.0));
    assert_eq!(doc.annotation_styles().len(), 5);

    let pasted = doc.paste_sheet(&colleague, theirs, None).unwrap();

    assert_eq!(style_of_note_on(&doc, pasted), same);
    assert_eq!(doc.annotation_styles().len(), 5, "no style is added");
}
