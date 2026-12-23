//! Text as curves (Rhino's TextObject): each glyph's outline read from a font with `ttf-parser`,
//! as lines and Bézier pieces joined into closed curves.

use crate::{Curve, KernelError, Point, Spline};

/// Curva's own type, Inter, used when no other font is asked for or found.
const INTER: &[u8] = include_bytes!("../../curva-app/fonts/Inter-Regular.ttf");

/// A font file's bytes: a system font by name if one is found, otherwise Inter.
#[must_use]
pub fn font_bytes(name: Option<&str>) -> Vec<u8> {
    let Some(name) = name.filter(|n| !n.trim().is_empty()) else {
        return INTER.to_vec();
    };
    let folders = [
        "C:\\Windows\\Fonts",
        "/usr/share/fonts/truetype",
        "/usr/share/fonts",
        "/Library/Fonts",
        "/System/Library/Fonts",
    ];
    let wanted = name.to_lowercase().replace(' ', "");
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_lowercase().replace(' ', ""))
                .unwrap_or_default();
            let font = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf"));
            if font
                && stem == wanted
                && let Ok(bytes) = std::fs::read(&path)
            {
                return bytes;
            }
        }
    }
    INTER.to_vec()
}

/// One glyph contour being traced.
struct Tracer {
    scale: f64,
    shift: f64,
    origin: Point,
    x: Point,
    y: Point,
    start: Option<Point>,
    at: Point,
    pieces: Vec<Curve>,
    contours: Vec<Curve>,
}

impl Tracer {
    fn place(&self, fx: f32, fy: f32) -> Point {
        let (u, v) = (
            (f64::from(fx) + self.shift) * self.scale,
            f64::from(fy) * self.scale,
        );
        std::array::from_fn(|k| self.origin[k] + self.x[k] * u + self.y[k] * v)
    }

    fn bezier(&mut self, points: Vec<Point>) {
        let degree = points.len() - 1;
        let mut knots = vec![0.0; degree + 1];
        knots.extend(std::iter::repeat_n(1.0, degree + 1));
        let end = *points.last().unwrap_or(&self.at);
        if crate::gap(self.at, end) > 1e-9 {
            let spline = Spline {
                degree,
                knots,
                points: points.iter().map(|p| [p[0], p[1], p[2], 1.0]).collect(),
            };
            if let Ok(curve) = spline.to_curve() {
                self.pieces.push(curve);
            }
        }
        self.at = end;
    }
}

impl skrifa::outline::OutlinePen for Tracer {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = self.place(x, y);
        self.start = Some(self.at);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.place(x, y);
        if crate::gap(self.at, to) > 1e-9
            && let Ok(line) = Curve::line(self.at, to)
        {
            self.pieces.push(line);
        }
        self.at = to;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let points = vec![self.at, self.place(x1, y1), self.place(x, y)];
        self.bezier(points);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let points = vec![
            self.at,
            self.place(x1, y1),
            self.place(x2, y2),
            self.place(x, y),
        ];
        self.bezier(points);
    }

    fn close(&mut self) {
        if let Some(start) = self.start.take() {
            self.line_to_point(start);
        }
        let pieces = std::mem::take(&mut self.pieces);
        if !pieces.is_empty()
            && let Ok(contour) = Curve::compound(pieces)
        {
            self.contours.push(contour);
        }
    }
}

impl Tracer {
    fn line_to_point(&mut self, to: Point) {
        if crate::gap(self.at, to) > 1e-9
            && let Ok(line) = Curve::line(self.at, to)
        {
            self.pieces.push(line);
        }
        self.at = to;
    }
}

/// The outlines of `text` set in `font` with capital height about `height`, starting at `origin`
/// along `x`, with `y` up the letters. Each glyph gives its closed contours; the outer ones and
/// their holes come together, in order.
pub fn text_outlines(
    text: &str,
    font: &[u8],
    height: f64,
    origin: Point,
    x: Point,
    y: Point,
) -> Result<Vec<Vec<Curve>>, KernelError> {
    use skrifa::MetadataProvider;
    use skrifa::instance::{LocationRef, Size};
    use skrifa::outline::DrawSettings;
    let face = read_face(font)?;
    // Everything in font units: the outlines are scaled to the height asked by `scale`.
    let (per_em, capital) = em_and_capital(&face);
    let outlines = face.outline_glyphs();
    let scale = height / capital.max(1.0);
    let (placed, _) = placements(&face, per_em, text);
    let mut glyphs = Vec::new();
    for (glyph, shift) in placed {
        let Some(glyph) = glyph else {
            continue;
        };
        let mut tracer = Tracer {
            scale,
            shift,
            origin,
            x,
            y,
            start: None,
            at: origin,
            pieces: Vec::new(),
            contours: Vec::new(),
        };
        if let Some(outline) = outlines.get(glyph) {
            let unscaled = DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
            let _ = outline.draw(unscaled, &mut tracer);
        }
        if !tracer.contours.is_empty() {
            glyphs.push(tracer.contours);
        }
    }
    Ok(glyphs)
}

/// The width of `text` set in `font` with capital height about `height`, in the same units as
/// [`text_outlines`] places its glyphs by: the advance of the whole text, scaled as its outlines are.
/// Both read the advances through the same placement, so a width and the glyphs drawn for it agree.
///
/// # Errors
///
/// When the font cannot be read.
pub fn text_width(text: &str, font: &[u8], height: f64) -> Result<f64, KernelError> {
    let face = read_face(font)?;
    let (per_em, capital) = em_and_capital(&face);
    let (_, advance) = placements(&face, per_em, text);
    Ok(advance * height / capital.max(1.0))
}

/// The font as a face, or the reason it could not be read.
fn read_face(font: &[u8]) -> Result<skrifa::FontRef<'_>, KernelError> {
    skrifa::FontRef::new(font).map_err(|e| KernelError(format!("the font could not be read: {e}")))
}

/// The em size and the capital height, in font units.
fn em_and_capital(face: &skrifa::FontRef<'_>) -> (f64, f64) {
    use skrifa::MetadataProvider;
    use skrifa::instance::{LocationRef, Size};
    let metrics = face.metrics(Size::unscaled(), LocationRef::default());
    let per_em = f64::from(metrics.units_per_em);
    (per_em, metrics.cap_height.map_or(per_em * 0.7, f64::from))
}

/// Each character of `text` with the glyph that draws it (none when the font has none) and where
/// that glyph starts, in font units; and the advance of the whole text.
fn placements(
    face: &skrifa::FontRef<'_>,
    per_em: f64,
    text: &str,
) -> (Vec<(Option<skrifa::GlyphId>, f64)>, f64) {
    use skrifa::MetadataProvider;
    use skrifa::instance::{LocationRef, Size};
    let widths = face.glyph_metrics(Size::unscaled(), LocationRef::default());
    let charmap = face.charmap();
    let mut advance = 0.0;
    let mut placed = Vec::new();
    for ch in text.chars() {
        match charmap.map(ch) {
            Some(glyph) => {
                placed.push((Some(glyph), advance));
                advance += f64::from(widths.advance_width(glyph).unwrap_or(0.0));
            }
            None => {
                placed.push((None, advance));
                advance += per_em * 0.5;
            }
        }
    }
    (placed, advance)
}

#[cfg(test)]
mod tests {
    use super::{font_bytes, text_outlines};

    #[test]
    fn letters_become_closed_curves_of_the_height_asked() {
        let glyphs = text_outlines(
            "Ao",
            &font_bytes(None),
            10.0,
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
        )
        .unwrap();
        assert_eq!(glyphs.len(), 2);
        // A has an outer contour and its hole; o has two.
        assert!(
            glyphs.iter().all(|g| g.len() == 2),
            "{:?}",
            glyphs.iter().map(Vec::len).collect::<Vec<_>>()
        );
        let top = glyphs[0]
            .iter()
            .flat_map(|c| c.sample().unwrap())
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max);
        assert!((top - 10.0).abs() < 0.5, "{top}");
        assert!(glyphs.iter().flatten().all(|c| c.is_closed().unwrap()));
    }

    #[test]
    fn a_text_width_is_the_advance_of_its_letters_and_grows_with_the_height() {
        use super::text_width;
        let font = font_bytes(None);
        assert_eq!(text_width("", &font, 10.0).unwrap(), 0.0);
        let one = text_width("A", &font, 10.0).unwrap();
        let two = text_width("AA", &font, 10.0).unwrap();
        assert!(one > 0.0 && (two - 2.0 * one).abs() < 1e-9, "{one} {two}");
        let double = text_width("A", &font, 20.0).unwrap();
        assert!((double - 2.0 * one).abs() < 1e-9, "{double} {one}");
    }
}
