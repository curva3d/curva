//! A page as a PNG picture, drawn without a window, so a printed sheet can be checked by eye from
//! the command line and in the UI checks. Fills are even-odd, as the page says; lines keep their
//! widths and dash patterns as the page says.

use curva_document::drawing::{Mark, Page, with_strokes};

/// The page as pixels at `dpi`: its width and height, then the picture's red, green and blue bytes row by row, from
/// the top. White paper, the marks drawn in order.
#[must_use]
pub fn page_rgb(page: &Page, dpi: f64) -> (usize, usize, Vec<u8>) {
    let scale = dpi / 25.4;
    let width = (page.size[0] * scale).ceil().max(1.0) as usize;
    let height = (page.size[1] * scale).ceil().max(1.0) as usize;
    let flip = height as f64;
    let pixels = page_rgb_mapped(&page.marks, width, height, scale, &|p| {
        [p[0] * scale, flip - p[1] * scale]
    });
    (width, height, pixels)
}

/// The marks drawn into a `width` by `height` picture of red, green and blue bytes, rows from the
/// top. Each page millimetre is `pixels_per_mm` pixels, and `to_picture` places a page point in
/// picture pixels. The page itself uses its own scale; the UI checks use the screen's scale.
#[must_use]
pub fn page_rgb_mapped(
    marks: &[Mark],
    width: usize,
    height: usize,
    pixels_per_mm: f64,
    to_picture: &dyn Fn([f64; 2]) -> [f64; 2],
) -> Vec<u8> {
    // The page is drawn SUPERSAMPLE times finer and averaged down, so edges are smoothed, and a
    // line keeps at least one output pixel wherever it falls.
    let wide = width * SUPERSAMPLE;
    let tall = height * SUPERSAMPLE;
    let fine = pixels_per_mm * SUPERSAMPLE as f64;
    let mut pixels = vec![255_u8; wide * tall * 3];
    let to_px = |p: [f64; 2]| {
        let q = to_picture(p);
        [q[0] * SUPERSAMPLE as f64, q[1] * SUPERSAMPLE as f64]
    };
    for mark in &with_strokes(marks) {
        match mark {
            Mark::Hatch { .. } | Mark::Text { .. } => {}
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
                fill(&mut pixels, wide, tall, &edges, *colour);
            }
            Mark::Line {
                points,
                closed,
                colour,
                width: line_width,
                dashes,
                ..
            } => {
                let mut points: Vec<[f64; 2]> = points.iter().map(|p| to_px(*p)).collect();
                if *closed && points.len() > 1 {
                    points.push(points[0]);
                }
                // At least half an output pixel either side of the line, so a thin line never
                // vanishes between two rounded positions.
                let radius = (line_width * fine / 2.0).max(0.5 * SUPERSAMPLE as f64);
                for (a, b) in dash_pieces(&points, dashes, fine) {
                    stroke(&mut pixels, wide, tall, a, b, radius, *colour);
                }
            }
        }
    }
    downsample(&pixels, wide, width, height)
}

/// The page as PNG bytes at `dpi`: white paper, the marks drawn in order.
///
/// # Errors
/// Returns the PNG encoder's error text if the picture cannot be encoded.
pub fn page_png(page: &Page, dpi: f64) -> Result<Vec<u8>, String> {
    let (width, height, pixels) = page_rgb(page, dpi);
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

/// The pieces of a polyline that are inked under a dash pattern. `dashes` are dash and gap lengths
/// in millimetres, alternating, read as the PDF writer reads them (absolute values; an odd count
/// repeats once to make an even one). `scale` turns millimetres into picture units. An empty or
/// zero pattern gives every segment whole.
fn dash_pieces(points: &[[f64; 2]], dashes: &[f64], scale: f64) -> Vec<([f64; 2], [f64; 2])> {
    let base: Vec<f64> = dashes
        .iter()
        .map(|d| if d.is_finite() { d.abs() * scale } else { 0.0 })
        .collect();
    let pattern: Vec<f64> = if base.len() % 2 == 1 {
        base.iter().chain(base.iter()).copied().collect()
    } else {
        base
    };
    let total: f64 = pattern.iter().sum();
    if pattern.is_empty() || total <= 0.0 {
        return points.windows(2).map(|w| (w[0], w[1])).collect();
    }
    let mut out = Vec::new();
    let mut index = 0_usize;
    let mut left = pattern[0];
    let mut on = true;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let mut walked = 0.0;
        let mut start = a;
        loop {
            let remaining = length - walked;
            if left >= remaining {
                // The rest of this segment lies within the current run.
                if on && remaining > 0.0 {
                    out.push((start, b));
                }
                left -= remaining;
                break;
            }
            walked += left;
            let t = walked / length;
            let at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            if on {
                out.push((start, at));
            }
            start = at;
            on = !on;
            index = (index + 1) % pattern.len();
            left = pattern[index];
        }
    }
    out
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

    /// The picture's pixels: width, height and RGB bytes.
    fn decode_rgb(bytes: &[u8]) -> (usize, usize, Vec<u8>) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .expect("reads");
        let mut buffer = vec![0_u8; reader.output_buffer_size().expect("a size")];
        let info = reader.next_frame(&mut buffer).expect("frame");
        (info.width as usize, info.height as usize, buffer)
    }

    #[test]
    fn each_item_of_a_page_is_drawn_alike_in_picture_and_svg() {
        // One filled square, one solid line and one dashed line on a 40 by 20 mm page at 25.4 dpi
        // (one picture pixel per millimetre, rows counted down from the top). The picture must
        // fill the square, ink the solid line along its length and leave gaps in the dashed one.
        // The SVG of the same page must carry the same colours, widths and dash pattern. The PDF
        // is written from the same page; its bytes are not read back here (no PDF reader in the
        // tree), so the PDF side is checked only for writing.
        let page = Page {
            name: "items".to_owned(),
            size: [40.0, 20.0],
            marks: vec![
                Mark::Fill {
                    contours: vec![vec![[2.0, 12.0], [8.0, 12.0], [8.0, 18.0], [2.0, 18.0]]],
                    colour: [0.0, 0.0, 1.0],
                    source: None,
                },
                Mark::Line {
                    points: vec![[0.0, 5.0], [40.0, 5.0]],
                    closed: false,
                    colour: [0.0, 0.0, 0.0],
                    width: 0.5,
                    dashes: Vec::new(),
                    source: None,
                    arc: None,
                },
                Mark::Line {
                    points: vec![[0.0, 9.0], [40.0, 9.0]],
                    closed: false,
                    colour: [0.0, 0.0, 0.0],
                    width: 0.5,
                    dashes: vec![2.0, 2.0],
                    source: None,
                    arc: None,
                },
            ],
        };
        let bytes = page_png(&page, 25.4).expect("encodes");
        let (width, height, pixels) = decode_rgb(&bytes);
        assert_eq!((width, height), (40, 20));
        let red = |x: usize, row: usize| pixels[(row * width + x) * 3];
        let blue = |x: usize, row: usize| pixels[(row * width + x) * 3 + 2];

        // The square: page y 12 to 18 is rows 2 to 8; its middle is column 5, row 5.
        assert!(
            red(5, 5) < 100 && blue(5, 5) > 200,
            "the square is not filled blue"
        );
        // The solid line at page y 5 is row 15.
        assert!(
            (2..38).all(|x| red(x, 15) < 200),
            "the solid line has a gap"
        );
        // The dashed line's gaps are measured at a finer scale in
        // `a_dashed_line_has_gaps_and_a_solid_one_has_none`; here the items are compared with the SVG.

        let svg = curva_pdf::write_svg(&page);
        assert_eq!(
            svg.matches("stroke-dasharray").count(),
            1,
            "one dashed line in the SVG"
        );
        assert!(
            svg.contains(r#"stroke-dasharray="2 2""#),
            "the SVG dash pattern differs"
        );
        assert_eq!(
            svg.matches(r#"stroke-width="0.5""#).count(),
            2,
            "line widths differ"
        );
        assert!(svg.contains("#0000ff"), "the SVG fill colour differs");
        assert!(
            curva_pdf::write_pdf(std::slice::from_ref(&page)).is_ok(),
            "no PDF"
        );
    }

    /// How many columns of the middle row of a 40 by 10 mm page at 254 dpi (10 pixels a millimetre) carry ink for `dashes`. At a finer scale a 2 mm gap is wide enough to be white.
    fn inked_columns(dashes: Vec<f64>) -> usize {
        let page = Page {
            name: "dash".to_owned(),
            size: [40.0, 10.0],
            marks: vec![Mark::Line {
                points: vec![[0.0, 5.0], [40.0, 5.0]],
                closed: false,
                colour: [0.0, 0.0, 0.0],
                width: 0.5,
                dashes,
                source: None,
                arc: None,
            }],
        };
        let bytes = page_png(&page, 254.0).expect("encodes");
        let mut reader = png::Decoder::new(std::io::Cursor::new(&bytes))
            .read_info()
            .expect("reads");
        let mut buffer = vec![0_u8; reader.output_buffer_size().expect("a size")];
        let info = reader.next_frame(&mut buffer).expect("frame");
        let (width, row) = (info.width as usize, info.height as usize / 2);
        (0..width)
            .filter(|x| buffer[(row * width + x) * 3] < 200)
            .count()
    }

    #[test]
    fn a_dashed_line_has_gaps_and_a_solid_one_has_none() {
        // Two millimetres on, two off, over 40 mm: about half the row is inked. A solid line
        // inks nearly all of it.
        let dashed = inked_columns(vec![2.0, 2.0]);
        let solid = inked_columns(Vec::new());
        assert!(
            (140..=280).contains(&dashed),
            "dashed row inks {dashed} of 400 columns"
        );
        assert!(solid >= 380, "solid row inks {solid} of 400 columns");
    }
}
