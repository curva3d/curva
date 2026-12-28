use super::*;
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
            view: None,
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
            view: None,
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
    assert_eq!(doc.details_left_out(sheet), 1);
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
                view: None,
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
        view: None,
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

/// A saved view named `name`, as a file gives one: its id is set when it is saved.
fn saved_view(name: &str) -> crate::SavedView {
    serde_json::from_str(&format!(
        r#"{{"name":"{name}","kind":"Top","target":[0,0,0],"yaw":0,"pitch":0,"distance":5,"axes":null,"parallel":true}}"#
    ))
    .unwrap()
}

/// A sheet with one detail framed by a rectangle on it; returns the sheet and the frame.
fn sheet_with_detail(doc: &mut Document, name: &str) -> (u64, u64) {
    let sheet = doc.add_layout(name.to_owned(), paper_size("A3").unwrap(), true);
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
    doc.set_space(None);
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
            view: None,
        },
    );
    (sheet, frame)
}

#[test]
fn a_detail_shows_the_saved_view_its_id_names_and_none_when_that_view_is_gone() {
    let mut doc = Document::default();
    let (sheet, frame) = sheet_with_detail(&mut doc, "Sheet");
    assert!(doc.detail_view(sheet, frame).is_none(), "no view yet");
    doc.save_view(saved_view("Kitchen"));
    let id = doc.saved_view("Kitchen").unwrap().id;
    assert!(doc.link_detail_to_view(sheet, frame, Some(id)));
    assert_eq!(
        doc.detail_view(sheet, frame).map(|v| v.name.as_str()),
        Some("Kitchen")
    );
    // An id that no saved view has gives none.
    doc.change_detail(frame, |d| d.view = Some(id + 100));
    assert!(doc.detail_view(sheet, frame).is_none());
    // A frame that frames no detail on that sheet gives none either.
    assert!(doc.detail_view(sheet + 100, frame).is_none());
    assert!(!doc.link_detail_to_view(sheet, frame + 100, Some(id)));
    assert!(!doc.link_detail_to_view(sheet, frame, Some(id + 100)));
}

#[test]
fn linking_a_detail_to_a_view_is_one_undo_step() {
    let mut doc = Document::default();
    let (sheet, frame) = sheet_with_detail(&mut doc, "Sheet");
    doc.save_view(saved_view("Lobby"));
    let id = doc.saved_view("Lobby").unwrap().id;
    assert!(doc.link_detail_to_view(sheet, frame, Some(id)));
    assert!(doc.undo());
    assert_eq!(doc.detail_of(frame).unwrap().1.view, None);
}

#[test]
fn a_view_shown_on_two_sheets_is_listed_for_each_sheet_in_order() {
    let mut doc = Document::default();
    let (first, first_frame) = sheet_with_detail(&mut doc, "A");
    let (second, second_frame) = sheet_with_detail(&mut doc, "B");
    let (_, other_frame) = sheet_with_detail(&mut doc, "C");
    doc.save_view(saved_view("Lobby"));
    let id = doc.saved_view("Lobby").unwrap().id;
    assert!(doc.link_detail_to_view(second, second_frame, Some(id)));
    assert!(doc.link_detail_to_view(first, first_frame, Some(id)));
    assert_eq!(doc.sheets_showing(id), vec![first, second]);
    assert_eq!(
        doc.details_showing(id),
        vec![(first, first_frame), (second, second_frame)]
    );
    assert!(doc.sheets_showing(id + 100).is_empty());
    assert!(doc.detail_of(other_frame).unwrap().1.view.is_none());
}

#[test]
fn a_detail_saved_before_views_were_linked_loads_with_no_view() {
    let old = r#"{"frame":3,"projection":"Top","target":[0,0,0],"distance":100.0,"scale":0.02,"display":"Wireframe","locked":false}"#;
    let detail: Detail = serde_json::from_str(old).unwrap();
    assert_eq!(detail.view, None);
    assert_eq!(detail.frame, 3);
    let linked = Detail {
        view: Some(4),
        ..detail
    };
    let back: Detail = serde_json::from_str(&serde_json::to_string(&linked).unwrap()).unwrap();
    assert_eq!(back.view, Some(4));
}

#[test]
fn deleting_a_view_leaves_its_details_their_picture_and_no_link_and_one_undo_brings_both_back() {
    let mut doc = Document::default();
    let (sheet, frame) = sheet_with_detail(&mut doc, "Sheet");
    doc.change_detail(frame, |d| {
        d.target = [5.0, 6.0, 7.0];
        d.scale = Some(0.05);
    });
    doc.save_view(saved_view("Kitchen"));
    let id = doc.saved_view("Kitchen").unwrap().id;
    assert!(doc.link_detail_to_view(sheet, frame, Some(id)));
    assert!(doc.delete_view("Kitchen"));
    let detail = doc.detail_of(frame).unwrap().1.clone();
    assert_eq!(detail.view, None);
    assert_eq!(detail.target, [5.0, 6.0, 7.0]);
    assert_eq!(detail.scale, Some(0.05));
    assert!(doc.saved_view("Kitchen").is_none());
    assert!(doc.detail_view(sheet, frame).is_none());
    assert!(doc.undo());
    assert_eq!(doc.saved_view("Kitchen").map(|v| v.id), Some(id));
    assert_eq!(doc.detail_of(frame).unwrap().1.view, Some(id));
    assert_eq!(
        doc.detail_view(sheet, frame).map(|v| v.name.as_str()),
        Some("Kitchen")
    );
}

#[test]
fn a_copied_sheet_keeps_the_view_its_details_show() {
    let mut doc = Document::default();
    let (sheet, frame) = sheet_with_detail(&mut doc, "Sheet");
    doc.save_view(saved_view("Lobby"));
    let id = doc.saved_view("Lobby").unwrap().id;
    assert!(doc.link_detail_to_view(sheet, frame, Some(id)));
    let copy = doc.copy_layout(sheet, "Copy".to_owned()).unwrap();
    let copied = doc.details_on(copy);
    assert_eq!(copied.len(), 1);
    assert_eq!(copied[0].0.view, Some(id));
    assert_eq!(doc.sheets_showing(id), vec![sheet, copy]);
    assert_eq!(doc.details_showing(id).len(), 2);
}

#[test]
fn a_detail_draws_the_view_it_shows_and_a_later_change_to_the_view_shows_without_changing_the_detail()
 {
    let mut doc = Document::default();
    let (sheet, frame) = sheet_with_detail(&mut doc, "Sheet");
    let mut section = saved_view("Cut");
    section.kind = "Section".to_owned();
    section.axes = Some([[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
    doc.save_view(section);
    let id = doc.saved_view("Cut").unwrap().id;
    assert!(doc.link_detail_to_view(sheet, frame, Some(id)));
    let stored = doc.details_on(sheet)[0].0.clone();

    let drawn = doc.detail_as_drawn(&stored);
    assert_eq!(drawn.projection, "Section", "a section draws as itself");
    assert_eq!(
        drawn.look,
        DetailLook::new([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], None)
    );
    assert_eq!(
        (drawn.frame, drawn.scale, drawn.target),
        (stored.frame, stored.scale, stored.target)
    );
    assert_eq!(drawn.distance, stored.distance);

    // The view turns to look the other way: the drawn detail follows, the stored detail does not.
    let mut turned = saved_view("Cut");
    turned.kind = "Section".to_owned();
    turned.axes = Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    doc.save_view(turned);
    let redrawn = doc.detail_as_drawn(&stored);
    assert_eq!(
        redrawn.look,
        DetailLook::new([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], None)
    );
    assert_eq!(
        doc.details_on(sheet)[0].0,
        stored,
        "the stored detail is unchanged"
    );

    // A detail with no view draws as it is.
    doc.change_detail(frame, |d| d.view = None);
    let plain = doc.details_on(sheet)[0].0.clone();
    assert_eq!(doc.detail_as_drawn(&plain), plain);
}

#[test]
fn a_detail_showing_a_view_writes_the_view_camera_and_not_its_own_look() {
    let mut doc = Document::default();
    let (sheet, frame) = sheet_with_detail(&mut doc, "Sheet");
    doc.save_view(saved_view("Kitchen"));
    let id = doc.saved_view("Kitchen").unwrap().id;
    assert!(doc.link_detail_to_view(sheet, frame, Some(id)));
    let before = doc.detail_of(frame).unwrap().1.clone();
    let mut camera = saved_view("Kitchen");
    camera.yaw = 0.5;
    camera.pitch = 0.2;
    camera.distance = 9.0;
    camera.target = [1.0, 2.0, 3.0];
    assert!(doc.set_view_camera(id, &camera, frame, |d| d.distance = 4.0));
    let view = doc.saved_view("Kitchen").unwrap();
    assert_eq!((view.yaw, view.pitch, view.distance), (0.5, 0.2, 9.0));
    assert_eq!(view.target, [1.0, 2.0, 3.0]);
    let after = doc.detail_of(frame).unwrap().1;
    assert_eq!(
        after.look, before.look,
        "the detail's own look is untouched"
    );
    assert_eq!(after.distance, 4.0, "the detail keeps its own framing");
    // One camera change is one undo step: undo brings back both the view and the frame.
    assert!(doc.undo());
    let back = doc.saved_view("Kitchen").unwrap();
    assert_eq!((back.yaw, back.distance), (0.0, 5.0));
    assert_eq!(doc.detail_of(frame).unwrap().1.distance, 100.0);
}

#[test]
fn a_detail_with_no_view_keeps_its_own_look_and_the_view_is_not_touched() {
    let mut doc = Document::default();
    let (sheet, frame) = sheet_with_detail(&mut doc, "Sheet");
    doc.save_view(saved_view("Kitchen"));
    let look = DetailLook::new([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], None);
    doc.change_detail(frame, |d| d.look = look);
    assert_eq!(doc.detail_of(frame).unwrap().1.look, look);
    assert_eq!(doc.detail_of(frame).unwrap().1.view, None);
    assert_eq!(doc.saved_view("Kitchen").unwrap().yaw, 0.0);
    assert_eq!(doc.details_on(sheet).len(), 1);
}

#[test]
fn a_locked_view_refuses_a_camera_change_and_stays_as_it_was() {
    let mut doc = Document::default();
    let (sheet, frame) = sheet_with_detail(&mut doc, "Sheet");
    doc.save_view(saved_view("Kitchen"));
    let id = doc.saved_view("Kitchen").unwrap().id;
    assert!(doc.link_detail_to_view(sheet, frame, Some(id)));
    assert!(doc.set_view_locked("Kitchen", true));
    let before = doc.detail_of(frame).unwrap().1.clone();
    let mut camera = saved_view("Kitchen");
    camera.yaw = 0.5;
    assert!(!doc.set_view_camera(id, &camera, frame, |d| d.distance = 4.0));
    assert_eq!(doc.saved_view("Kitchen").unwrap().yaw, 0.0);
    assert_eq!(*doc.detail_of(frame).unwrap().1, before);
}

#[test]
fn a_detail_showing_a_locked_view_is_locked_too_and_its_own_lock_is_kept() {
    let mut doc = Document::default();
    let (sheet, frame) = sheet_with_detail(&mut doc, "Sheet");
    assert!(!doc.detail_is_locked(frame), "unlocked detail, no view");
    doc.save_view(saved_view("Kitchen"));
    let id = doc.saved_view("Kitchen").unwrap().id;
    assert!(doc.link_detail_to_view(sheet, frame, Some(id)));
    assert!(!doc.detail_is_locked(frame), "an unlocked view");
    assert!(doc.set_view_locked("Kitchen", true));
    assert!(
        doc.detail_is_locked(frame),
        "a locked view locks the detail"
    );
    // The detail's own lock stays, whatever its view is.
    assert!(doc.set_view_locked("Kitchen", false));
    doc.change_detail(frame, |d| d.locked = true);
    assert!(doc.detail_is_locked(frame), "the detail's own lock");
    assert!(!doc.detail_is_locked(frame + 100), "no such detail");
}

#[test]
fn a_pan_on_one_sheet_moves_the_view_so_the_other_sheet_follows_and_one_undo_puts_both_back() {
    let mut doc = Document::default();
    let (first, first_frame) = sheet_with_detail(&mut doc, "Plan");
    let (second, second_frame) = sheet_with_detail(&mut doc, "Plan 2");
    doc.save_view(saved_view("Ground"));
    let id = doc.saved_view("Ground").unwrap().id;
    assert!(doc.link_detail_to_view(first, first_frame, Some(id)));
    assert!(doc.link_detail_to_view(second, second_frame, Some(id)));
    let before = doc.detail_as_drawn(&doc.details_on(second)[0].0);
    assert_eq!(before.look, None, "a flat top view draws as the projection");

    // Panning the first sheet's detail writes its camera to the view, and keeps its own framing.
    let mut camera = saved_view("Ground");
    camera.axes = Some([[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
    camera.target = [3_000.0, 0.0, 0.0];
    assert!(doc.set_view_camera(id, &camera, first_frame, |d| d.distance = 40.0));
    assert_eq!(
        doc.saved_view("Ground").unwrap().target,
        [3_000.0, 0.0, 0.0]
    );
    assert_eq!(doc.detail_of(first_frame).unwrap().1.distance, 40.0);

    // The other sheet follows the view's new look, and keeps its own framing.
    let followed = doc.detail_as_drawn(&doc.details_on(second)[0].0);
    assert_eq!(
        followed.look,
        Some(DetailLook::new([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], None))
    );
    assert_eq!(doc.detail_of(second_frame).unwrap().1.distance, 100.0);

    // One undo puts both back: the view's camera and the first sheet's framing.
    assert!(doc.undo());
    assert_eq!(doc.saved_view("Ground").unwrap().target, [0.0; 3]);
    assert_eq!(doc.detail_of(first_frame).unwrap().1.distance, 100.0);
    let back = doc.detail_as_drawn(&doc.details_on(second)[0].0);
    assert_eq!(back.look, None);
    assert_eq!(doc.detail_of(second_frame).unwrap().1.view, Some(id));
}
