//! A sheet's own objects over its details, as Rhino draws a layout (#826).

use super::{SIZE, drawing, one_at_a_time};
use crate::{NO_OBJECT, StandardView, Vertex};
use std::sync::Arc;

const PAPER: epaint::Color32 = epaint::Color32::WHITE;
const DETAIL: epaint::Color32 = epaint::Color32::from_rgb(40, 40, 40);

/// A red line across the sheet, seen from above; the sheet on white paper.
fn sheet() -> crate::Drawing {
    let mut view = drawing(StandardView::Top, Vec::new());
    let end = |x: f32| Vertex {
        position: [x, 0.0, 0.0],
        colour: [1.0, 0.0, 0.0],
        width: -2.0,
        object: NO_OBJECT,
        kind: crate::LineKind::Given,
        pattern: 0,
    };
    view.scene = Arc::new(vec![end(-1.0e5), end(1.0e5)]);
    view.background = PAPER;
    view.background_low = PAPER;
    view
}

/// The pixel at `x`, `y` with a detail over the sheet's middle third ([`pixels_with`]).
fn pixel_with(over: bool, [x, y]: [u32; 2]) -> Option<[u8; 3]> {
    let third = epaint::vec2(SIZE[0] as f32 / 3.0, SIZE[1] as f32 / 3.0);
    let frame = epaint::Rect::from_min_size(epaint::pos2(third.x, third.y), third);
    let pixels = pixels_with(over, frame)?;
    let at = ((y * SIZE[0] + x) * 4) as usize;
    Some([pixels[at], pixels[at + 1], pixels[at + 2]])
}

/// [`sheet`] with its line numbered as object 7, and 7 selected.
fn selected_sheet() -> crate::Drawing {
    let mut view = sheet();
    view.scene = Arc::new(
        view.scene
            .iter()
            .map(|end| Vertex { object: 0, ..*end })
            .collect(),
    );
    view.objects = Arc::new(vec![7]);
    view.selection = Arc::new(vec![7]);
    view
}

/// The picture once the sheet, a detail in `frame`, and, `over` it if asked, the sheet again, are
/// drawn in one frame; `None` with no graphics.
fn pixels_with(over: bool, frame: epaint::Rect) -> Option<Vec<u8>> {
    pixels_of(sheet, over, frame)
}

/// [`pixels_with`], the sheet drawn as `sheet` makes it.
fn pixels_of(sheet: fn() -> crate::Drawing, over: bool, frame: epaint::Rect) -> Option<Vec<u8>> {
    let mut views = vec![sheet()];
    let mut detail = drawing(StandardView::Top, Vec::new());
    detail.slot = 1;
    detail.area = frame;
    detail.background = DETAIL;
    detail.background_low = DETAIL;
    views.push(detail);
    if over {
        let mut again = sheet();
        again.over = vec![frame];
        views.push(again);
    }
    super::super::with_pictures(|pictures| {
        // Bevy's first picture of a new scene comes ready on a later update.
        for _ in 0..4 {
            pictures.draw_frame(&mut views, SIZE);
        }
        pictures.pixels(SIZE)
    })
    .ok()
}

/// A detail that does not start on a whole pixel covers no part of the sheet's lines, not even in
/// the pixel it starts in, so its frame is as thick at the top and left as at the bottom and right.
#[test]
fn a_detail_between_pixels_covers_no_part_of_the_sheet_s_lines() {
    let _turn = one_at_a_time();
    let row = SIZE[1] / 2;
    for part in [0.0, 0.3, 0.7] {
        let frame = epaint::Rect::from_min_size(
            epaint::pos2(20.0 + part, 20.0 + part),
            epaint::vec2(SIZE[0] as f32 - 50.0, SIZE[1] as f32 - 40.0),
        );
        let Some(pixels) = pixels_with(true, frame) else {
            return;
        };
        for x in 0..SIZE[0] {
            let at = ((row * SIZE[0] + x) * 4) as usize;
            let [r, g] = [pixels[at], pixels[at + 1]];
            assert!(r > 180 && g < 100, "at {x}, {part} of a pixel in: {r} {g}");
        }
    }
}

#[test]
fn a_sheet_s_objects_show_over_its_details_and_its_paper_does_not() {
    let _turn = one_at_a_time();
    let middle = [SIZE[0] / 2, SIZE[1] / 2];
    let off_line = [SIZE[0] / 2, SIZE[1] / 2 + 5];
    let (Some(hidden), Some(shown), Some(detail)) = (
        pixel_with(false, middle),
        pixel_with(true, middle),
        pixel_with(true, off_line),
    ) else {
        return;
    };
    assert!(
        hidden[0] < 100,
        "the detail alone covers the line: {hidden:?}"
    );
    assert!(
        shown[0] > 180 && shown[1] < 100,
        "the line shows over the detail: {shown:?}"
    );
    assert!(
        detail[0] < 100,
        "the paper leaves the detail showing: {detail:?}"
    );
}

/// A sheet's selected objects draw in the selection colour beside its details and over them,
/// though the details, drawn after the sheet in the same frame, select nothing: each view keeps
/// its own selection table, where one shared table would hold only the last view's (#1003).
#[test]
fn a_sheet_s_selection_shows_beside_and_over_its_details() {
    let _turn = one_at_a_time();
    let third = epaint::vec2(SIZE[0] as f32 / 3.0, SIZE[1] as f32 / 3.0);
    let frame = epaint::Rect::from_min_size(epaint::pos2(third.x, third.y), third);
    let Some(pixels) = pixels_of(selected_sheet, true, frame) else {
        return;
    };
    let row = SIZE[1] / 2;
    let selected = crate::SELECTED_COLOUR.map(|c| (c * 255.0).round() as i32);
    // Left of the detail, over it, and right of it.
    for x in [4, SIZE[0] / 2, SIZE[0] - 5] {
        let at = ((row * SIZE[0] + x) * 4) as usize;
        let pixel = [pixels[at], pixels[at + 1], pixels[at + 2]].map(i32::from);
        let near = pixel.iter().zip(selected).all(|(p, s)| (p - s).abs() <= 24);
        assert!(
            near,
            "at {x}: {pixel:?}, not the selection colour {selected:?}"
        );
    }
}

/// A blue circle on the sheet, six pixels round the middle, inside a detail over the middle third;
/// the sheet's lines and the detail's hold no circles.
fn circled_sheet() -> crate::Drawing {
    let mut view = sheet();
    view.scene = Arc::default();
    let size = [f64::from(SIZE[0]), f64::from(SIZE[1])];
    let at = |x: f64| view.camera.project([x, 0.0, 0.0], size);
    let (Some(centre), Some(one)) = (at(0.0), at(1.0)) else {
        return view;
    };
    let radius = 6.0 / (one[0] - centre[0]).abs();
    view.circles = Arc::new(vec![crate::PlacedCircle {
        centre: [0.0; 3],
        x: [radius as f32, 0.0, 0.0],
        y: [0.0, radius as f32, 0.0],
        colour: [0.0, 0.0, 1.0],
        width: -2.0,
        object: NO_OBJECT,
        kind: crate::LineKind::Given,
    }]);
    view
}

/// The sheet's circles show over its details too: the details, drawn after the sheet in the same
/// frame, have none, and the sheet's pass over them drew with the last view's (#1030).
#[test]
fn a_sheet_s_circles_show_over_its_details() {
    let _turn = one_at_a_time();
    let third = epaint::vec2(SIZE[0] as f32 / 3.0, SIZE[1] as f32 / 3.0);
    let frame = epaint::Rect::from_min_size(epaint::pos2(third.x, third.y), third);
    let (Some(hidden), Some(shown)) = (
        pixels_of(circled_sheet, false, frame),
        pixels_of(circled_sheet, true, frame),
    ) else {
        return;
    };
    let blue_inside = |pixels: &[u8]| {
        (frame.min.y as u32 + 1..frame.max.y as u32 - 1).any(|y| {
            (frame.min.x as u32 + 1..frame.max.x as u32 - 1).any(|x| {
                let at = ((y * SIZE[0] + x) * 4) as usize;
                pixels[at + 2] > 150 && pixels[at] < 100 && pixels[at + 1] < 100
            })
        })
    };
    assert!(!blue_inside(&hidden), "the detail alone covers the circle");
    assert!(blue_inside(&shown), "the circle shows over the detail");
}
