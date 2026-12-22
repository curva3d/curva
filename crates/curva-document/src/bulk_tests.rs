//! Bulk edits on many objects at once: selecting, removing, moving and copying must each give
//! the same result as they did one object at a time (#913).

use crate::Document;
use curva_kernel::Curve;

/// A document of `count` short lines along x, and their ids.
fn lines(count: u32) -> (Document, Vec<u64>) {
    let mut doc = Document::default();
    let ids = (0..count)
        .map(|i| {
            let x = f64::from(i);
            doc.add(Curve::line([x, 0.0, 0.0], [x + 1.0, 0.0, 0.0]).unwrap())
        })
        .collect();
    (doc, ids)
}

#[test]
fn bulk_select_remove_move_and_copy_on_many_objects() {
    let (mut doc, ids) = lines(20_000);

    doc.select(&ids);
    assert_eq!(doc.selection().len(), 20_000);
    doc.select(&[ids[0], 999_999_999]);
    assert_eq!(
        doc.selection(),
        vec![ids[0]],
        "ids that do not exist are ignored"
    );

    let before: Vec<_> = doc
        .state()
        .objects
        .iter()
        .map(|o| o.shape.clone())
        .collect();
    doc.translate(&ids[10_000..], [0.0, 5.0, 0.0]);
    let moved = doc
        .state()
        .objects
        .iter()
        .zip(&before)
        .enumerate()
        .filter(|(_, (now, was))| now.shape != **was)
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    assert_eq!(moved, (10_000..20_000).collect::<Vec<_>>());

    doc.select(&ids);
    doc.remove(&ids[..10_000]);
    assert_eq!(doc.state().objects.len(), 10_000);
    assert_eq!(doc.selection().len(), 10_000);

    let copies = doc.copy(&ids[10_000..11_000], [0.0, 0.0, 1.0]);
    assert_eq!(copies.len(), 1_000);
    assert_eq!(doc.state().objects.len(), 11_000);
}

#[test]
fn show_brings_back_many_hidden_objects() {
    let (mut doc, ids) = lines(20_000);
    doc.hide(&ids[..10_000]);
    assert_eq!(
        doc.state().objects.iter().filter(|o| o.hidden).count(),
        10_000
    );
    doc.select(&ids[..10_000]);
    assert_eq!(doc.show(&ids), 10_000, "only the hidden ones are shown");
    assert!(doc.state().objects.iter().all(|o| !o.hidden));
    assert!(
        doc.selection().is_empty(),
        "shown objects are left unselected"
    );
}

#[test]
fn hide_group_ungroup_and_rename_on_many_objects_keep_their_results() {
    let (mut doc, ids) = lines(20_000);
    doc.select(&ids);
    doc.hide(&ids[..10_000]);
    assert_eq!(
        doc.state().objects.iter().filter(|o| o.hidden).count(),
        10_000
    );
    assert_eq!(
        doc.selection().len(),
        10_000,
        "hidden objects leave the selection"
    );

    let group = doc.group(&ids[5_000..15_000]);
    let grouped = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.group == Some(group))
        .count();
    assert_eq!(grouped, 10_000);

    let broken = doc.ungroup(&ids[10_000..12_000]);
    assert_eq!(broken, 1, "one group is broken up");
    assert_eq!(
        doc.state()
            .objects
            .iter()
            .filter(|o| o.group == Some(group))
            .count(),
        0
    );

    doc.rename(&ids[..3], "wall");
    let named: Vec<u64> = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.name == "wall")
        .map(|o| o.id)
        .collect();
    assert_eq!(named, ids[..3].to_vec());
}

#[test]
fn lock_colour_linetype_text_and_groups_on_many_objects_keep_their_results() {
    let (mut doc, ids) = lines(20_000);
    assert_eq!(doc.lock(&ids[..10_000]), 10_000);
    assert_eq!(
        doc.state().objects.iter().filter(|o| o.locked).count(),
        10_000
    );
    assert_eq!(doc.unlock(&ids[..4_000]), 4_000);
    assert_eq!(
        doc.state().objects.iter().filter(|o| o.locked).count(),
        6_000
    );

    doc.set_colour(&ids[..100], Some([1.0, 0.0, 0.0]));
    let coloured: Vec<u64> = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.colour.is_some())
        .map(|o| o.id)
        .collect();
    assert_eq!(coloured, ids[..100].to_vec());

    doc.set_user_text(&ids[5..7], "key", "value");
    let texted: Vec<u64> = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.user_text.get("key").map(String::as_str) == Some("value"))
        .map(|o| o.id)
        .collect();
    assert_eq!(texted, ids[5..7].to_vec());

    let (group, created) = doc.add_to_group(&ids[10_000..12_000], "pair");
    assert!(created);
    assert_eq!(
        doc.state()
            .objects
            .iter()
            .filter(|o| o.group == Some(group))
            .count(),
        2_000
    );
}

#[test]
fn last_changed_leaves_out_renamed_hidden_and_recoloured_objects() {
    let (mut doc, ids) = lines(1_000);
    let before = doc.state().clone();
    doc.translate(&[ids[1]], [0.0, 1.0, 0.0]);
    doc.rename(&[ids[2]], "renamed");
    doc.hide(&[ids[3]]);
    doc.set_colour(&[ids[4]], Some([0.0, 1.0, 0.0]));
    doc.record_change(before);
    assert_eq!(doc.last_changed(), vec![ids[1]]);
}

#[test]
fn last_changed_answers_the_same_after_undo_redo_and_delete() {
    let (mut doc, ids) = lines(10);
    assert!(doc.last_changed().is_empty(), "nothing recorded yet");
    let before = doc.state().clone();
    doc.translate(&[ids[5]], [0.0, 1.0, 0.0]);
    doc.record_change(before);
    assert_eq!(doc.last_changed(), vec![ids[5]]);
    doc.undo();
    assert_eq!(
        doc.last_changed(),
        vec![ids[5]],
        "as before undo: the change still stands"
    );
    doc.redo();
    assert_eq!(doc.last_changed(), vec![ids[5]]);
    doc.remove(&[ids[5]]);
    assert!(
        doc.last_changed().is_empty(),
        "a deleted object is left out"
    );
}
