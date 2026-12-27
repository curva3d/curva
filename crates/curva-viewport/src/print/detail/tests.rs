//! Tests of a detail's drawing: its lines, fills and sections as they print, cut and clipped.

use super::super::{PrintColour, layout_page};
use super::*;
use curva_document::clipping::{ClippingPlane, SectionFill};

/// A sheet with one detail framed at 50–150 mm, showing `projection` of the model drawn as
/// `display`; returns the sheet and the detail's frame.
fn sheet_with_detail(
    doc: &mut Document,
    projection: &str,
    scale: Option<f64>,
    display: &str,
) -> (u64, u64) {
    let paper = curva_document::layouts::paper_size("A4").unwrap();
    let sheet = doc.add_layout("Plan".to_owned(), paper, true);
    doc.set_space(Some(sheet));
    let frame = doc.add(
        Curve::polyline(
            vec![
                [50.0, 50.0, 0.0],
                [150.0, 50.0, 0.0],
                [150.0, 150.0, 0.0],
                [50.0, 150.0, 0.0],
            ],
            true,
        )
        .unwrap(),
    );
    doc.add_detail(
        sheet,
        Detail {
            frame,
            projection: projection.to_owned(),
            target: [0.0; 3],
            distance: 4000.0,
            scale,
            display: display.to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    doc.set_space(None);
    (sheet, frame)
}

fn printed(doc: &Document, sheet: u64) -> Vec<Mark> {
    layout_page(doc, sheet, &FieldContext::default(), PrintColour::Display)
        .unwrap()
        .marks
}

/// The objects the printed lines come from.
fn line_sources(marks: &[Mark]) -> Vec<u64> {
    curva_document::drawing::with_strokes(marks)
        .iter()
        .filter_map(|mark| match mark {
            Mark::Line { source, .. } => *source,
            Mark::Fill { .. } | Mark::Hatch { .. } => None,
            Mark::Text { .. } => None,
        })
        .collect()
}

#[test]
fn a_shaded_detail_leaves_out_the_lines_a_solid_hides() {
    let mut doc = Document::default();
    let block = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 10.0]).unwrap());
    // A line under the block, wholly hidden from above.
    let under = doc.add(Curve::line([100.0, 500.0, -500.0], [900.0, 500.0, -500.0]).unwrap());
    let (shaded, _) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Shaded");
    let (wireframe, _) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
    let shown = line_sources(&printed(&doc, shaded));
    assert!(shown.contains(&block), "{shown:?}");
    assert!(!shown.contains(&under), "{shown:?}");
    // A wireframe shows every edge, hidden or not.
    assert!(line_sources(&printed(&doc, wireframe)).contains(&under));
}

#[test]
fn a_clipped_detail_prints_the_part_it_keeps_and_fills_its_cut() {
    for display in ["Wireframe", "Shaded"] {
        let mut doc = Document::default();
        let block = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
        // Curves above the block, on the side the plane cuts away and on the side it keeps.
        let cut_away =
            doc.add(Curve::line([200.0, 500.0, 1200.0], [200.0, 600.0, 1200.0]).unwrap());
        let kept = doc.add(Curve::line([800.0, 500.0, 1200.0], [800.0, 600.0, 1200.0]).unwrap());
        let (sheet, frame) = sheet_with_detail(&mut doc, "Top", Some(0.01), display);
        // A plane across the block at x = 500, cutting this detail.
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [500.0, -100.0, -100.0],
                    [500.0, 1100.0, -100.0],
                    [500.0, 1100.0, 1100.0],
                    [500.0, -100.0, 1100.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame: plane,
            flipped: false,
            views: vec![ClipView::Detail(frame)],
            section: SectionFill::Solid([1.0, 0.0, 0.0]),
            hatch: None,
        });
        // Keep the side towards +X.
        if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
            doc.change_clipping_plane(plane, |clip| clip.flipped = true);
        }
        let marks = printed(&doc, sheet);
        let shown = line_sources(&marks);
        assert!(shown.contains(&block), "{display}: {shown:?}");
        assert!(shown.contains(&kept), "{display}: {shown:?}");
        assert!(!shown.contains(&cut_away), "{display}: {shown:?}");
        assert!(
            marks
                .iter()
                .any(|mark| matches!(mark, Mark::Fill { source: Some(s), .. } if *s == block)),
            "{display}: no section fill"
        );
    }
}

#[test]
fn a_clipped_detail_cuts_a_meshs_lines() {
    let mut doc = Document::default();
    let frame = curva_mesh::Frame {
        origin: [0.0; 3],
        ..curva_mesh::Frame::world()
    };
    let mesh = curva_mesh::Mesh::mesh_plane(&frame, [1000.0, 1000.0], [2, 2]);
    let mesh = doc.add_shape(Shape::Mesh(mesh));
    let (sheet, detail) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
    let whole: Vec<f64> = xs_of(&printed(&doc, sheet), mesh);
    let plane = doc.add(
        Curve::polyline(
            vec![
                [250.0, -2000.0, -100.0],
                [250.0, 2000.0, -100.0],
                [250.0, 2000.0, 100.0],
                [250.0, -2000.0, 100.0],
            ],
            true,
        )
        .unwrap(),
    );
    doc.add_clipping_plane(ClippingPlane {
        frame: plane,
        flipped: false,
        views: vec![ClipView::Detail(detail)],
        section: SectionFill::Solid([0.0; 3]),
        hatch: None,
    });
    if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
        doc.change_clipping_plane(plane, |clip| clip.flipped = true);
    }
    let cut = xs_of(&printed(&doc, sheet), mesh);
    let least = |xs: &[f64]| xs.iter().copied().fold(f64::INFINITY, f64::min);
    let most = |xs: &[f64]| xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // At 1:100 with the model's origin at 100 mm, x = 250 is at 102.5 mm.
    assert!(least(&whole) < 102.0, "{whole:?}");
    assert!((least(&cut) - 102.5).abs() < 1e-6, "{cut:?}");
    assert!((most(&cut) - most(&whole)).abs() < 1e-6, "{cut:?}");
}

#[test]
fn a_clipped_detail_cuts_a_block_copys_lines() {
    let mut doc = Document::default();
    let line = doc.add(Curve::line([0.0, 500.0, 0.0], [1000.0, 500.0, 0.0]).unwrap());
    let (_, copy) = doc.define_block("Rail".to_owned(), [0.0; 3], &[line]);
    let (sheet, detail) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
    let whole = xs_of(&printed(&doc, sheet), copy);
    assert!(!whole.is_empty(), "the copy prints nothing");
    let plane = doc.add(
        Curve::polyline(
            vec![
                [250.0, -2000.0, -100.0],
                [250.0, 2000.0, -100.0],
                [250.0, 2000.0, 100.0],
                [250.0, -2000.0, 100.0],
            ],
            true,
        )
        .unwrap(),
    );
    doc.add_clipping_plane(ClippingPlane {
        frame: plane,
        flipped: false,
        views: vec![ClipView::Detail(detail)],
        section: SectionFill::Solid([0.0; 3]),
        hatch: None,
    });
    if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
        doc.change_clipping_plane(plane, |clip| clip.flipped = true);
    }
    let cut = xs_of(&printed(&doc, sheet), copy);
    let least = |xs: &[f64]| xs.iter().copied().fold(f64::INFINITY, f64::min);
    // At 1:100 with the model's origin at 100 mm, x = 250 is at 102.5 mm.
    assert!(least(&whole) < 102.0, "{whole:?}");
    assert!((least(&cut) - 102.5).abs() < 1e-6, "{cut:?}");
}

/// The x of every point of the lines `object` prints.
fn xs_of(marks: &[Mark], object: u64) -> Vec<f64> {
    marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Line {
                points,
                source: Some(s),
                ..
            } if *s == object => Some(points.iter().map(|p| p[0])),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn a_clipping_planes_own_rectangle_is_not_printed() {
    let mut doc = Document::default();
    let (sheet, frame) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
    let (other, _) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
    let plane = doc.add(
        Curve::polyline(
            vec![
                [-500.0, -500.0, 100.0],
                [500.0, -500.0, 100.0],
                [500.0, 500.0, 100.0],
                [-500.0, 500.0, 100.0],
            ],
            true,
        )
        .unwrap(),
    );
    doc.add_clipping_plane(ClippingPlane {
        frame: plane,
        flipped: false,
        views: vec![ClipView::Detail(frame)],
        section: SectionFill::Solid([0.0; 3]),
        hatch: None,
    });
    // Neither in the detail it cuts nor in one it does not.
    for sheet in [sheet, other] {
        let shown = line_sources(&printed(&doc, sheet));
        assert!(!shown.contains(&plane), "{shown:?}");
    }
}

#[test]
fn a_perspective_shaded_detail_puts_its_edges_where_the_camera_sees_them() {
    let mut doc = Document::default();
    let block = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
    let (sheet, _) = sheet_with_detail(&mut doc, "Perspective", None, "Shaded");
    let marks = printed(&doc, sheet);
    // Where the camera puts each corner on the 100 mm frame, which starts at 50 mm, Y downward.
    let (detail, _) = doc.details_on(sheet).remove(0);
    let camera = Camera::of_detail(&detail, detail.distance);
    let corners: Vec<[f64; 2]> = (0..8)
        .map(|bits| {
            let p: Point =
                std::array::from_fn(|axis| if (bits >> axis) & 1 == 1 { 1000.0 } else { 0.0 });
            let [x, y] = camera.project(p, [100.0, 100.0]).unwrap();
            [50.0 + x, 150.0 - y]
        })
        .collect();
    let edges: Vec<&Vec<[f64; 2]>> = marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Line {
                points,
                source: Some(s),
                ..
            } if *s == block => Some(points),
            _ => None,
        })
        .collect();
    assert!(edges.len() >= 3, "{}", edges.len());
    for points in edges {
        for end in [points.first(), points.last()].into_iter().flatten() {
            assert!(
                corners
                    .iter()
                    .any(|c| (c[0] - end[0]).abs() < 1e-6 && (c[1] - end[1]).abs() < 1e-6),
                "{end:?} is no corner"
            );
        }
    }
}

#[test]
fn a_perspective_cut_fill_keeps_the_part_in_front_of_the_camera() {
    let mut doc = Document::default();
    // A block reaching far behind the perspective camera, which stands about 8 m out.
    let block =
        doc.add_body(Body::cuboid([0.0, -16000.0, 0.0], [6000.0, 17000.0, 8000.0]).unwrap());
    let (sheet, frame) = sheet_with_detail(&mut doc, "Perspective", None, "Shaded");
    // A plane across the block at x = 500, cutting this detail: two corners of its cut loop
    // lie behind the camera and two in front.
    let plane = doc.add(
        Curve::polyline(
            vec![
                [500.0, -20000.0, -100.0],
                [500.0, 5000.0, -100.0],
                [500.0, 5000.0, 9000.0],
                [500.0, -20000.0, 9000.0],
            ],
            true,
        )
        .unwrap(),
    );
    doc.add_clipping_plane(ClippingPlane {
        frame: plane,
        flipped: false,
        views: vec![ClipView::Detail(frame)],
        section: SectionFill::Solid([1.0, 0.0, 0.0]),
        hatch: None,
    });
    // Keep the side towards +X.
    if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
        doc.change_clipping_plane(plane, |clip| clip.flipped = true);
    }
    let marks = printed(&doc, sheet);
    let fills: Vec<&Vec<Vec<[f64; 2]>>> = marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Fill {
                contours,
                source: Some(s),
                ..
            } if *s == block => Some(contours),
            _ => None,
        })
        .collect();
    assert!(!fills.is_empty(), "the cut fill was dropped");
    let contour = fills[0];
    assert!(
        contour.iter().any(|points| points.len() >= 3),
        "no filled contour: {contour:?}"
    );
    for point in contour.iter().flatten() {
        assert!(
            (50.0..=150.0).contains(&point[0]) && (50.0..=150.0).contains(&point[1]),
            "{point:?} is outside the detail's frame"
        );
    }
}
