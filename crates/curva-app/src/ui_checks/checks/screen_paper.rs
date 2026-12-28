//! The screen against the paper: a plan pane's picture against its own page, drawn at the screen's
//! scale and place. Both are pictures of the same marks, so a difference is a difference in the
//! drawing, not in what is drawn. Edges may be smoothed differently by one pixel (`picture_compare`),
//! and the colours may differ by a quarter of the colour range (spec `live-plans.md` §6).

use super::*;
use crate::ui_checks::picture_compare::{Picture, QUARTER_RANGE, compare};
use curva_viewport::plan_screen;
use curva_viewport::print::page_rgb_mapped;

/// The largest share of pixels allowed to differ. A first value, to be set from the first cloud
/// run's measured share and then tightened.
const MAX_SHARE: f64 = 0.02;

/// The file the screen's picture is saved as, and the page's picture beside it.
const SCREEN_FILE: &str = "screen-against-paper-screen.png";
const PAGE_FILE: &str = "screen-against-paper-page.png";

/// The steps of the check: two walls, the pane shown from its plan page, the screen saved, the page
/// drawn at the screen's scale, and the two compared.
pub(super) fn screen_against_paper() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Command("wall"),
        Step::Command("5000,0"),
        Step::Command("5000,3000"),
        Step::Command(""),
        Step::Wait(6),
        Step::Do("show the pane's plan from its page", show_plan),
        Step::Settle,
        Step::Check("Sp1 the plan's page is built for the pane", page_built),
        Step::Wait(120),
        Step::Do("save the screen's picture of the plan", save_screen),
        Step::Wait(30),
        Step::Settle,
        Step::Do("draw the page at the screen's scale", draw_page),
        Step::Settle,
        Step::Check(
            "Sp2 the screen's plan matches its page within the tolerance",
            compare_with_page,
        ),
    ]
}

/// Shows the active pane as a top view with its plan page on: the same setup the plan checks use,
/// written here so this check does not depend on another check's helper.
fn show_plan(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.settings.plan_pages = true;
    let pane = c.active;
    let plane = c.panes[pane].plane;
    c.panes[pane].view = curva_viewport::StandardView::Top;
    c.panes[pane].camera.plan(&plane);
    verdict(
        c.plan_page_drawing(pane).is_some(),
        format!("pane {pane} is a top view with its plan page"),
    )
}

fn page_built(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let lines = c
        .plan_page_drawing(c.active)
        .map_or(0, |(lines, _)| lines.len());
    verdict(
        lines > 0,
        format!("{lines} line vertices drawn from the page"),
    )
}

fn save_screen(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let _ = c;
    run.snapshot(ui.ctx(), SCREEN_FILE);
    verdict(true, format!("{SCREEN_FILE} requested"))
}

/// The pane's area on the screen: its rectangle in points, and the same in picture pixels.
fn pane_area(c: &Curva, ui: &egui::Ui, pane: usize) -> Result<(egui::Rect, f64), String> {
    let (rect, _) = c
        .pane_areas
        .get(pane)
        .copied()
        .flatten()
        .ok_or("the pane has no area on the screen")?;
    Ok((rect, f64::from(ui.ctx().pixels_per_point())))
}

/// The page drawn into the pane's area at the screen's scale and place, and saved as PAGE_FILE.
fn draw_page(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let pane = c.active;
    let _ = c
        .plan_page_drawing(pane)
        .ok_or("the pane shows no plan page")?;
    // The marks are the built page in its millimetres. The origin is the model point the live plan
    // places them from (`Built::origin`, the drawing's origin): a page point p is at model point
    // p / unit - origin, which `plan_screen::page_to_screen` computes.
    let (marks, origin) = c
        .plan_pages
        .borrow()
        .built_page(pane)
        .ok_or("no page is built for the pane")?;
    let view: &Curva = c;
    let unit_mm = view.doc.state().unit.millimetres();
    let (rect, ppp) = pane_area(view, ui, pane)?;
    // Three page points give the map from page millimetres to screen points: the page is a
    // translated, scaled plan, so the map is affine.
    let screen = |mm: [f64; 2]| {
        let model = plan_screen::page_to_screen(mm, unit_mm, origin).map(f64::from);
        screen_of(view, pane, model)
    };
    let (Some(a), Some(b), Some(d)) = (
        screen([0.0, 0.0]),
        screen([1000.0, 0.0]),
        screen([0.0, 1000.0]),
    ) else {
        return Err("the pane does not place its page".to_owned());
    };
    let x_axis = [(b[0] - a[0]) / 1000.0, (b[1] - a[1]) / 1000.0];
    let y_axis = [(d[0] - a[0]) / 1000.0, (d[1] - a[1]) / 1000.0];
    let pixels_per_mm = x_axis[0].hypot(x_axis[1]) * ppp;
    let width = (f64::from(rect.width()) * ppp).round() as usize;
    let height = (f64::from(rect.height()) * ppp).round() as usize;
    let corner = [f64::from(rect.min.x), f64::from(rect.min.y)];
    let to_picture = |mm: [f64; 2]| {
        let x = a[0] + x_axis[0] * mm[0] + y_axis[0] * mm[1] - corner[0];
        let y = a[1] + x_axis[1] * mm[0] + y_axis[1] * mm[1] - corner[1];
        [x * ppp, y * ppp]
    };
    let rgb = page_rgb_mapped(&marks, width, height, pixels_per_mm, &to_picture);
    let bytes = encode_rgb(width, height, &rgb)?;
    std::fs::write(run.folder.join(PAGE_FILE), &bytes).map_err(debug_text)?;
    verdict(
        true,
        format!("{PAGE_FILE}: {width}x{height} px at {pixels_per_mm:.2} px per mm"),
    )
}

/// The picture as PNG bytes, red, green and blue.
fn encode_rgb(width: usize, height: usize, rgb: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(debug_text)?;
        writer.write_image_data(rgb).map_err(debug_text)?;
    }
    Ok(out)
}

/// A PNG as width, height and red, green and blue bytes; alpha is dropped.
fn read_rgb(path: &std::path::Path) -> Result<(usize, usize, Vec<u8>), String> {
    let file = std::fs::File::open(path).map_err(debug_text)?;
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .map_err(debug_text)?;
    let mut buffer = vec![0_u8; reader.output_buffer_size().ok_or("no picture size")?];
    let info = reader.next_frame(&mut buffer).map_err(debug_text)?;
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        other => return Err(format!("unexpected picture kind {other:?}")),
    };
    let rgb = buffer[..info.buffer_size()]
        .chunks(channels)
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    Ok((info.width as usize, info.height as usize, rgb))
}

/// The part of a picture from (`x0`, `y0`) that is `width` by `height`.
fn crop_rgb(
    picture: &(usize, usize, Vec<u8>),
    (x0, y0): (usize, usize),
    (width, height): (usize, usize),
) -> Result<Vec<u8>, String> {
    let (full_width, full_height, rgb) = picture;
    if x0 + width > *full_width || y0 + height > *full_height {
        return Err(format!(
            "the pane's area {width}x{height} at {x0},{y0} lies outside the screen picture {full_width}x{full_height}"
        ));
    }
    let mut out = Vec::with_capacity(width * height * 3);
    for y in y0..y0 + height {
        let start = (y * full_width + x0) * 3;
        out.extend_from_slice(&rgb[start..start + width * 3]);
    }
    Ok(out)
}

/// Compares the pane's part of the screen picture with the page picture, with a quarter of the
/// colour range allowed per channel and one pixel of edge smoothing.
fn compare_with_page(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let pane = c.active;
    let (rect, ppp) = pane_area(c, ui, pane)?;
    let width = (f64::from(rect.width()) * ppp).round() as usize;
    let height = (f64::from(rect.height()) * ppp).round() as usize;
    let offset = (
        (f64::from(rect.min.x) * ppp).round() as usize,
        (f64::from(rect.min.y) * ppp).round() as usize,
    );
    let screen = read_rgb(&run.folder.join(SCREEN_FILE))?;
    let page = read_rgb(&run.folder.join(PAGE_FILE))?;
    if (page.0, page.1) != (width, height) {
        return Err(format!(
            "the page picture is {}x{}, the pane {width}x{height}",
            page.0, page.1
        ));
    }
    let part = crop_rgb(&screen, offset, (width, height))?;
    let result = compare(
        Picture {
            width,
            height,
            rgb: &part,
        },
        Picture {
            width,
            height,
            rgb: &page.2,
        },
        QUARTER_RANGE,
    )?;
    let share = result.share();
    verdict(
        share <= MAX_SHARE,
        format!(
            "{} of {} pixels differ ({:.2} %); limit {:.1} %; colour tolerance {} of 255, edges one pixel",
            result.differing,
            result.compared,
            share * 100.0,
            MAX_SHARE * 100.0,
            QUARTER_RANGE
        ),
    )
}
