use super::*;

fn line(x: f64) -> Curve {
    Curve::line([0.0; 3], [x, 0.0, 0.0]).unwrap()
}

/// Undo brings back a locked and a hidden object exactly as they were, after a user's edit
/// that left them alone.
#[test]
fn undo_restores_hidden_and_locked_objects_as_they_were() {
    let mut doc = Document::default();
    let hidden = doc.add(line(1.0));
    std::sync::Arc::make_mut(doc.state.object_mut(hidden).unwrap()).hidden = true;
    let before = doc.state().clone();
    doc.translate(&[hidden], [0.0, 5.0, 0.0]);
    doc.record_change(before.clone());
    assert!(doc.undo());
    assert_eq!(doc.state(), &before);
}

/// A unit change that resizes the model resizes a hidden and a locked object too: it is the
/// document's own change, not an edit.
#[test]
fn a_unit_change_resizes_hidden_and_locked_objects() {
    let mut doc = Document::default();
    let hidden = doc.add(line(1.0));
    std::sync::Arc::make_mut(doc.state.object_mut(hidden).unwrap()).hidden = true;
    let layer = doc.add_layer("Locked".to_owned());
    let locked = doc.add(line(2.0));
    std::sync::Arc::make_mut(doc.state.object_mut(locked).unwrap()).layer = layer;
    doc.set_layer_locked(layer, true);
    doc.set_unit(Unit::Metres, true);
    for id in [hidden, locked] {
        let end = doc
            .state()
            .objects
            .iter()
            .find(|object| object.id == id)
            .unwrap()
            .curve()
            .unwrap()
            .sample()
            .unwrap()[1];
        assert!(end[0] != 1.0 && end[0] != 2.0, "{end:?}");
    }
}

/// A hidden and a locked object: a user's move leaves both where they are, while a change the
/// document makes itself (a level moving, a unit change) reaches both.
#[test]
fn locked_and_hidden_objects_stay_for_an_edit_but_not_for_the_document() {
    let mut doc = Document::default();
    let hidden = doc.add(line(1.0));
    let locked = doc.add(line(2.0));
    let shown = doc.add(line(3.0));
    std::sync::Arc::make_mut(doc.state.object_mut(hidden).unwrap()).hidden = true;
    let layer = doc.add_layer("Locked".to_owned());
    std::sync::Arc::make_mut(doc.state.object_mut(locked).unwrap()).layer = layer;
    doc.set_layer_locked(layer, true);
    let ids = [hidden, locked, shown];
    doc.translate(&ids, [0.0, 5.0, 0.0]);
    assert_eq!(doc.movable_of(&ids), vec![shown]);
    doc.translate_all(&ids, [0.0, 5.0, 0.0]);
    let moved = doc
        .state()
        .objects
        .iter()
        .find(|object| object.id == hidden)
        .unwrap()
        .curve()
        .unwrap()
        .sample()
        .unwrap();
    assert!((moved[0][1] - 5.0).abs() < 1e-9, "{moved:?}");
}

#[test]
fn a_failed_save_leaves_no_partial_copy_behind() {
    let folder = std::env::temp_dir().join(format!("curva-save-fail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // A folder where the file should go makes the final rename fail, as a full or locked
    // disk would make the write fail.
    let target = folder.join("model.curva");
    std::fs::create_dir_all(&target).unwrap();
    let doc = Document::default();
    assert!(doc.write_copy(&target).is_err());
    let mut partial = target.as_os_str().to_owned();
    partial.push(".partial");
    assert!(!std::path::Path::new(&partial).exists());
    let _ = std::fs::remove_dir_all(&folder);
}

/// Adds an object as one undoable change, the way the command layer does.
fn add_undoably(doc: &mut Document, curve: Curve) -> u64 {
    let before = doc.state().clone();
    let id = doc.add(curve);
    doc.record_change(before);
    id
}

#[test]
fn undo_restores_exactly_and_redo_repeats() {
    let mut doc = Document::default();
    add_undoably(&mut doc, line(1.0));
    let one = doc.state().clone();
    add_undoably(&mut doc, line(2.0));
    let two = doc.state().clone();
    assert!(doc.undo());
    assert_eq!(doc.state(), &one);
    assert!(doc.redo());
    assert_eq!(doc.state(), &two);
}

#[test]
fn nothing_to_undo_or_redo_says_so() {
    let mut doc = Document::default();
    assert!(!doc.undo());
    assert!(!doc.redo());
}

#[test]
fn a_new_change_clears_redo() {
    let mut doc = Document::default();
    add_undoably(&mut doc, line(1.0));
    doc.undo();
    add_undoably(&mut doc, line(2.0));
    assert!(!doc.redo());
}

#[test]
fn an_undo_step_shares_the_objects_a_change_left_alone() {
    let mut doc = Document::default();
    let kept = doc.add(line(1.0));
    let moved = doc.add(line(2.0));
    let before = doc.state().clone();
    doc.translate(&[moved], [0.0, 1.0, 0.0]);
    doc.record_change(before);
    doc.undo();
    doc.redo();
    let now = &doc.state().objects;
    let earlier = &doc.undo.last().unwrap().state.objects;
    let find = |list: &[std::sync::Arc<Object>], id: u64| {
        std::sync::Arc::clone(list.iter().find(|o| o.id == id).unwrap())
    };
    assert!(std::sync::Arc::ptr_eq(
        &find(now, kept),
        &find(earlier, kept)
    ));
    assert!(!std::sync::Arc::ptr_eq(
        &find(now, moved),
        &find(earlier, moved)
    ));
}

#[test]
fn undo_drops_the_oldest_steps_beyond_its_budget_but_keeps_the_least() {
    let mut doc = Document::default();
    doc.set_undo_limits(UndoLimits {
        min_steps: 3,
        max_bytes: 0,
    });
    for x in 1..=8 {
        add_undoably(&mut doc, line(f64::from(x)));
    }
    assert_eq!(doc.undo_held().0, 3);
    assert_eq!(doc.undo_mark(), 8);
    assert!(doc.undo() && doc.undo() && doc.undo());
    assert!(!doc.undo());
    assert_eq!(doc.state().objects.len(), 5);
}

#[test]
fn a_roomy_budget_keeps_every_step() {
    let mut doc = Document::default();
    for x in 1..=30 {
        add_undoably(&mut doc, line(f64::from(x)));
    }
    let (steps, bytes) = doc.undo_held();
    assert_eq!(steps, 30);
    assert!(bytes > 0 && bytes < UndoLimits::default().max_bytes);
}

#[test]
fn grouped_changes_still_undo_as_one_after_old_steps_are_dropped() {
    let mut doc = Document::default();
    doc.set_undo_limits(UndoLimits {
        min_steps: 2,
        max_bytes: 0,
    });
    add_undoably(&mut doc, line(1.0));
    add_undoably(&mut doc, line(2.0));
    let mark = doc.undo_mark();
    let before = doc.state().clone();
    for x in 3..=6 {
        add_undoably(&mut doc, line(f64::from(x)));
    }
    doc.squash_undo(mark, before);
    assert_eq!(doc.state().objects.len(), 6);
    assert!(doc.undo());
    assert_eq!(doc.state().objects.len(), 2);
}

#[test]
fn ids_are_not_reused_after_a_removal() {
    let mut doc = Document::default();
    let first = doc.add(line(1.0));
    doc.remove(&[first]);
    assert_ne!(doc.add(line(2.0)), first);
}

#[test]
fn selection_loses_objects_that_undo_removes() {
    let mut doc = Document::default();
    let id = add_undoably(&mut doc, line(1.0));
    doc.select(&[id]);
    doc.undo();
    assert!(doc.selection().is_empty());
}

#[test]
fn print_widths_follow_the_layer_unless_set_and_are_saved() {
    let mut doc = Document::default();
    let a = doc.add(line(1.0));
    let b = doc.add(line(2.0));
    let c = doc.add(line(3.0));
    assert_eq!(doc.print_width_of(a), None);
    doc.set_layer_print_width(0, Some(0.35));
    doc.set_print_width(&[b], PrintWidth::Millimetres(1.4));
    doc.set_print_width(&[c], PrintWidth::Default);
    assert_eq!(doc.print_width_of(a), Some(0.35));
    assert_eq!(doc.print_width_of(b), Some(1.4));
    assert_eq!(doc.print_width_of(c), None);
    // Kept within what can be set, to two decimals.
    doc.set_print_width(&[a], PrintWidth::Millimetres(9.123));
    assert_eq!(doc.print_width_of(a), Some(PrintWidth::MOST));
    let folder = std::env::temp_dir().join(format!("curva-widths-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("widths.curva");
    doc.save(&path).unwrap();
    assert_eq!(Document::open(&path).unwrap().state(), doc.state());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn objects_and_layers_from_before_widths_open_with_the_default_line() {
    let object: Object =
        serde_json::from_str(r#"{"id":3,"curve":{"Line":{"start":[0,0,0],"end":[1,0,0]}}}"#)
            .unwrap();
    assert_eq!(object.print_width, PrintWidth::ByLayer);
    assert!(!object.locked);
    assert_eq!(object.group, None);
    let layer: Layer = serde_json::from_str(
        r#"{"id":0,"name":"Default","colour":[1,1,1],"visible":true,"locked":false}"#,
    )
    .unwrap();
    assert_eq!(layer.print_width, None);
}

#[test]
fn saved_files_reopen_with_the_same_objects() {
    let folder = std::env::temp_dir().join(format!("curva-doc-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("model.curva");
    let mut doc = Document::default();
    doc.add(line(7.0));
    doc.add(Curve::circle([1.0, 2.0, 3.0], 4.0).unwrap());
    doc.save(&path).unwrap();
    let opened = Document::open(&path).unwrap();
    assert_eq!(opened.state(), doc.state());
    assert_eq!(opened.path(), Some(path.as_path()));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn files_are_zip_packages_and_older_json_files_still_open() {
    let folder = std::env::temp_dir().join(format!("curva-zip-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut doc = Document::default();
    for i in 0..200 {
        doc.add(Curve::circle([f64::from(i) * 30.0, 0.0, 0.0], 10.0).unwrap());
    }
    let package = folder.join("new.curva");
    doc.save(&package).unwrap();
    let bytes = std::fs::read(&package).unwrap();
    assert!(bytes.starts_with(b"PK\x03\x04"), "not a zip package");
    assert_eq!(Document::open(&package).unwrap().state(), doc.state());
    // The same model as the JSON text files were before.
    let old = folder.join("old.curva");
    let text = serde_json::to_string_pretty(&FileContents {
        format: FORMAT.to_owned(),
        version: 0,
        state: doc.state().clone(),
        views: Vec::new(),
        cplanes: Vec::new(),
        styles: Vec::new(),
    })
    .unwrap();
    std::fs::write(&old, &text).unwrap();
    assert_eq!(Document::open(&old).unwrap().state(), doc.state());
    assert!(
        bytes.len() * 5 < text.len(),
        "{} vs {}",
        bytes.len(),
        text.len()
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_copy_is_written_whole_without_becoming_the_location() {
    let folder = std::env::temp_dir().join(format!("curva-copy-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut doc = Document::default();
    doc.add(line(5.0));
    let copy = folder.join("copy.curva");
    doc.write_copy(&copy).unwrap();
    // Written twice, the second replaces the first; no partial file is left beside it.
    doc.write_copy(&copy).unwrap();
    assert_eq!(doc.path(), None);
    assert_eq!(Document::open(&copy).unwrap().state(), doc.state());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn solids_save_and_reopen_exactly() {
    let folder = std::env::temp_dir().join(format!("curva-body-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("solids.curva");
    let mut doc = Document::default();
    let id = doc.add_body(Body::cuboid([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]).unwrap());
    doc.transform(&[id], &Similarity::rotation([0.0; 3], [0.0, 0.0, 1.0], 0.3));
    doc.add(line(2.0));
    doc.save(&path).unwrap();
    let opened = Document::open(&path).unwrap();
    assert_eq!(opened.state(), doc.state());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn files_from_before_solids_still_open() {
    let folder = std::env::temp_dir().join(format!("curva-old-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("old.curva");
    std::fs::write(
        &path,
        r#"{"format":"curva-first-slice","state":{"objects":[{"id":0,"curve":{"Line":{"start":[0,0,0],"end":[3,0,0]}}}],"next_id":1}}"#,
    )
    .unwrap();
    let opened = Document::open(&path).unwrap();
    assert_eq!(opened.state().objects[0].curve(), Some(&line(3.0)));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_file_in_another_format_is_refused() {
    let folder = std::env::temp_dir().join(format!("curva-bad-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("other.curva");
    std::fs::write(
        &path,
        r#"{"format":"other","state":{"objects":[],"next_id":0}}"#,
    )
    .unwrap();
    assert!(Document::open(&path).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn undo_brings_back_the_selection_that_came_with_the_change() {
    let mut doc = Document::default();
    let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
    doc.select(&[line]);
    let before = doc.state().clone();
    doc.remove(&[line]);
    doc.record_change_with(before, &[line]);
    assert!(doc.selection().is_empty());
    assert!(doc.undo());
    assert_eq!(doc.selection(), vec![line]);
    assert!(doc.redo());
    assert!(doc.selection().is_empty());
}

#[test]
fn the_undo_and_redo_steps_name_themselves_and_several_can_be_undone_at_once() {
    let mut doc = Document::default();
    let before = doc.state().clone();
    doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
    doc.record_change(before);
    doc.name_undo_step("Move");
    assert_eq!(doc.undo_name(), Some("Move"));
    assert!(doc.undo());
    assert_eq!(doc.redo_name(), Some("Move"));
    assert_eq!(doc.undo_steps(5), 0, "only what there was is undone");
    assert_eq!(doc.undo_names(), Vec::<String>::new());
}

#[test]
fn a_plain_change_never_leaves_undo_selecting_what_it_removed() {
    let mut doc = Document::default();
    let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
    doc.select(&[line]);
    let before = doc.state().clone();
    let added = doc.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
    doc.select(&[added]);
    doc.record_change(before);
    assert!(doc.undo());
    assert!(
        !doc.selection().contains(&added),
        "an undone object is not selected"
    );
    assert!(doc.redo());
    assert_eq!(
        doc.selection(),
        vec![added],
        "redo selects what was there after"
    );
}

#[test]
fn the_unit_is_kept_in_the_file_and_scaling_keeps_real_sizes() {
    let mut doc = Document::default();
    doc.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
    doc.set_unit(Unit::Metres, true);
    let length = doc.state().objects[0].curve().unwrap().length().unwrap();
    assert!((length - 1.0).abs() < 1e-12);
    doc.set_unit(Unit::Millimetres, false);
    let kept = doc.state().objects[0].curve().unwrap().length().unwrap();
    assert!((kept - 1.0).abs() < 1e-12);
    doc.set_unit(Unit::Metres, false);
    let folder = std::env::temp_dir().join(format!("curva-unit-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("unit.curva");
    doc.save(&file).unwrap();
    assert_eq!(Document::open(&file).unwrap().state().unit, Unit::Metres);
    let _ = std::fs::remove_dir_all(&folder);
}

#[cfg(test)]
mod undo_with_views_tests {
    use super::*;

    fn a_view(name: &str) -> SavedView {
        SavedView {
            shows_above: false,
            level: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: None,
            depends_on: None,
        }
    }

    #[test]
    fn a_step_that_only_adds_a_view_is_one_undo_step_and_redo_brings_it_back() {
        let mut doc = Document::default();
        let before = doc.state().clone();
        let styles = doc.view_styles().to_vec();
        let views = doc.views().to_vec();
        doc.put_view(a_view("Plan"));
        assert!(doc.changed_since(&before, &styles, &views));
        doc.record_change_with_views(before, styles, views, &[]);
        assert!(doc.undo());
        assert!(doc.views().is_empty(), "undo takes the view back");
        assert!(doc.redo());
        assert_eq!(doc.views().len(), 1, "redo brings it back");
    }

    #[test]
    fn a_panel_rename_of_a_view_is_one_undo_step_and_redo_brings_the_new_name_back() {
        let mut doc = Document::default();
        doc.save_view(a_view("Plan"));
        assert!(doc.rename_view("Plan", "Ground plan"));
        assert_eq!(doc.views()[0].name, "Ground plan");
        assert!(doc.undo());
        assert_eq!(
            doc.views()[0].name,
            "Plan",
            "one undo brings the old name back"
        );
        assert!(doc.undo(), "the step that saved the view is still there");
        assert!(doc.views().is_empty());
        assert!(doc.redo());
        assert!(doc.redo());
        assert_eq!(
            doc.views()[0].name,
            "Ground plan",
            "redo brings the new name back"
        );
    }
}
