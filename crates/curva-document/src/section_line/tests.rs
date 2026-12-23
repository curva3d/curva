//! The tests of a section line: its side, depth, reference, view, mark and jogs.
use super::SectionLine;
use crate::views::SavedView;
use crate::{Document, State};

fn line_doc() -> (Document, u64) {
    let mut doc = Document::default();
    let object = doc
        .add_section_line(vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], 3000.0, "A")
        .expect("a section line");
    (doc, object)
}

fn view(name: &str) -> SavedView {
    SavedView {
        id: 0,
        name: name.to_owned(),
        kind: "Plan".to_owned(),
        target: [0.0; 3],
        yaw: 0.0,
        pitch: 0.0,
        distance: 1000.0,
        axes: None,
        parallel: true,
        lens: None,
        style: None,
        hidden_layers: None,
        sun: None,
        locked: false,
        folder: None,
        scale: None,
        look: None,
        display: None,
    }
}

/// Makes the line's view: saves it, and links the line to its id.
fn link(doc: &mut Document, object: u64, name: &str) -> u64 {
    doc.save_view(view(name));
    let id = doc.saved_view(name).expect("the view").id;
    let line = doc
        .state
        .section_lines
        .iter_mut()
        .find(|l| l.object == object)
        .expect("the line");
    line.view = Some(id);
    id
}

#[test]
fn a_section_line_keeps_its_side_depth_and_reference_through_a_save() {
    let (doc, object) = line_doc();
    let json = serde_json::to_string(doc.state()).expect("saved");
    let back: State = serde_json::from_str(&json).expect("opened");
    assert_eq!(back.section_lines.len(), 1);
    let line: &SectionLine = &back.section_lines[0];
    assert_eq!(line.object, object);
    assert!(!line.flip);
    assert_eq!(line.depth, 3000.0);
    assert_eq!(line.reference, "A");
    // A line makes its view when it is drawn, so the view survives a save; it is not yet on a
    // sheet, so it has no placement.
    assert!(line.view.is_some() && line.placement.is_none());
}

#[test]
fn flip_turns_the_side_and_undo_takes_it_back() {
    let (mut doc, object) = line_doc();
    let before = doc.state().clone();
    assert!(doc.flip_section_line(object));
    doc.record_change(before);
    assert!(doc.section_line(object).expect("the line").flip);
    assert!(doc.undo());
    assert!(!doc.section_line(object).expect("the line").flip);
}

#[test]
fn a_section_line_makes_a_view_that_follows_it_when_moved() {
    let mut doc = Document::default();
    let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
    let object = doc.add_section_line(points, 3.0, "A").expect("a line");
    let view = doc.saved_view("Section A").expect("a view").clone();
    assert_eq!(doc.section_line(object).unwrap().view, Some(view.id));
    assert_eq!(view.target, [5.0, 0.0, 0.0]);
    doc.translate(&[object], [0.0, 4.0, 0.0]);
    let moved = doc.saved_view("Section A").expect("the view");
    assert_eq!(moved.target, [5.0, 4.0, 0.0]);
}

#[test]
fn changing_the_reference_renames_the_view_it_made() {
    let mut doc = Document::default();
    let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
    let object = doc.add_section_line(points, 3.0, "A").expect("a line");
    assert!(doc.set_section_line_reference(object, "Entrance"));
    assert!(
        doc.saved_view("Section A").is_none(),
        "the old name is still there"
    );
    let view = doc
        .saved_view("Section Entrance")
        .expect("the view was not renamed");
    assert_eq!(doc.section_line(object).unwrap().view, Some(view.id));
}

/// The number of text objects that read `content`.
fn texts(doc: &Document, content: &str) -> usize {
    doc.state()
        .objects
        .iter()
        .filter(|o| {
            matches!(
                &o.shape,
                crate::Shape::Annotation(crate::annotation::Annotation::Text(t))
                    if t.content == content
            )
        })
        .count()
}

#[test]
fn a_section_line_has_its_reference_at_each_end_and_a_rename_moves_it() {
    let mut doc = Document::default();
    let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
    let object = doc.add_section_line(points, 3.0, "A").expect("a line");
    assert!(
        !doc.section_line(object).unwrap().marks.is_empty(),
        "no mark"
    );
    assert_eq!(texts(&doc, "A"), 2, "one reference per end");
    assert!(doc.set_section_line_reference(object, "Entrance"));
    assert_eq!(texts(&doc, "A"), 0);
    assert_eq!(texts(&doc, "Entrance"), 2);
}

#[test]
fn a_mark_shows_its_sheet_number_only_while_its_view_is_on_the_sheet() {
    let (mut doc, object) = line_doc();
    let view = doc
        .section_line(object)
        .unwrap()
        .view
        .expect("the line's view");
    let sheet = doc.add_layout_sized(
        "A-101".to_owned(),
        [420.0, 297.0],
        crate::layouts::PaperUnit::Millimetres,
    );
    assert_eq!(texts(&doc, "1 / A-101"), 0, "no sheet yet");
    let frame = doc
        .place_view_in_free_space(view, sheet, None, None)
        .expect("the view fits")
        .frame;
    assert_eq!(
        texts(&doc, "1 / A-101"),
        2,
        "the number at each end while on the sheet"
    );
    // Taking the view off its sheet by deleting its detail frame: the number goes.
    doc.remove(&[frame]);
    assert_eq!(
        texts(&doc, "1 / A-101"),
        0,
        "off the sheet, the number goes"
    );
    // Placed again, then its sheet deleted: the number goes with the sheet.
    doc.place_view_in_free_space(view, sheet, None, None)
        .expect("the view fits");
    assert_eq!(texts(&doc, "1 / A-101"), 2);
    doc.delete_layout(sheet);
    assert_eq!(
        texts(&doc, "1 / A-101"),
        0,
        "a deleted sheet takes its number with it"
    );
}

/// A section line with two jogs' worth of pieces: across the view from x 0 to 4000, then on
/// to x 6000 and 1000 towards the view's far side. Its view is returned with it.
fn jog_doc() -> (Document, u64) {
    let mut doc = Document::default();
    let object = doc
        .add_section_line(
            vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [6000.0, 1000.0, 0.0]],
            3000.0,
            "A",
        )
        .expect("a jogged section line");
    let view = doc
        .section_line(object)
        .unwrap()
        .view
        .expect("the line's view");
    (doc, view)
}

/// Whether a point is shown: some region keeps all of its cuts.
fn shown(doc: &Document, view: u64, p: [f64; 3]) -> bool {
    doc.section_regions(view)
        .expect("regions")
        .iter()
        .any(|cuts| cuts.iter().all(|c| !c.cuts(p)))
}

#[test]
fn a_line_with_one_piece_has_exactly_its_one_cut() {
    let (doc, object) = line_doc();
    let view = doc
        .section_line(object)
        .unwrap()
        .view
        .expect("the line's view");
    assert_eq!(
        doc.section_regions(view).expect("regions"),
        vec![doc.section_cut(view)]
    );
}

#[test]
fn a_jog_shows_each_piece_only_in_its_own_strip() {
    let (doc, view) = jog_doc();
    assert_eq!(doc.section_regions(view).expect("regions").len(), 2);
    assert!(
        shown(&doc, view, [2000.0, 1500.0, 0.0]),
        "behind the first piece, in its strip"
    );
    assert!(
        !shown(&doc, view, [2000.0, -500.0, 0.0]),
        "in front of the first piece"
    );
    assert!(
        shown(&doc, view, [5000.0, 1500.0, 0.0]),
        "behind the second piece, in its strip"
    );
    assert!(
        !shown(&doc, view, [5000.0, -2000.0, 0.0]),
        "in front of the second piece"
    );
    assert!(
        !shown(&doc, view, [5000.0, 200.0, 0.0]),
        "in front of the second piece, behind the first but outside its strip"
    );
}

#[test]
fn a_wall_crossing_a_jog_has_no_line_at_the_jog() {
    let (doc, view) = jog_doc();
    // A line at the jog (x 4000) and one away from it (x 2000), as the regions draw them.
    let lines = vec![drawn_line_at(4000.0), drawn_line_at(2000.0)];
    let kept = doc.section_joint_lines(view, &parallel_look(), lines);
    assert_eq!(kept.len(), 1, "the line at the jog is left out");
    let x = kept[0].curve.control_points().expect("points")[0][0];
    assert!(
        (x - 2000.0).abs() < 1e-9,
        "the line away from the jog stays"
    );
}

#[test]
fn a_line_with_one_piece_has_no_joint_so_nothing_is_left_out() {
    let (doc, object) = line_doc();
    let view = doc
        .section_line(object)
        .unwrap()
        .view
        .expect("the line's view");
    let lines = vec![drawn_line_at(1000.0), drawn_line_at(4000.0)];
    let kept = doc.section_joint_lines(view, &parallel_look(), lines);
    assert_eq!(kept.len(), 2, "no joint, so nothing is left out");
}

/// The view the jog tests draw from: parallel, looking along +y, with x across.
fn parallel_look() -> curva_kernel::hidden::View {
    curva_kernel::hidden::View {
        eye: [0.0, -10000.0, 0.0],
        forward: [0.0, 1.0, 0.0],
        right: [1.0, 0.0, 0.0],
        up: [0.0, 0.0, 1.0],
        parallel: true,
    }
}

/// A drawn line standing up at position `x` across the view.
fn drawn_line_at(x: f64) -> curva_kernel::hidden::DrawnLine {
    curva_kernel::hidden::DrawnLine {
        curve: curva_kernel::Curve::polyline(vec![[x, -1000.0, 0.0], [x, 1000.0, 0.0]], false)
            .expect("a line"),
        visible: true,
        kind: curva_kernel::hidden::LineKind::Curve,
        source: 0,
    }
}

#[test]
fn a_detail_of_a_jogged_section_has_a_region_per_piece() {
    let mut doc = Document::default();
    let object = doc
        .add_section_line(
            vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [6000.0, 1000.0, 0.0]],
            3000.0,
            "A",
        )
        .expect("a jogged section line");
    let view = doc
        .section_line(object)
        .unwrap()
        .view
        .expect("the line's view");
    let sheet = doc.add_layout_sized(
        "A-101".to_owned(),
        [420.0, 297.0],
        crate::layouts::PaperUnit::Millimetres,
    );
    let frame = doc
        .place_view_in_free_space(view, sheet, None, None)
        .expect("the view fits")
        .frame;
    let (shown, regions) = doc.detail_section_regions(frame).expect("two regions");
    assert_eq!(shown, view);
    assert_eq!(regions.len(), 2);
}

#[test]
fn a_detail_of_a_one_piece_section_has_no_regions_to_draw_apart() {
    let (mut doc, object) = line_doc();
    let view = doc
        .section_line(object)
        .unwrap()
        .view
        .expect("the line's view");
    let sheet = doc.add_layout_sized(
        "A-101".to_owned(),
        [420.0, 297.0],
        crate::layouts::PaperUnit::Millimetres,
    );
    let frame = doc
        .place_view_in_free_space(view, sheet, None, None)
        .expect("the view fits")
        .frame;
    assert!(doc.detail_section_regions(frame).is_none());
}

#[test]
fn a_piece_that_runs_back_over_an_earlier_one_is_refused() {
    let points = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]];
    assert_eq!(super::section_pieces(&points, false), Err(super::RUNS_BACK));
    let mut doc = Document::default();
    assert!(doc.add_section_line(points, 3000.0, "A").is_none());
}

/// The heights of the reference labels, one per end.
fn reference_heights(doc: &Document, reference: &str) -> Vec<f64> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            crate::Shape::Annotation(crate::annotation::Annotation::Text(t))
                if t.content == reference =>
            {
                Some(t.height)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_mark_drawn_on_a_sheet_is_the_same_size_as_one_in_the_model() {
    let (mut doc, object) = line_doc();
    let in_model = reference_heights(&doc, "A");
    assert_eq!(in_model.len(), 2);
    let sheet = doc.add_layout_sized(
        "A-101".to_owned(),
        [420.0, 297.0],
        crate::layouts::PaperUnit::Millimetres,
    );
    doc.set_space(Some(sheet));
    // Moving the line (by nothing) redraws its mark, now with a sheet open.
    doc.translate(&[object], [0.0, 0.0, 0.0]);
    let on_sheet = reference_heights(&doc, "A");
    assert_eq!(on_sheet.len(), 2);
    assert_eq!(on_sheet, in_model, "the mark keeps the model's size");
}

#[test]
fn flipping_the_line_turns_its_view_to_the_other_side() {
    let mut doc = Document::default();
    let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
    let object = doc.add_section_line(points, 3.0, "A").expect("a line");
    let before = doc
        .saved_view("Section A")
        .expect("a view")
        .axes
        .expect("axes")[0];
    doc.flip_section_line(object);
    let after = doc
        .saved_view("Section A")
        .expect("a view")
        .axes
        .expect("axes")[0];
    assert_eq!(after, [-before[0], -before[1], -before[2]]);
}

#[test]
fn a_section_view_cuts_behind_its_line_and_beyond_its_depth() {
    use crate::clipping::ClipView;
    let mut doc = Document::default();
    let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
    let object = doc.add_section_line(points, 3.0, "A").expect("a line");
    let view = doc
        .section_line(object)
        .and_then(|l| l.view)
        .expect("a view");
    let cuts = doc.planes_cutting(ClipView::View(view));
    assert_eq!(cuts.len(), 2);
    // In front of the line and within the depth: kept.
    assert!(!cuts.iter().any(|c| c.cuts([5.0, 1.0, 0.0])));
    // Behind the line: cut.
    assert!(cuts.iter().any(|c| c.cuts([5.0, -1.0, 0.0])));
    // Beyond the depth: cut.
    assert!(cuts.iter().any(|c| c.cuts([5.0, 5.0, 0.0])));
}

#[test]
fn a_pane_that_takes_a_section_view_cuts_as_the_section_does() {
    use crate::clipping::ClipView;
    let mut doc = Document::default();
    let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
    let object = doc.add_section_line(points, 3.0, "A").expect("a line");
    let view = doc
        .section_line(object)
        .and_then(|l| l.view)
        .expect("a view");
    assert!(doc.planes_cutting(ClipView::Viewport(1)).is_empty());
    doc.pane_takes_view_cut(view, 1);
    let cuts = doc.planes_cutting(ClipView::Viewport(1));
    assert_eq!(cuts.len(), 2);
    assert!(cuts.iter().any(|c| c.cuts([5.0, -1.0, 0.0])));
}

#[test]
fn a_line_with_no_length_makes_no_frame() {
    assert!(super::section_frame(&[[1.0, 1.0, 0.0], [1.0, 1.0, 0.0]], false).is_none());
}

#[test]
fn references_run_a_to_z_then_on_and_skip_those_in_use() {
    assert_eq!(super::reference_name(0), "A");
    assert_eq!(super::reference_name(25), "Z");
    assert_eq!(super::reference_name(26), "AA");
    assert_eq!(super::reference_name(27), "AB");
    // The line_doc's line takes A, so the next is B.
    let (doc, _) = line_doc();
    assert_eq!(doc.next_section_reference(), "B");
}

#[test]
fn flip_of_an_object_that_is_no_section_line_changes_nothing() {
    let (mut doc, _) = line_doc();
    assert!(!doc.flip_section_line(999_999));
}

#[test]
fn a_renamed_view_is_still_found_after_undo_brings_back_its_old_name() {
    // The line makes its own view, "Section A".
    let (mut doc, object) = line_doc();
    let id = doc
        .section_line(object)
        .expect("the line")
        .view
        .expect("its view");
    // An earlier step, taken before the rename.
    let before = doc.state().clone();
    assert!(doc.flip_section_line(object));
    doc.record_change(before);
    // The view is renamed; views are outside undo, so it keeps the new name.
    assert!(doc.rename_view("Section A", "A-view"));
    // Undo brings back the line's state from before the flip.
    assert!(doc.undo());
    let line = doc.section_line(object).expect("the line");
    assert!(!line.flip);
    assert_eq!(line.view, Some(id));
    assert_eq!(doc.section_view_name(line), Some("A-view"));
}

#[test]
fn a_view_cannot_be_renamed_to_another_views_name() {
    let (mut doc, object) = line_doc();
    link(&mut doc, object, "A-view");
    doc.save_view(view("Taken"));
    assert!(!doc.rename_view("A-view", "Taken"));
    let line = doc.section_line(object).expect("the line");
    assert_eq!(doc.section_view_name(line), Some("A-view"));
}

#[test]
fn deleting_a_line_drops_its_record_and_undo_brings_it_back() {
    let (mut doc, object) = line_doc();
    let before = doc.state().clone();
    doc.remove(&[object]);
    doc.record_change(before);
    assert!(doc.section_line(object).is_none());
    assert!(doc.state().section_lines.is_empty());
    assert!(doc.undo());
    assert!(doc.section_line(object).is_some());
}

#[test]
fn a_copy_keeps_side_depth_and_reference_but_not_its_view() {
    let (mut doc, object) = line_doc();
    assert!(doc.flip_section_line(object));
    link(&mut doc, object, "A-view");
    let copy = doc.copy(&[object], [100.0, 0.0, 0.0])[0];
    let made = doc.section_line(copy).expect("the copy's record");
    assert!(made.flip);
    assert_eq!(made.depth, 3000.0);
    assert_eq!(made.reference, "A");
    assert!(made.view.is_none() && made.placement.is_none());
}

#[test]
fn views_from_a_file_without_ids_get_their_own() {
    let mut doc = Document::default();
    // Views read from a file saved before ids have none (0).
    doc.views.push(view("One"));
    doc.views.push(view("Two"));
    doc.give_missing_view_ids();
    let ids: Vec<u64> = doc.views().iter().map(|v| v.id).collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    assert!(ids.iter().all(|id| *id != 0));
}
