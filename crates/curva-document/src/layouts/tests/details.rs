use super::*;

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
