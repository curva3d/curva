//! Meshes' wires drawn from each mesh's points (`mesh_wires.rs`), on the graphics card: the same
//! picture as drawing every wire as an ordinary line.

use super::picture::{Scene, draw_picture_in_chunks};
use super::{CHUNK_BYTES, Picture};
use curva_document::style::ViewStyle;
use std::sync::Arc;

const SIZE: u32 = 128;

/// A ring of mesh, off the origin, seen from a slant, in `view`'s style, `selected` or not, its
/// wires drawn `apart` from each mesh's points or as ordinary lines: the picture's pixels, or `None`
/// without a graphics adapter.
fn ring_drawn(view: &ViewStyle, selected: bool, apart: bool) -> Option<Vec<u8>> {
    let frame = curva_mesh::Frame {
        origin: [3000.0, -2000.0, 40.0],
        ..curva_mesh::Frame::world()
    };
    let mut doc = curva_document::Document::default();
    let ring = curva_mesh::Mesh::mesh_torus(&frame, 10.0, 4.0, (10, 20));
    let id = doc.add_shape(curva_document::Shape::Mesh(ring));
    let outlines = crate::Outlines::of(doc.state());
    let (shared, of) = (
        crate::SceneParts::shared(&outlines),
        crate::SceneParts::of(&outlines),
    );
    assert_eq!(shared.origin, of.origin);
    let mut camera = crate::StandardView::Perspective.camera();
    camera.frame([2985.0, -2015.0, 35.0], [3015.0, -1985.0, 45.0]);
    let measured = camera.measured_from(of.origin);
    let solid = view.solid();
    let picture = Picture {
        lines: if apart { shared.lines } else { of.lines },
        faces: if solid { of.faces } else { Vec::new() },
        matrix: measured.matrix(1.0),
        light: measured.forward().map(|v| v as f32),
        style: crate::Style::of(view),
        camera: measured,
    };
    let scene = Scene {
        objects: Arc::new(of.objects),
        selection: Arc::new(if selected { vec![id] } else { Vec::new() }),
        mesh_wires: Arc::new(if apart { shared.mesh_wires } else { Vec::new() }),
        ..Scene::default()
    };
    let size = [SIZE; 2];
    match draw_picture_in_chunks(picture, size, true, CHUNK_BYTES, &scene) {
        Ok(pixels) => Some(pixels),
        Err(error) => {
            eprintln!("no graphics adapter to draw with, so not checked: {error}");
            None
        }
    }
}

/// How many pixels of `a` and `b` differ by more than a sixteenth of the colour range: those where
/// `b` is darker, then those where it is lighter.
fn differing(a: &[u8], b: &[u8]) -> (usize, usize) {
    let off = |p: &[u8], q: &[u8]| (0..3).any(|k| p[k].abs_diff(q[k]) > 16);
    let sum = |p: &[u8]| p[..3].iter().map(|&c| u32::from(c)).sum::<u32>();
    let pairs = || a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| off(p, q));
    (
        pairs().filter(|(p, q)| sum(q) < sum(p)).count(),
        pairs().filter(|(p, q)| sum(q) >= sum(p)).count(),
    )
}

/// How many pixels differ from the picture's corner, the background.
fn inked(pixels: &[u8]) -> usize {
    pixels
        .chunks(4)
        .filter(|p| (0..3).any(|k| p[k].abs_diff(pixels[k]) > 40))
        .count()
}

/// Wires drawn from each mesh's points give the picture ordinary lines gave, in Wireframe and in
/// Shaded (where faces hide the wires behind them), selected and not. A pixel here and there may
/// round to the other side of a wire, as the points are measured from the mesh's middle. Ordinary
/// lines also run on past their ends by half their width, and a selected one by half the width it
/// would have if it were wider, though a wire stays a pixel wide: so a selected mesh's wires drew a
/// little past each corner. Drawn apart they do not, and add nothing the lines did not draw.
#[test]
fn wires_from_a_meshs_points_draw_as_its_wire_lines_did() {
    for view in [ViewStyle::wireframe(), ViewStyle::shaded()] {
        for selected in [false, true] {
            let (Some(lines), Some(apart)) = (
                ring_drawn(&view, selected, false),
                ring_drawn(&view, selected, true),
            ) else {
                return;
            };
            assert!(inked(&lines) > 500, "{}: the ring shows", view.name);
            let (darker, lighter) = differing(&lines, &apart);
            let (most_darker, ink) = (if selected { 80 } else { 25 }, inked(&lines));
            let at = format!("{}, selected {selected}, of {ink}", view.name);
            assert!(darker <= most_darker, "{at}: {darker} drawn only as lines");
            assert!(lighter <= 15, "{at}: {lighter} drawn only apart");
        }
    }
}

/// A style that hides meshes' wires hides them drawn apart too.
#[test]
fn a_style_without_wires_draws_none_from_a_meshs_points() {
    let mut view = ViewStyle::wireframe();
    view.meshes.wires.shown = false;
    let (Some(lines), Some(apart)) = (
        ring_drawn(&view, false, false),
        ring_drawn(&view, false, true),
    ) else {
        return;
    };
    assert_eq!(differing(&lines, &apart), (0, 0));
}
