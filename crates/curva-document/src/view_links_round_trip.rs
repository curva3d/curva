//! A detail keeps following its own view through a save and a reopen of a Curva file (spec
//! `layouts-and-views-panels.md` §2.3): the file keeps each view's id and each link, so a view
//! changed after reopening still moves only the detail that is linked to it.

use super::layouts::{Detail, paper_size};
use super::{Document, SavedView};
use curva_kernel::Curve;

/// A saved view with these settings. Built from JSON, so it does not name the fields a branch
/// may not have yet; the fields left out are `None`.
fn view(name: &str, target: [f64; 3]) -> SavedView {
    serde_json::from_value(serde_json::json!({
        "name": name,
        "kind": "Top",
        "target": target,
        "yaw": 0.0,
        "pitch": 0.0,
        "distance": 5.0,
        "parallel": true,
        "locked": false,
        "scale": 0.02,
    }))
    .unwrap()
}

#[test]
fn each_detail_still_follows_its_own_view_after_a_save_and_reopen() {
    let folder = std::env::temp_dir().join(format!("curva-links-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("links.curva");
    let mut doc = Document::default();
    let sheet_a = doc.add_layout("A".to_owned(), paper_size("A3").unwrap(), true);
    let sheet_b = doc.add_layout("B".to_owned(), paper_size("A3").unwrap(), true);
    let mut frame_ids = Vec::new();
    for sheet in [sheet_a, sheet_b] {
        doc.set_space(Some(sheet));
        let line = Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap();
        let frame = doc.add_shape(crate::Shape::Curve(line));
        doc.set_space(None);
        doc.add_detail(
            sheet,
            Detail {
                crop: None,
                frame,
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 5.0,
                scale: Some(0.02),
                display: "Shaded".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        frame_ids.push(frame);
    }
    doc.save_view(view("One", [1.0, 0.0, 0.0]));
    doc.save_view(view("Two", [2.0, 0.0, 0.0]));
    let one = doc.saved_view("One").unwrap().id;
    let two = doc.saved_view("Two").unwrap().id;
    for (frame, id) in frame_ids.iter().zip([one, two]) {
        assert!(doc.link_detail_to_view(*frame, Some(id)));
    }
    doc.write_copy(&path).unwrap();
    let mut back = Document::open(&path).unwrap();
    std::fs::remove_dir_all(&folder).ok();
    assert_eq!(back.detail_view(frame_ids[0]).unwrap().name, "One");
    assert_eq!(back.detail_view(frame_ids[1]).unwrap().name, "Two");
    back.save_view(view("One", [9.0, 0.0, 0.0]));
    assert_eq!(
        back.detail_view(frame_ids[0]).unwrap().target,
        [9.0, 0.0, 0.0]
    );
    assert_eq!(
        back.detail_view(frame_ids[1]).unwrap().target,
        [2.0, 0.0, 0.0]
    );
}
