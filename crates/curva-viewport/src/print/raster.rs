//! A page as a PNG picture, drawn without a window, so a printed sheet can be checked by eye from
//! the command line and in the UI checks. Fills are even-odd, as the page says; lines keep their
//! widths; dashes are drawn solid.

use curva_document::drawing::{Mark, Page};

/// The page as pixels at `dpi`: white paper, the marks drawn in order, as width, height and RGB bytes.
///
/// # Errors
/// Returns the PNG encoder's error text if the picture cannot be encoded.
pub fn page_pixels(page: &Page, dpi: f64) -> (usize, usize, Vec<u8>) {
    let scale = dpi / 25.4;
    let width = (page.size[0] * scale).ceil().max(1.0) as usize;
    let height = (page.size[1] * scale).ceil().max(1.0) as usize;
    let mut pixels = vec![255_u8; width * height * 3];
    let to_px = |p: [f64; 2]| [p[0] * scale, height as f64 - p[1] * scale];
    for mark in &page.marks {
        match mark {
            Mark::Text { .. } => {}
            Mark::Fill {
                contours, colour, ..
            } => {
                let mut edges = Vec::new();
                for contour in contours.iter().filter(|c| c.len() > 2) {
                    let points: Vec<[f64; 2]> = contour.iter().map(|p| to_px(*p)).collect();
                    for i in 0..points.len() {
                        edges.push((points[i], points[(i + 1) % points.len()]));
                    }
                }
                fill(&mut pixels, width, height, &edges, *colour);
            }
            Mark::Line {
                points,
                closed,
                colour,
                width: line_width,
                ..
            } => {
                let mut points: Vec<[f64; 2]> = points.iter().map(|p| to_px(*p)).collect();
                if *closed && points.len() > 1 {
                    points.push(points[0]);
                }
                let radius = (line_width * scale / 2.0).max(0.5);
                for pair in points.windows(2) {
                    stroke(
                        &mut pixels,
                        width,
                        height,
                        pair[0],
                        pair[1],
                        radius,
                        *colour,
                    );
                }
            }
        }
    }
    (width, height, pixels)
}

/// The page as PNG bytes at `dpi`: white paper, the marks drawn in order.
///
/// # Errors
/// Returns the PNG encoder's error text if the picture cannot be encoded.
pub fn page_png(page: &Page, dpi: f64) -> Result<Vec<u8>, String> {
    let (width, height, pixels) = page_pixels(page, dpi);
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
        writer
            .write_image_data(&pixels)
            .map_err(|error| error.to_string())?;
    }
    Ok(out)
}

/// The colour as bytes.
fn rgb(colour: [f32; 3]) -> [u8; 3] {
    colour.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn set(pixels: &mut [u8], width: usize, height: usize, x: i64, y: i64, colour: [u8; 3]) {
    if x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height {
        let at = (y as usize * width + x as usize) * 3;
        pixels[at..at + 3].copy_from_slice(&colour);
    }
}

/// Fills the even-odd area of `edges`, scanline by scanline through each row's middle.
fn fill(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    edges: &[([f64; 2], [f64; 2])],
    colour: [f32; 3],
) {
    let colour = rgb(colour);
    let low = edges
        .iter()
        .flat_map(|(a, b)| [a[1], b[1]])
        .fold(f64::INFINITY, f64::min);
    let high = edges
        .iter()
        .flat_map(|(a, b)| [a[1], b[1]])
        .fold(f64::NEG_INFINITY, f64::max);
    if !low.is_finite() {
        return;
    }
    let first = low.floor().max(0.0) as usize;
    let last = (high.ceil().max(0.0) as usize).min(height);
    for row in first..last {
        let y = row as f64 + 0.5;
        let mut crossings: Vec<f64> = edges
            .iter()
            .filter(|(a, b)| (a[1] <= y) != (b[1] <= y))
            .map(|(a, b)| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
            .collect();
        crossings.sort_by(f64::total_cmp);
        for span in crossings.windows(2).step_by(2) {
            let from = span[0].round().max(0.0) as i64;
            let to = span[1].round().min(width as f64) as i64;
            for x in from..to {
                set(pixels, width, height, x, row as i64, colour);
            }
        }
    }
}

/// Draws a line from `a` to `b`, a disc of `radius` pixels stamped along it.
fn stroke(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    a: [f64; 2],
    b: [f64; 2],
    radius: f64,
    colour: [f32; 3],
) {
    let colour = rgb(colour);
    let steps = ((b[0] - a[0]).abs().max((b[1] - a[1]).abs()) / 0.5)
        .ceil()
        .max(1.0) as usize;
    let reach = radius.ceil() as i64;
    for step in 0..=steps {
        let t = step as f64 / steps as f64;
        let x = a[0] + (b[0] - a[0]) * t;
        let y = a[1] + (b[1] - a[1]) * t;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let (px, py) = (dx as f64, dy as f64);
                if px * px + py * py <= radius * radius {
                    set(
                        pixels,
                        width,
                        height,
                        x.round() as i64 + dx,
                        y.round() as i64 + dy,
                        colour,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_and_a_line_draw_as_png() {
        let page = Page {
            name: "test".to_owned(),
            size: [50.0, 40.0],
            marks: vec![
                Mark::Fill {
                    contours: vec![vec![[10.0, 10.0], [30.0, 10.0], [30.0, 30.0], [10.0, 30.0]]],
                    colour: [0.0, 0.0, 1.0],
                    source: None,
                },
                Mark::Line {
                    points: vec![[0.0, 0.0], [50.0, 40.0]],
                    closed: false,
                    colour: [1.0, 0.0, 0.0],
                    width: 0.5,
                    dashes: Vec::new(),
                    source: None,
                },
            ],
        };
        let bytes = page_png(&page, 25.4).expect("encodes");
        assert!(bytes.starts_with(b"\x89PNG"));
        // 25.4 dpi is one pixel per millimetre: a 50 by 40 picture.
        let decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
        let reader = decoder.read_info().expect("reads");
        assert_eq!((reader.info().width, reader.info().height), (50, 40));
    }
}
