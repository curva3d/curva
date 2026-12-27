//! Outlines on views Bevy draws, each kind of object's as its view's style says (#828).

use super::{SIZE, drawing, one_at_a_time};
use crate::{FaceKind, PlacedShape, StandardView, Style};
use curva_document::style::{OutlineChoice, ViewStyle};
use std::sync::Arc;

/// A slab of `kind` filling the view's left half seen from above, its edge down the middle, in
/// light grey on the background.
fn half_slab(kind: FaceKind) -> PlacedShape {
    let slab = curva_kernel::Body::cuboid([-1.0e5, -1.0e5, -1.0], [1.0e5, 2.0e5, 2.0]).unwrap();
    PlacedShape {
        object: 0,
        colour: [0.8; 3],
        mesh: slab.shared_mesh().unwrap(),
        placement: slab.placement(),
        colours: None,
        kind,
        closed: true,
    }
}

/// How many pixels of the outline ink, near black, a slab of `kind` shows in Shaded with meshes'
/// outlines drawn as `meshes`. `None` without a graphics adapter.
fn outline_pixels(kind: FaceKind, meshes: OutlineChoice) -> Option<usize> {
    let mut style = ViewStyle::shaded();
    // Two pixels of near-black, to count: Shaded's own are a pixel of dark grey.
    style.outlines.colour = curva_document::style::Colour::EDGE;
    style.outlines.width = 0.25;
    style.meshes.same_as_nurbs = false;
    style.meshes.outline = meshes;
    let mut view = drawing(StandardView::Top, Vec::new());
    view.shapes = Arc::new(vec![half_slab(kind)]);
    view.style = Style::of(&style);
    let pixels = super::super::with_pictures(|pictures| {
        // Bevy's first picture of a new scene comes ready on a later update.
        for _ in 0..4 {
            pictures.draw(&mut view, SIZE);
        }
        pictures.pixels(SIZE)
    })
    .ok()?;
    Some(
        pixels
            .chunks(4)
            .filter(|pixel| pixel[..3].iter().all(|&c| c < 50))
            .count(),
    )
}

/// In Shaded, a style with meshes' outlines off draws none round a mesh but still draws them round
/// a solid, and with meshes' outlines thicker, a mesh's are about twice as wide as a solid's.
#[test]
fn each_kind_s_outlines_draw_as_the_style_says() {
    let _turn = one_at_a_time();
    let (Some(solid), Some(mesh_off), Some(mesh_thicker)) = (
        outline_pixels(FaceKind::Nurbs, OutlineChoice::Off),
        outline_pixels(FaceKind::Mesh, OutlineChoice::Off),
        outline_pixels(FaceKind::Mesh, OutlineChoice::Thicker),
    ) else {
        return;
    };
    // Two pixels wide down the view's 48 rows.
    assert!(
        (2 * 40..=3 * SIZE[1] as usize).contains(&solid),
        "the solid's outline: {solid} pixels"
    );
    assert_eq!(mesh_off, 0, "no outline round the mesh");
    assert!(
        mesh_thicker * 10 >= solid * 17 && mesh_thicker <= solid * 3,
        "the mesh's thicker outline: {mesh_thicker} pixels against the solid's {solid}"
    );
}
