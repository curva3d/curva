//! A door change rebuilds only its host wall (with its neighbours for the joints). The result
//! must match a whole-group rebuild after a mix of edits.
use crate::commands::run;
use curva_architecture::builder::set_full_group_rebuild;

/// Every object's built copy, as text, after a mix of edits: doors added (one near a corner),
/// one removed, a wall moved, and a door added after the move.
fn built_copies(full: bool) -> Vec<(u64, String)> {
    set_full_group_rebuild(full);
    let mut doc = curva_document::Document::default();
    run(&mut doc, &["wall", "Thickness", "300", "height", "3000", "0,0", "6000,0", ""]);
    run(&mut doc, &["wall", "Thickness", "300", "height", "3000", "6000,0", "6000,4000", ""]);
    run(&mut doc, &["wall", "Thickness", "300", "height", "3000", "6000,4000", "0,4000", ""]);
    run(&mut doc, &["wall", "Thickness", "300", "height", "3000", "0,4000", "0,0", ""]);
    run(&mut doc, &["wall", "Thickness", "300", "height", "3000", "3000,0", "3000,-3000", ""]);
    run(&mut doc, &["door", "1500,0"]);
    run(&mut doc, &["door", "600,0"]);
    run(&mut doc, &["door", "6000,2000"]);
    run(&mut doc, &["door", "3000,-1500"]);
    // One door goes.
    let objects = doc.selectable();
    let first_door = objects.iter().copied().find(|&id| doc.opo_object(id).is_some_and(|o| o.host.is_some()));
    if let Some(door) = first_door {
        doc.remove(&[door]);
    }
    // A wall moves, and a door goes on it after the move.
    let wall = objects[1];
    doc.translate(&[wall], [500.0, 0.0, 0.0]);
    run(&mut doc, &["door", "4000,0"]);
    let mut out = Vec::new();
    for id in doc.selectable() {
        let text = doc
            .opo_object(id)
            .and_then(|o| o.built)
            .and_then(|b| doc.definitions().iter().find(|d| d.id == b))
            .map(|d| format!("{:?}", d.objects))
            .unwrap_or_default();
        out.push((id, text));
    }
    set_full_group_rebuild(false);
    out
}

#[test]
fn a_door_rebuild_matches_a_whole_group_rebuild_after_a_mix_of_edits() {
    let per_host = built_copies(false);
    let whole = built_copies(true);
    assert_eq!(per_host.len(), whole.len(), "the same objects");
    assert!(per_host.iter().any(|(_, text)| !text.is_empty()), "copies were built");
    for (a, b) in per_host.iter().zip(&whole) {
        assert_eq!(a.0, b.0);
        assert!(same_text(&a.1, &b.1), "object {} differs", a.0);
    }
}

/// The same text, with numbers equal to a micrometre: the two builds may differ in the last digits
/// of a placement that is zero.
fn same_text(a: &str, b: &str) -> bool {
    let split = |s: &str| -> Vec<String> {
        s.split(|c: char| " ,[](){}:".contains(c))
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let (ta, tb) = (split(a), split(b));
    ta.len() == tb.len()
        && ta.iter().zip(&tb).all(|(x, y)| {
            x == y
                || matches!((x.parse::<f64>(), y.parse::<f64>()), (Ok(p), Ok(q)) if (p - q).abs() < 1e-6)
        })
}
