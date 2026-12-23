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
    assert!(line.view.is_some());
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
fn a_piece_that_runs_back_over_an_earlier_one_is_refused() {
    let points = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]];
    assert_eq!(super::section_pieces(&points, false), Err(super::RUNS_BACK));
    let mut doc = Document::default();
    assert!(doc.add_section_line(points, 3000.0, "A").is_none());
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
fn a_copy_keeps_side_and_depth_takes_the_next_letter_and_its_own_view() {
    let (mut doc, object) = line_doc();
    assert!(doc.flip_section_line(object));
    let original_view = link(&mut doc, object, "A-view");
    let copy = doc.copy(&[object], [100.0, 0.0, 0.0])[0];
    let made = doc.section_line(copy).expect("the copy's record").clone();
    assert!(made.flip);
    assert_eq!(made.depth, 3000.0);
    assert_eq!(made.reference, "B");
    assert!(made.view.is_some() && made.view != Some(original_view));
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

#[test]
fn a_mark_is_in_its_lines_group_so_a_click_on_it_picks_the_line() {
    let (doc, object) = line_doc();
    let marks = doc.section_line(object).expect("the line").marks.clone();
    assert!(!marks.is_empty());
    let group = doc.state().object(object).and_then(|o| o.group);
    assert!(group.is_some());
    for mark in marks {
        assert_eq!(doc.state().object(mark).and_then(|o| o.group), group);
    }
}

#[test]
fn deleting_a_line_removes_its_marks_and_undo_brings_them_back() {
    let (mut doc, object) = line_doc();
    let before = doc.state().clone();
    let marks = doc.section_line(object).expect("the line").marks.clone();
    doc.remove(&[object]);
    doc.record_change(before);
    assert!(doc.state().section_lines.is_empty());
    for mark in &marks {
        assert!(
            doc.state().object(*mark).is_none(),
            "mark {mark} is left behind"
        );
    }
    assert!(doc.undo());
    assert!(doc.section_line(object).is_some());
    for mark in &marks {
        assert!(doc.state().object(*mark).is_some(), "mark {mark} not back");
    }
}

#[test]
fn a_copy_gets_its_own_marks_in_its_own_group() {
    let (mut doc, object) = line_doc();
    let copy = doc.copy(&[object], [100.0, 0.0, 0.0])[0];
    let made = doc.section_line(copy).expect("the copy's record").clone();
    assert!(!made.marks.is_empty());
    assert!(
        !made
            .marks
            .iter()
            .any(|m| doc.section_line(object).expect("line").marks.contains(m))
    );
    let group = doc.state().object(copy).and_then(|o| o.group);
    assert!(group.is_some() && group != doc.state().object(object).and_then(|o| o.group));
    for mark in made.marks {
        assert_eq!(doc.state().object(mark).and_then(|o| o.group), group);
    }
}
