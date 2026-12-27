//! Tests of the gumball: its double click, its copy keys and its drag's changes.

use super::*;

#[test]
fn a_second_click_on_the_same_handle_soon_after_is_a_double_click() {
    let start = std::time::Instant::now();
    let soon = start + std::time::Duration::from_millis(200);
    let late = start + std::time::Duration::from_millis(900);
    let first = Some((Handle::Move(0), start));
    assert!(is_double(first, Handle::Move(0), soon));
    assert!(!is_double(first, Handle::Move(1), soon));
    assert!(!is_double(first, Handle::Move(0), late));
    assert!(!is_double(None, Handle::Move(0), soon));
}

#[test]
fn tapping_alt_during_a_drag_switches_copying() {
    assert!(copy_after(false, false, true), "Alt goes down: copy");
    assert!(copy_after(true, true, true), "held down: still copying");
    assert!(copy_after(true, false, false), "let go: still copying");
    assert!(!copy_after(true, false, true), "tapped again: no copy");
}

/// A drag's copying after Alt as it was at the press and at each frame after.
fn copies(at_press: bool, frames: &[bool]) -> bool {
    let mut drag = GumballDrag {
        pane: 0,
        handle: Handle::Move(0),
        size: [800.0, 600.0],
        from: [0.0; 2],
        now: [0.0; 2],
        even: false,
        ctrl: false,
        copy: false,
        alt_was: false,
        arrow_extrude: false,
        relocate: false,
    };
    drag.take_alt(at_press);
    for &alt in frames {
        drag.take_alt(alt);
    }
    drag.copy
}

#[test]
fn alt_held_before_the_press_copies_and_a_tap_still_switches_it() {
    assert!(
        copies(true, &[true, true]),
        "Alt held, then pressed and dragged: a copy"
    );
    assert!(
        copies(true, &[true, false, false]),
        "let go during the drag: still a copy"
    );
    assert!(
        !copies(true, &[false, true]),
        "tapped again: the original moves"
    );
    assert!(
        !copies(false, &[false, false]),
        "no Alt: the original moves"
    );
    assert!(
        copies(false, &[true, false]),
        "tapped during the drag: a copy"
    );
}

#[test]
fn the_pointer_tag_shows_a_plus_before_what_a_copying_drag_amounts_to() {
    let amount = || Some("1000 mm".to_owned());
    assert_eq!(tag_text(amount(), true).as_deref(), Some("+ 1000 mm"));
    assert_eq!(tag_text(amount(), false).as_deref(), Some("1000 mm"));
    assert_eq!(
        tag_text(None, true).as_deref(),
        Some("+"),
        "Alt over a handle"
    );
    assert_eq!(tag_text(None, false), None);
}

#[test]
fn the_gumball_extrudes_curves_into_surfaces_and_flat_surfaces_into_solids() {
    let up = [0.0, 0.0, 1.0];
    let line = Shape::Curve(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
    let wall = gumball_extruded(&line, up, 5.0).unwrap().unwrap();
    assert!(!wall.is_solid());
    let square = Curve::polyline(
        vec![
            [0.0; 3],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
        ],
        true,
    )
    .unwrap();
    let block = gumball_extruded(&Shape::Curve(square.clone()), up, 5.0)
        .unwrap()
        .unwrap();
    assert!(block.is_solid());
    let sheet = curva_kernel::Body::planar(&[square]).unwrap();
    let slab = gumball_extruded(&Shape::Body(sheet), up, 5.0)
        .unwrap()
        .unwrap();
    assert!(slab.is_solid());
    assert!((slab.volume().unwrap() - 500.0).abs() < 1e-3);
    assert!(gumball_extruded(&Shape::Body(slab), up, 5.0).is_none());
}

#[test]
fn ctrl_shift_presses_go_to_the_parts_not_the_gumball() {
    let keys = |command, shift| egui::Modifiers {
        command,
        shift,
        ..egui::Modifiers::NONE
    };
    assert!(picks_parts_instead(keys(true, true)));
    assert!(!picks_parts_instead(keys(false, false)));
    assert!(!picks_parts_instead(keys(true, false)));
    assert!(!picks_parts_instead(keys(false, true)));
}
