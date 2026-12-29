use super::*;
use crate::scenes::{forget_ghosts_on_move, only_hidden};
use eframe::egui::{pos2, vec2};

#[test]
fn showselected_draws_the_hidden_objects_alone_as_if_shown() {
    let mut doc = curva_document::Document::default();
    let line = |y: f64| curva_kernel::Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap();
    let shown = doc.add(line(0.0));
    let hidden = doc.add(line(1.0));
    let off_layer = doc.add(line(2.0));
    let off = doc.add_layer("Off".to_owned());
    doc.move_to_layer(&[off_layer], off);
    doc.hide(&[hidden, off_layer]);
    doc.set_layer_visible(off, false);
    let alone = only_hidden(&doc, doc.state());
    let ids: Vec<(u64, bool)> = alone.objects.iter().map(|o| (o.id, o.hidden)).collect();
    assert_eq!(ids, vec![(hidden, false)]);
    assert!(doc.state().objects.iter().any(|o| o.id == shown));
}

fn area() -> egui::Rect {
    egui::Rect::from_min_size(pos2(10.0, 20.0), vec2(800.0, 600.0))
}

#[test]
fn four_viewports_fill_the_area_without_overlapping() {
    let rects = pane_rects(area(), Shown::Four, Split::HALVES);
    assert_eq!(rects.len(), VIEW_SLOTS);
    for (index, (_, one)) in rects.iter().enumerate() {
        assert!(area().contains_rect(*one));
        for (_, other) in &rects[index + 1..] {
            assert!(!one.intersects(*other));
        }
    }
}

#[test]
fn viewports_are_arranged_as_in_rhino() {
    let panes = standard_panes();
    let rects = pane_rects(area(), Shown::Four, Split::HALVES);
    let at = |view: StandardView| {
        let index = panes.iter().position(|pane| pane.view == view).unwrap();
        rects
            .iter()
            .find(|(pane, _)| *pane == index)
            .unwrap()
            .1
            .center()
    };
    let (top, perspective) = (at(StandardView::Top), at(StandardView::Perspective));
    let (front, right) = (at(StandardView::Front), at(StandardView::Right));
    assert!(top.x < perspective.x && top.y < front.y);
    assert!(front.x < right.x && perspective.y < right.y);
    assert_eq!(panes[PERSPECTIVE].view, StandardView::Perspective);
}

#[test]
fn a_maximised_viewport_fills_the_area_alone() {
    assert_eq!(
        pane_rects(area(), Shown::One(2), Split::HALVES),
        [(2, area())]
    );
}

#[test]
fn a_viewport_size_is_never_zero() {
    let squashed = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 0.0));
    assert_eq!(pane_size(squashed), [1.0, 1.0]);
}

#[test]
fn a_viewport_can_take_a_plane_of_its_own_and_lose_it_again() {
    let mut pane = Pane::new(StandardView::Top);
    let raised = CPlane {
        origin: [0.0, 0.0, 5.0],
        ..CPlane::WORLD_XY
    };
    pane.set_plane(raised);
    assert_eq!(pane.plane, raised);
    assert_eq!(
        pane.grid.len(),
        grid_lines_in(&raised, &pane.grid_look, [0.0; 3]).len()
    );
    assert!(pane.grid.iter().all(|v| v.position[2] == 5.0));
    pane.set_plane(pane.view.plane());
    assert_eq!(pane.plane, CPlane::WORLD_XY);
}

#[test]
fn ghosts_do_not_outlive_a_preview_that_ended_when_the_origin_moves() {
    let mut ghosted = (Vec::new(), Arc::new(Vec::new()));
    let body = curva_kernel::Body::cuboid([0.0; 3], [1000.0; 3]).unwrap();
    let drawn = ghost_faces_of(&mut ghosted, vec![body], [0.0; 3]);
    assert!(!drawn.is_empty());
    // The command ends in the same refresh that moves the origin, so no body is previewed.
    let moved = [3000.0, 0.0, 1000.0];
    forget_ghosts_on_move(&mut ghosted, [0.0; 3], moved);
    let after = ghost_faces_of(&mut ghosted, Vec::new(), moved);
    assert!(
        after.is_empty(),
        "{} ghosted corners are still drawn",
        after.len()
    );
}

#[test]
fn ghosts_of_a_still_preview_are_measured_again_from_a_moved_origin() {
    let mut ghosted = (Vec::new(), Arc::new(Vec::new()));
    let body = curva_kernel::Body::cuboid([0.0; 3], [1000.0; 3]).unwrap();
    let (from, to) = ([0.0; 3], [3000.0, 0.0, 1000.0]);
    ghost_faces_of(&mut ghosted, vec![body.clone()], from);
    forget_ghosts_on_move(&mut ghosted, from, to);
    let moved = ghost_faces_of(&mut ghosted, vec![body.clone()], to);
    let meshes = vec![body.mesh().unwrap()];
    assert_eq!(moved.as_slice(), ghost_faces(&meshes, to).as_slice());
    assert_ne!(moved.as_slice(), ghost_faces(&meshes, from).as_slice());
}

#[test]
fn ghosts_stay_while_the_origin_stays() {
    let mut ghosted = (Vec::new(), Arc::new(Vec::new()));
    let body = curva_kernel::Body::cuboid([0.0; 3], [1000.0; 3]).unwrap();
    let origin = [0.0; 3];
    let first = ghost_faces_of(&mut ghosted, vec![body.clone()], origin);
    forget_ghosts_on_move(&mut ghosted, origin, origin);
    let again = ghost_faces_of(&mut ghosted, vec![body], origin);
    assert!(Arc::ptr_eq(&first, &again));
}

#[test]
fn curva_opens_on_the_perspective_viewport_alone() {
    let rects = pane_rects(area(), STARTING_LAYOUT, Split::HALVES);
    assert_eq!(rects.len(), 1);
    assert_eq!(standard_panes()[rects[0].0].view, StandardView::Perspective);
    assert_eq!(rects[0].1, area());
}
