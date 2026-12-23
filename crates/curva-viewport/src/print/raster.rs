//! A page as a PNG picture, drawn without a window, so a printed sheet can be checked by eye from
//! the command line and in the UI checks. Fills follow their rule, as the page says; lines keep their
//! widths; dashes are drawn solid.

use curva_document::drawing::{Mark, Page};

/// The page as PNG bytes at `dpi`: white paper, the marks drawn in order.
///
/// # Errors
/// Returns the PNG encoder's error text if the picture cannot be encoded.
pub fn page_png(page: &Page, dpi: f64) -> Result<Vec<u8>, String> {
    let scale = dpi / 25.4;
    let width = (page.size[0] * scale).ceil().max(1.0) as usize;
    let height = (page.size[1] * scale).ceil().max(1.0) as usize;
    // The page is drawn SUPERSAMPLE times finer and averaged down, so edges are smoothed, and a
    // line keeps at least one output pixel wherever it falls.
    let wide = width * SUPERSAMPLE;
    let tall = height * SUPERSAMPLE;
    let fine = scale * SUPERSAMPLE as f64;
    let mut pixels = vec![255_u8; wide * tall * 3];
    let to_px = |p: [f64; 2]| [p[0] * fine, tall as f64 - p[1] * fine];
    for mark in &page.marks {
        match mark {
            Mark::Fill {
                contours,
                colour,
                rule,
                ..
            } => {
                let mut edges = Vec::new();
                for contour in contours.iter().filter(|c| c.len() > 2) {
                    let points: Vec<[f64; 2]> = contour.iter().map(|p| to_px(*p)).collect();
                    for i in 0..points.len() {
                        edges.push((points[i], points[(i + 1) % points.len()]));
                    }
                }
                fill(&mut pixels, wide, tall, &edges, *colour, *rule);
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
                // At least half an output pixel either side of the line, so a thin line never
                // vanishes between two rounded positions.
                let radius = (line_width * fine / 2.0).max(0.5 * SUPERSAMPLE as f64);
                for pair in points.windows(2) {
                    stroke(&mut pixels, wide, tall, pair[0], pair[1], radius, *colour);
                }
            }
        }
    }
    let pixels = downsample(&pixels, wide, width, height);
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

/// How many times finer the page is drawn than the picture it is written to.
const SUPERSAMPLE: usize = 2;

/// The fine picture averaged down by [`SUPERSAMPLE`] in each direction, to `width` by `height`.
fn downsample(fine: &[u8], fine_width: usize, width: usize, height: usize) -> Vec<u8> {
    let mut out = vec![0_u8; width * height * 3];
    let area = (SUPERSAMPLE * SUPERSAMPLE) as u32;
    for y in 0..height {
        for x in 0..width {
            for channel in 0..3 {
                let mut sum = 0_u32;
                for dy in 0..SUPERSAMPLE {
                    for dx in 0..SUPERSAMPLE {
                        let at = ((y * SUPERSAMPLE + dy) * fine_width + (x * SUPERSAMPLE + dx)) * 3;
                        sum += u32::from(fine[at + channel]);
                    }
                }
                out[(y * width + x) * 3 + channel] = ((sum + area / 2) / area) as u8;
            }
        }
    }
    out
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

/// Fills the area of `edges` by `rule`, scanline by scanline through each row's middle: even-odd
/// pairs the crossings, non-zero counts each crossing's direction and fills while the count is not zero.
fn fill(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    edges: &[([f64; 2], [f64; 2])],
    colour: [f32; 3],
    rule: curva_document::drawing::FillRule,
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
        let mut crossings: Vec<(f64, i32)> = edges
            .iter()
            .filter(|(a, b)| (a[1] <= y) != (b[1] <= y))
            .map(|(a, b)| {
                let x = a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                (x, if b[1] > a[1] { 1 } else { -1 })
            })
            .collect();
        crossings.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut spans: Vec<(f64, f64)> = Vec::new();
        match rule {
            curva_document::drawing::FillRule::EvenOdd => {
                for pair in crossings.chunks_exact(2) {
                    spans.push((pair[0].0, pair[1].0));
                }
            }
            curva_document::drawing::FillRule::NonZero => {
                let mut winding = 0;
                let mut start = 0.0;
                for &(x, direction) in &crossings {
                    let was_inside = winding != 0;
                    winding += direction;
                    if !was_inside && winding != 0 {
                        start = x;
                    } else if was_inside && winding == 0 {
                        spans.push((start, x));
                    }
                }
            }
        }
        for (left, right) in spans {
            let from = left.round().max(0.0) as i64;
            let to = right.round().min(width as f64) as i64;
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
    fn a_thin_line_has_no_gaps_at_150_dpi() {
        // A 0.1 mm line along a 40 mm page, at 150 dpi (about 0.6 pixels wide): every column of
        // the line must have ink somewhere in the rows the line covers.
        let page = Page {
            name: "thin".to_owned(),
            size: [40.0, 40.0],
            marks: vec![Mark::Line {
                points: vec![[0.0, 20.0], [40.0, 20.0]],
                closed: false,
                colour: [0.0, 0.0, 0.0],
                width: 0.1,
                dashes: Vec::new(),
                source: None,
                arc: None,
            }],
        };
        let bytes = page_png(&page, 150.0).expect("encodes");
        let decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
        let mut reader = decoder.read_info().expect("reads");
        let mut buffer = vec![0_u8; reader.output_buffer_size().expect("a size")];
        let info = reader.next_frame(&mut buffer).expect("frame");
        let (width, height) = (info.width as usize, info.height as usize);
        let line_row = ((40.0_f64 - 20.0) * 150.0 / 25.4).round() as usize;
        for x in 2..width - 2 {
            let inked = (line_row - 2..=line_row + 2).any(|y| buffer[(y * width + x) * 3] < 200);
            assert!(
                inked,
                "gap in the thin line at column {x} of {width} (height {height})"
            );
        }
    }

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
                    rule: curva_document::drawing::FillRule::EvenOdd,
                },
                Mark::Line {
                    points: vec![[0.0, 0.0], [50.0, 40.0]],
                    closed: false,
                    colour: [1.0, 0.0, 0.0],
                    width: 0.5,
                    dashes: Vec::new(),
                    source: None,
                    arc: None,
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
