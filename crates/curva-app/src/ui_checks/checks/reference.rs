//! The reference plan: a small building with walls, a door, a window and a dimension, printed as a PDF
//! at 1:50 and 1:100 and compared with stored pictures, so a change in line weights, hatches or cut lines
//! is noticed. The stair is not in it until the stair object is on main (#1549).

use super::printing::add_sheets_at;
use super::*;
use curva_document::fields::FieldContext;
use curva_viewport::print::{LayoutDrawing, PrintColour, layout_drawing_styled};

/// The pictures are written at this resolution.
const DPI: f64 = 150.0;
/// A pixel differs when a channel differs by more than this (of 255), so anti-aliasing does not count.
const CHANNEL_TOLERANCE: u8 = 8;
/// A picture fails when more than this share of its pixels differ: a line one step thinner is enough.
const MAX_DIFFERING_SHARE: f64 = 0.001;
/// The drawing's area on the sheet, as fractions of the picture (left, top, right, bottom): the
/// sheet's own frame. Only its pixels are counted, so the margins of the sheet do not dilute a change.
const DRAWING_AREA: (f64, f64, f64, f64) = (0.067, 0.144, 0.607, 0.907);
/// The reference pictures, one per scale, kept in the repository under tests/reference/print.
const REFERENCE: [(&str, &str); 2] = [("plan-1-50.png", "1:50"), ("plan-1-100.png", "1:100")];

pub(super) fn reference_print_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        // Four walls round a 6 m by 4 m room, each from the last one's end.
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("6000,0"),
        Step::Command("6000,4000"),
        Step::Command("0,4000"),
        Step::Command("0,0"),
        Step::Escape,
        Step::Wait(8),
        Step::Command("door"),
        Step::Command("1500,0"),
        Step::Wait(6),
        Step::Command("window"),
        Step::Command("4500,4000"),
        Step::Wait(6),
        Step::Command("dim"),
        Step::Command("0,-800"),
        Step::Command("6000,-800"),
        Step::Command("3000,-900"),
        Step::Wait(6),
        Step::Do(
            "add the reference sheets at 1:50 and 1:100",
            add_reference_sheets,
        ),
        Step::Check("R1 the reference plan prints to a PDF", print_reference_pdf),
        Step::Check(
            "R2 the reference plans match their stored pictures",
            match_stored_pictures,
        ),
    ]
}

fn add_reference_sheets(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let scales = [("Reference 50", 0.02), ("Reference 100", 0.01)];
    add_sheets_at(c, run, "Paper", [3000.0, 2000.0, 0.0], &scales)?;
    verdict(run.ids.len() == 3, format!("{} sheet ids", run.ids.len()))
}

/// The page of sheet `number` (0 for 1:50, 1 for 1:100), as printed.
fn reference_drawing(c: &Curva, run: &UiChecks, number: usize) -> Result<LayoutDrawing, String> {
    let sheet = *run
        .ids
        .get(1 + number)
        .ok_or("the reference sheets were not added")?;
    let style = crate::styles::style_of(&c.doc, &c.panes[0]);
    layout_drawing_styled(
        &c.doc,
        sheet,
        &FieldContext::default(),
        PrintColour::Display,
        Some(&*style),
    )
    .ok_or_else(|| "the sheet has no page".to_owned())
}

fn print_reference_pdf(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let path = run.folder.join("reference.pdf");
    let layouts = run.ids.iter().skip(1).copied().collect();
    c.print(&curva_commands::PrintJob {
        layouts,
        black: false,
        to: curva_commands::PrintTo::Pdf(path.display().to_string()),
    });
    let pdf = std::fs::read(&path).map_err(debug_text)?;
    verdict(
        pdf.starts_with(b"%PDF") && pdf.len() > 1000,
        format!("reference.pdf, {} bytes", pdf.len()),
    )
}

/// A decoded picture: its size, its channels per pixel, and its bytes.
struct Picture {
    width: u32,
    height: u32,
    channels: usize,
    data: Vec<u8>,
}

fn decode(bytes: &[u8]) -> Result<Picture, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(debug_text)?;
    let mut data = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or("the picture is too large")?
    ];
    let info = reader.next_frame(&mut data).map_err(debug_text)?;
    data.truncate(info.buffer_size());
    Ok(Picture {
        width: info.width,
        height: info.height,
        channels: info.color_type.samples(),
        data,
    })
}

fn encode(picture: &Picture) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, picture.width, picture.height);
        encoder.set_color(match picture.channels {
            1 => png::ColorType::Grayscale,
            2 => png::ColorType::GrayscaleAlpha,
            3 => png::ColorType::Rgb,
            _ => png::ColorType::Rgba,
        });
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(debug_text)?;
        writer.write_image_data(&picture.data).map_err(debug_text)?;
        writer.finish().map_err(debug_text)?;
    }
    Ok(out)
}

/// How a new picture differs from the stored one: the share of differing pixels, and the new picture
/// with those pixels marked in red.
struct Comparison {
    share: f64,
    marked: Picture,
}

fn compare(stored: &Picture, fresh: &Picture) -> Comparison {
    let same_shape = stored.width == fresh.width
        && stored.height == fresh.height
        && stored.channels == fresh.channels;
    if !same_shape {
        return Comparison {
            share: 1.0,
            marked: Picture {
                width: fresh.width,
                height: fresh.height,
                channels: fresh.channels,
                data: fresh.data.clone(),
            },
        };
    }
    let channels = fresh.channels;
    let pixels = (fresh.width as usize) * (fresh.height as usize);
    let mut marked = fresh.data.clone();
    let mut differing = 0usize;
    let (width, height) = (fresh.width as usize, fresh.height as usize);
    let (left, top) = (
        (DRAWING_AREA.0 * width as f64) as usize,
        (DRAWING_AREA.1 * height as f64) as usize,
    );
    let (right, bottom) = (
        (DRAWING_AREA.2 * width as f64) as usize,
        (DRAWING_AREA.3 * height as f64) as usize,
    );
    let mut counted = 0usize;
    for index in 0..pixels {
        let (x, y) = (index % width, index / width);
        let inside = (left..right).contains(&x) && (top..bottom).contains(&y);
        let range = index * channels..(index + 1) * channels;
        let differs = stored.data[range.clone()]
            .iter()
            .zip(&fresh.data[range.clone()])
            .any(|(a, b)| a.abs_diff(*b) > CHANNEL_TOLERANCE);
        if inside {
            counted += 1;
        }
        if differs && inside {
            differing += 1;
            for (k, value) in marked[range].iter_mut().enumerate() {
                *value = match k {
                    0 => 255,
                    1 | 2 => 0,
                    _ => 255,
                };
            }
        }
    }
    let share = if counted == 0 {
        0.0
    } else {
        differing as f64 / counted as f64
    };
    Comparison {
        share,
        marked: Picture {
            width: fresh.width,
            height: fresh.height,
            channels,
            data: marked,
        },
    }
}

/// Writes both plans as PNG pictures to the check's folder and compares each with its stored picture. A
/// picture with no stored one fails. A differing picture writes the new one, the stored one (as old-) and
/// the new one with its differences marked in red (as diff-), so the owner can look at them.
fn match_stored_pictures(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference/print");
    let mut report = Vec::new();
    let mut pass = true;
    for (number, (name, label)) in REFERENCE.iter().enumerate() {
        let drawing = reference_drawing(c, run, number)?;
        let bytes = curva_viewport::print::page_png(&drawing.page, DPI)?;
        let fresh_path = run.folder.join(name);
        std::fs::write(&fresh_path, &bytes).map_err(debug_text)?;
        let fresh_shown = fresh_path.display().to_string();
        match std::fs::read(folder.join(name)) {
            Err(_) => {
                pass = false;
                report.push(format!(
                    "{label}: no stored picture; the new one is at {fresh_shown}"
                ));
            }
            Ok(stored_bytes) => {
                let comparison = compare(&decode(&stored_bytes)?, &decode(&bytes)?);
                if comparison.share <= MAX_DIFFERING_SHARE {
                    report.push(format!("{label}: same"));
                } else {
                    pass = false;
                    std::fs::write(run.folder.join(format!("old-{name}")), &stored_bytes)
                        .map_err(debug_text)?;
                    let marked = encode(&comparison.marked)?;
                    std::fs::write(run.folder.join(format!("diff-{name}")), &marked)
                        .map_err(debug_text)?;
                    report.push(format!(
                        "{label}: {:.3}% of pixels differ; new, old and diff pictures are in {}",
                        comparison.share * 100.0,
                        run.folder.display()
                    ));
                }
            }
        }
    }
    verdict(pass, report.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A white picture, 500 by 500 pixels, in RGB.
    fn white() -> Picture {
        Picture {
            width: 500,
            height: 500,
            channels: 3,
            data: vec![255; 500 * 500 * 3],
        }
    }

    /// A black horizontal line of `width` pixels, 400 pixels long, at row 100.
    fn with_line(width: usize) -> Picture {
        let mut picture = white();
        for row in 100..100 + width {
            for column in 50..450 {
                let at = (row * 500 + column) * 3;
                picture.data[at..at + 3].fill(0);
            }
        }
        picture
    }

    #[test]
    fn an_identical_picture_has_no_differing_pixels() {
        let line = with_line(2);
        assert_eq!(compare(&with_line(2), &line).share, 0.0);
    }

    #[test]
    fn anti_aliasing_within_the_tolerance_is_not_a_difference() {
        let mut shaded = white();
        shaded.data.iter_mut().for_each(|value| *value -= 4);
        assert_eq!(compare(&white(), &shaded).share, 0.0);
    }

    #[test]
    fn a_line_one_step_thinner_fails() {
        // 400 pixels of a 250 000-pixel picture: 0.16 per cent, above the 0.1 per cent limit.
        let share = compare(&with_line(2), &with_line(1)).share;
        assert!(share > MAX_DIFFERING_SHARE, "share was {share}");
    }

    #[test]
    fn a_single_small_speck_passes() {
        let mut speck = white();
        speck.data[0] = 0;
        assert!(compare(&white(), &speck).share <= MAX_DIFFERING_SHARE);
    }

    #[test]
    fn a_picture_of_another_size_fails() {
        let small = Picture {
            width: 10,
            height: 10,
            channels: 3,
            data: vec![255; 300],
        };
        assert_eq!(compare(&white(), &small).share, 1.0);
    }
}
