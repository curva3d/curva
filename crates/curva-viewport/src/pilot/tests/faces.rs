//! Each kind of object's faces drawn as the view's style says, by Bevy.

use super::{drawing, middle, one_at_a_time, pilot};
use crate::{FaceKind, PlacedShape, StandardView, Style};
use curva_document::style::{Colour, ColourFrom, ViewStyle};
use std::sync::Arc;

/// A slab filling the view seen from above, as a placed shape of `kind`, in grey.
fn slab(kind: FaceKind) -> PlacedShape {
    let slab = curva_kernel::Body::cuboid([-5.0e4, -5.0e4, -1.0], [1.0e5, 1.0e5, 2.0]).unwrap();
    PlacedShape {
        object: 0,
        colour: [0.6; 3],
        mesh: slab.shared_mesh().unwrap(),
        placement: slab.placement(),
        colours: None,
        kind,
        closed: true,
    }
}

/// The middle pixel of a slab of `kind` seen from above in `style`, once it has settled.
fn seen(kind: FaceKind, style: &ViewStyle) -> Option<[u8; 4]> {
    let (mut pilot, device, queue) = pilot()?;
    let mut view = drawing(StandardView::Top, Vec::new());
    view.shapes = Arc::new(vec![slab(kind)]);
    view.style = Style::of(style);
    for _ in 0..3 {
        middle(&mut pilot, &device, &queue, &view);
    }
    Some(middle(&mut pilot, &device, &queue, &view))
}

const BACKGROUND: [u8; 4] = [200, 120, 40, 255];

#[test]
fn meshes_follow_nurbs_until_set_apart() {
    let _turn = one_at_a_time();
    let mut style = ViewStyle::shaded();
    style.nurbs.faces.colour = ColourFrom::One(Colour([0, 0, 255]));
    let Some(following) = seen(FaceKind::Mesh, &style) else {
        return;
    };
    assert!(
        following[2] > following[0] + 40,
        "blue as NURBS: {following:?}"
    );
    style.meshes.same_as_nurbs = false;
    style.meshes.faces.colour = ColourFrom::One(Colour([255, 0, 0]));
    let Some(apart) = seen(FaceKind::Mesh, &style) else {
        return;
    };
    assert!(apart[0] > apart[2] + 40, "red of its own: {apart:?}");
    let Some(nurbs) = seen(FaceKind::Nurbs, &style) else {
        return;
    };
    assert!(nurbs[2] > nurbs[0] + 40, "NURBS stay blue: {nurbs:?}");
}

#[test]
fn a_kind_s_faces_hidden_show_what_is_behind_while_others_show() {
    let _turn = one_at_a_time();
    let mut style = ViewStyle::shaded();
    style.subd.same_as_nurbs = false;
    style.subd.faces.shown = false;
    let (Some(subd), Some(nurbs)) = (seen(FaceKind::Subd, &style), seen(FaceKind::Nurbs, &style))
    else {
        return;
    };
    assert_eq!(subd, BACKGROUND, "SubD faces hidden");
    assert_ne!(nurbs, BACKGROUND, "NURBS faces still show");
}

#[test]
fn a_kind_s_opacity_lets_the_background_through_and_locked_faces_keep_their_colour() {
    let _turn = one_at_a_time();
    let mut style = ViewStyle::shaded();
    style.nurbs.faces.colour = ColourFrom::One(Colour([0, 0, 255]));
    let Some(solid) = seen(FaceKind::Nurbs, &style) else {
        return;
    };
    style.nurbs.faces.opacity = 0.4;
    let Some(faint) = seen(FaceKind::Nurbs, &style) else {
        return;
    };
    assert!(
        faint[0] > solid[0] + 40,
        "the orange background shows through: {solid:?} then {faint:?}"
    );
    style.nurbs.faces.opacity = 1.0;
    let Some(given) = seen(FaceKind::Given, &style) else {
        return;
    };
    assert!(
        given[0] > 60 && given[2] < given[0] + 40,
        "a locked object keeps its own grey, not the style's blue: {given:?}"
    );
}

/// Going from a sheet back to the model changes a view's faces and its style in the same frame:
/// the parts gone are removed first, and the new style must not reach for them (#811, which
/// crashed Curva on the second click on Model).
#[test]
fn faces_and_style_changing_together_do_not_reach_removed_parts() {
    let _turn = one_at_a_time();
    let Some((mut pilot, device, queue)) = pilot() else {
        return;
    };
    let mut view = drawing(StandardView::Top, Vec::new());
    view.shapes = Arc::new(vec![slab(FaceKind::Nurbs)]);
    view.style = Style::of(&ViewStyle::shaded());
    for _ in 0..2 {
        middle(&mut pilot, &device, &queue, &view);
    }
    // Another object's slab in place of the first, and another look, at once.
    let mut other = slab(FaceKind::Nurbs);
    other.object = 1;
    view.shapes = Arc::new(vec![other]);
    view.objects = Arc::new(vec![7, 8]);
    view.style = Style::of(&ViewStyle::ghosted());
    let pixel = middle(&mut pilot, &device, &queue, &view);
    assert_ne!(pixel, BACKGROUND, "the new slab shows");
}

/// A mesh drawn from positions its corners share looks exactly as with a position for each
/// corner: the same triangles, each corner where it was with the same normal.
#[test]
fn a_mesh_drawn_from_shared_positions_looks_the_same() {
    let _turn = one_at_a_time();
    let ring = curva_mesh::Mesh::mesh_torus(&curva_mesh::Frame::world(), 10.0, 3.0, (20, 40));
    let picture = |drawn: curva_kernel::BodyMesh| -> Option<Vec<u8>> {
        let (mut pilot, device, queue) = pilot()?;
        let mut view = drawing(StandardView::Perspective, Vec::new());
        let mut camera = StandardView::Perspective.camera();
        camera.frame([-7.0, -7.0, -2.0], [7.0, 7.0, 2.0]);
        view.camera = camera;
        view.matrix = camera.matrix(f64::from(super::SIZE[0]) / f64::from(super::SIZE[1]));
        let mut placement = [[0.0; 4]; 4];
        (0..4).for_each(|k| placement[k][k] = 1.0);
        view.shapes = Arc::new(vec![PlacedShape {
            object: 0,
            colour: [0.6; 3],
            mesh: Arc::new(drawn),
            placement,
            colours: None,
            kind: FaceKind::Mesh,
            closed: true,
        }]);
        for _ in 0..3 {
            pilot.draw(&view, super::SIZE);
        }
        let texture = pilot.draw(&view, super::SIZE)?;
        Some(crate::gpu::read_texture(
            &device,
            &queue,
            &texture,
            super::SIZE,
        ))
    };
    let (Some(apart), Some(shared)) = (
        picture(crate::meshes::body_mesh(&ring).0),
        picture(crate::meshes::shared_body_mesh(&ring).0),
    ) else {
        return;
    };
    let shown = apart.chunks(4).filter(|p| p[..3] != BACKGROUND[..3]);
    assert!(shown.count() > 300, "the ring shows");
    assert!(apart == shared, "the same picture");
}

/// Two triangles covering the view, as the filled letters of an annotation make them: faces of
/// `kind`, in grey.
fn covering_faces(kind: FaceKind) -> Vec<crate::MeshVertex> {
    let corner = |position: [f32; 3]| crate::MeshVertex {
        position,
        normal: [0.0, 0.0, 1.0],
        colour: [0.6; 3],
        object: 0,
        kind,
    };
    let (a, b, c, d) = (
        [-1.0e5, -1.0e5, 0.0],
        [1.0e5, -1.0e5, 0.0],
        [1.0e5, 1.0e5, 0.0],
        [-1.0e5, 1.0e5, 0.0],
    );
    [a, b, c, a, c, d].into_iter().map(corner).collect()
}

/// The middle pixel of faces of `kind` covering the view seen from above in `style`, once it has
/// settled.
fn faces_seen(kind: FaceKind, style: &ViewStyle) -> Option<[u8; 4]> {
    let (mut pilot, device, queue) = pilot()?;
    let mut view = drawing(StandardView::Top, covering_faces(kind));
    view.style = Style::of(style);
    for _ in 0..3 {
        middle(&mut pilot, &device, &queue, &view);
    }
    Some(middle(&mut pilot, &device, &queue, &view))
}

/// An annotation's letters are filled in Wireframe, as Rhino 8 and print fill them, while a
/// body's faces stay out of Wireframe, which shows only lines for bodies.
#[test]
fn annotation_fills_show_in_wireframe_and_body_faces_do_not() {
    let _turn = one_at_a_time();
    let wireframe = ViewStyle::wireframe();
    let Some(fill) = faces_seen(FaceKind::Annotation, &wireframe) else {
        return;
    };
    assert_ne!(
        fill, BACKGROUND,
        "a letter's fill is drawn in Wireframe: {fill:?}"
    );
    let Some(body) = faces_seen(FaceKind::Nurbs, &wireframe) else {
        return;
    };
    assert_eq!(
        body, BACKGROUND,
        "a body's faces are not drawn in Wireframe: {body:?}"
    );
}

/// A locked body stays out of Wireframe, as on main, whether it comes as a shape (its faces
/// Given) or as plain triangles (its body's kind).
#[test]
fn a_locked_body_stays_hidden_in_wireframe_in_both_paths() {
    let _turn = one_at_a_time();
    let wireframe = ViewStyle::wireframe();
    let Some(shape) = seen(FaceKind::Given, &wireframe) else {
        return;
    };
    assert_eq!(shape, BACKGROUND, "a locked shape's faces: {shape:?}");
    let Some(triangles) = faces_seen(FaceKind::Nurbs, &wireframe) else {
        return;
    };
    assert_eq!(
        triangles, BACKGROUND,
        "a locked body's triangles: {triangles:?}"
    );
}

/// A section fill, and a command's preview, are Given triangles, as a locked shape is, and stay
/// out of Wireframe as on main: only annotation's fills show there.
#[test]
fn a_section_fill_and_a_preview_stay_hidden_in_wireframe_as_on_main() {
    let _turn = one_at_a_time();
    let Some(fill) = faces_seen(FaceKind::Given, &ViewStyle::wireframe()) else {
        return;
    };
    assert_eq!(fill, BACKGROUND, "a section fill's faces: {fill:?}");
}
