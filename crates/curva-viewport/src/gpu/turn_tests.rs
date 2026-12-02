//! Silhouettes of curved faces in views whose faces hide nothing, on the graphics card.

use super::picture::{Scene, draw_picture_in_chunks};
use super::{CHUNK_BYTES, Picture};
use std::sync::Arc;

const SIZE: usize = 128;

/// A sphere of radius 10 seen straight down in Wireframe, with or without its turns: the
/// picture's pixels, where its centre and rim are on screen, and its seam's row. `None` without
/// a graphics adapter.
fn sphere_from_above(turns: bool, style: crate::Style) -> Option<(Vec<u8>, [f64; 2], f64)> {
    let mut doc = curva_document::Document::default();
    doc.add_body(curva_kernel::Body::sphere([0.0; 3], 10.0).unwrap());
    let outlines = crate::Outlines::of(doc.state());
    let parts = crate::SceneParts::shared(&outlines);
    assert!(!parts.turns.is_empty());
    let mut camera = crate::StandardView::Top.camera();
    camera.frame([-12.0, -12.0, -10.0], [12.0, 12.0, 10.0]);
    let size = [SIZE as f64; 2];
    let centre = camera.project([0.0; 3], size)?;
    let rim = camera.project([10.0, 0.0, 0.0], size)?[0] - centre[0];
    let measured = camera.measured_from(parts.origin);
    let picture = Picture {
        lines: parts.lines,
        matrix: measured.matrix(1.0),
        light: measured.forward().map(|v| v as f32),
        style,
        ..Picture::default()
    };
    let scene = Scene {
        objects: Arc::new(parts.objects),
        turns: Arc::new(if turns { parts.turns } else { Vec::new() }),
        ..Scene::default()
    };
    let square = [SIZE as u32; 2];
    match draw_picture_in_chunks(picture, square, true, CHUNK_BYTES, &scene) {
        Ok(pixels) => Some((pixels, centre, rim)),
        Err(error) => {
            eprintln!("no graphics adapter to draw with, so not checked: {error}");
            None
        }
    }
}

/// Whether pixel `x`, `y` of `pixels` differs from the picture's corner, the background.
fn inked(pixels: &[u8], x: usize, y: usize) -> bool {
    let at = (y * SIZE + x) * 4;
    (0..3).any(|k| pixels[at + k].abs_diff(pixels[k]) > 40)
}

/// Rhino 8 draws a curved surface's silhouette in Wireframe: a sphere seen from above shows its
/// rim, though it has no edge there, and nothing inside it besides its seam.
#[test]
fn a_sphere_in_wireframe_shows_its_rim_and_nothing_inside() {
    let (Some((with, centre, rim)), Some((without, ..))) = (
        sphere_from_above(true, crate::Style::wireframe()),
        sphere_from_above(false, crate::Style::wireframe()),
    ) else {
        return;
    };
    let [cx, cy] = centre;
    // Towards the left, up and down (the seam runs right from the middle), a pixel or two of
    // ink near the rim with its turns, and none without.
    for (dx, dy) in [(-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let near_rim = |pixels: &[u8]| {
            (-2..=2).any(|off| {
                let at = rim + f64::from(off);
                inked(pixels, (cx + dx * at) as usize, (cy + dy * at) as usize)
            })
        };
        assert!(near_rim(&with), "no rim towards {dx},{dy}");
        assert!(!near_rim(&without), "rim without turns towards {dx},{dy}");
    }
    // Inside, well clear of the rim and the seam's row, no ink: only the turns facing both
    // ways at once draw.
    for y in 0..SIZE {
        for x in 0..SIZE {
            let from = (x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy);
            let off_seam = (y as f64 + 0.5 - cy).abs() > 3.0;
            if from < rim - 4.0 && off_seam {
                assert!(!inked(&with, x, y), "ink inside at {x},{y}");
            }
        }
    }
}

/// The style's Outlines switch and its choice for surfaces and solids decide whether their
/// silhouettes draw where faces hide nothing, as they decide outlines elsewhere; a choice for
/// meshes leaves a sphere's alone.
#[test]
fn silhouettes_follow_the_style_s_outlines() {
    use curva_document::style::{OutlineChoice, ViewStyle};
    let rim_shown = |change: fn(&mut ViewStyle)| {
        let mut view = ViewStyle::wireframe();
        change(&mut view);
        let (pixels, [cx, cy], rim) = sphere_from_above(true, crate::Style::of(&view))?;
        Some((-2..=2).any(|off| inked(&pixels, (cx - rim + f64::from(off)) as usize, cy as usize)))
    };
    let Some(as_built) = rim_shown(|_| {}) else {
        return;
    };
    assert!(as_built, "Wireframe shows silhouettes");
    assert_eq!(
        rim_shown(|v| v.outlines.shown = false),
        Some(false),
        "Outlines off"
    );
    assert_eq!(
        rim_shown(|v| v.nurbs.outline = OutlineChoice::Off),
        Some(false),
        "surfaces' outlines off"
    );
    let meshes_off = |v: &mut ViewStyle| {
        v.meshes.same_as_nurbs = false;
        v.meshes.outline = OutlineChoice::Off;
    };
    assert_eq!(
        rim_shown(meshes_off),
        Some(true),
        "meshes' choice is theirs"
    );
}

/// A mesh too big to place its turns, as a scan is, shows its silhouette all the same (#824): a
/// ring seen from above, its inner and outer rims and nothing between, moved off the origin and
/// following the style's choice for meshes.
#[test]
fn a_big_mesh_in_wireframe_shows_its_rims_and_nothing_between() {
    use curva_document::style::{OutlineChoice, ViewStyle};
    let frame = curva_mesh::Frame {
        origin: [5000.0, 300.0, 0.0],
        ..curva_mesh::Frame::world()
    };
    let mut doc = curva_document::Document::default();
    let ring = curva_mesh::Mesh::mesh_torus(&frame, 10.0, 3.0, (300, 350));
    doc.add_shape(curva_document::Shape::Mesh(ring));
    let parts = crate::SceneParts::shared(&crate::Outlines::of(doc.state()));
    assert!(parts.turns.is_empty());
    assert_eq!(parts.big_turns.len(), 1);
    let mut camera = crate::StandardView::Top.camera();
    camera.frame([4985.0, 285.0, -3.0], [5015.0, 315.0, 3.0]);
    let on_screen = |p| camera.project(p, [SIZE as f64; 2]).unwrap();
    let [cx, cy] = on_screen([5000.0, 300.0, 0.0]);
    let scale = (on_screen([5010.0, 300.0, 0.0])[0] - cx) / 10.0;
    let measured = camera.measured_from(parts.origin);
    let scene = Scene {
        objects: Arc::new(parts.objects),
        big_turns: Arc::new(parts.big_turns),
        ..Scene::default()
    };
    let drawn = |view: &ViewStyle| {
        // The silhouette alone, without the wires.
        let picture = Picture {
            matrix: measured.matrix(1.0),
            light: measured.forward().map(|v| v as f32),
            style: crate::Style::of(view),
            ..Picture::default()
        };
        draw_picture_in_chunks(picture, [SIZE as u32; 2], true, CHUNK_BYTES, &scene).ok()
    };
    let mut view = ViewStyle::wireframe();
    let Some(shown) = drawn(&view) else {
        eprintln!("no graphics adapter to draw with, so not checked");
        return;
    };
    for step in 0..24 {
        let (sin, cos) = (f64::from(step) * std::f64::consts::TAU / 24.0).sin_cos();
        let ink_near = |radius: f64| {
            (-2..=2).any(|off| {
                let at = radius * scale + f64::from(off);
                inked(&shown, (cx + cos * at) as usize, (cy + sin * at) as usize)
            })
        };
        assert!(ink_near(13.0), "no outer rim at step {step}");
        assert!(ink_near(7.0), "no inner rim at step {step}");
        assert!(!ink_near(10.0), "ink between the rims at step {step}");
    }
    view.meshes.same_as_nurbs = false;
    view.meshes.outline = OutlineChoice::Off;
    let hidden = drawn(&view).unwrap();
    assert!((0..SIZE * SIZE).all(|at| !inked(&hidden, at % SIZE, at / SIZE)));
}
