//! Height marks (spec `visualarq-documentation.md`, height marks): the number a plan or section
//! shows at a point, as metres with a sign, relative to the ground floor unless it is absolute.
//! This module holds the numbers; the mark itself is drawn with them.

/// The true minus sign (U+2212), which a height mark writes for a value below zero.
pub const MINUS: char = '\u{2212}';

/// A height in metres relative to the ground floor: `height - ground`, or `height` itself for an
/// absolute mark.
#[must_use]
pub fn relative_to(ground: f64, height: f64, absolute: bool) -> f64 {
    if absolute { height } else { height - ground }
}

/// A height in metres, shown with `decimals` decimals and a sign: `±0.00` for zero (or a value
/// that rounds to it), `+3.00` above it, and `−0.45` below it with the true minus.
#[must_use]
pub fn words(metres: f64, decimals: usize) -> String {
    let factor = 10f64.powi(i32::try_from(decimals).unwrap_or(i32::MAX));
    let rounded = (metres * factor).round() / factor;
    if rounded == 0.0 {
        return format!("±{:.*}", decimals, 0.0);
    }
    let sign = if rounded > 0.0 { '+' } else { MINUS };
    format!("{sign}{:.*}", decimals, rounded.abs())
}

#[cfg(test)]
mod tests {
    use super::{MINUS, relative_to, words};

    #[test]
    fn zero_is_plus_or_minus_and_the_sign_follows_the_height() {
        assert_eq!(words(0.0, 2), "±0.00");
        assert_eq!(words(3.0, 2), "+3.00");
        assert_eq!(words(-0.45, 2), format!("{MINUS}0.45"));
        // A value that rounds to zero at two decimals reads as zero, not as a minus.
        assert_eq!(words(-0.004, 2), "±0.00");
    }

    #[test]
    fn a_millimetre_model_and_a_metre_model_read_the_same() {
        // 3000 mm in a millimetre model, and 3 in a metre model, are both 3 m.
        let millimetres = 3000.0 * 1.0 / 1000.0;
        let metres_model = 3.0 * 1000.0 / 1000.0;
        assert_eq!(words(millimetres, 2), "+3.00");
        assert_eq!(words(metres_model, 2), "+3.00");
        // Below zero: -450 mm in millimetres, -0.45 in metres.
        assert_eq!(words(-450.0 / 1000.0, 2), format!("{MINUS}0.45"));
    }

    #[test]
    fn relative_marks_subtract_the_ground_and_absolute_ones_do_not() {
        assert_eq!(relative_to(1.0, 4.0, false), 3.0);
        assert_eq!(relative_to(1.0, 4.0, true), 4.0);
        assert_eq!(
            words(relative_to(1.0, 0.55, false), 2),
            format!("{MINUS}0.45")
        );
    }

    #[test]
    fn more_decimals_are_shown() {
        assert_eq!(words(3.0, 0), "+3");
        assert_eq!(words(3.125, 3), "+3.125");
    }
}

/// The points of a height mark's triangle in plan or section: its tip at `tip`, its base
/// `height` above the tip and `width` across, all in the model's unit. The triangle is closed by
/// its first point.
#[must_use]
pub fn triangle(tip: [f64; 2], width: f64, height: f64) -> [[f64; 2]; 4] {
    let half = width / 2.0;
    [
        tip,
        [tip[0] - half, tip[1] + height],
        [tip[0] + half, tip[1] + height],
        tip,
    ]
}

/// A length on paper, in millimetres, as the model's unit at a scale of one on `denominator`:
/// the model's length for `paper_mm` of paper, so that a symbol keeps its paper size at any scale.
/// `unit_mm` is the model's unit in millimetres.
#[must_use]
pub fn model_length(paper_mm: f64, denominator: f64, unit_mm: f64) -> f64 {
    paper_mm * denominator / unit_mm
}

#[cfg(test)]
mod symbol_tests {
    use super::{model_length, triangle};

    #[test]
    fn the_triangle_has_its_tip_at_the_point_and_its_base_above_it() {
        let shape = triangle([1.0, 2.0], 0.4, 0.6);
        assert_eq!(shape[0], [1.0, 2.0]);
        assert_eq!(shape[1], [0.8, 2.6]);
        assert_eq!(shape[2], [1.2, 2.6]);
        assert_eq!(shape[3], [1.0, 2.0]);
    }

    #[test]
    fn a_symbol_keeps_its_paper_size_at_any_scale_in_a_millimetre_and_a_metre_model() {
        // 3 mm on paper at 1:50 is 150 mm in a millimetre model and 0.15 m in a metre model.
        assert!((model_length(3.0, 50.0, 1.0) - 150.0).abs() < 1e-9);
        assert!((model_length(3.0, 50.0, 1000.0) - 0.15).abs() < 1e-9);
        // At 1:100 it doubles in the model, as the scale does.
        assert!((model_length(3.0, 100.0, 1.0) - 300.0).abs() < 1e-9);
    }
}

/// The user text of a height mark: its own marker, the point it reads (model units, `x y z`), and
/// its options. A mark whose source is gone keeps its last number and carries [`HEIGHT_GONE_KEY`].
pub const HEIGHT_KEY: &str = ".curva.va.height";
/// The point a mark reads, `x y z` in model units.
pub const HEIGHT_POINT_KEY: &str = ".curva.va.height.point";
/// `1` for a plan mark, which reads the floor below the point; absent for a section or elevation
/// mark, which reads the point's own height.
pub const HEIGHT_PLAN_KEY: &str = ".curva.va.height.plan";
/// `1` for an absolute mark, which shows the height and not the height above the ground floor.
pub const HEIGHT_ABSOLUTE_KEY: &str = ".curva.va.height.absolute";
/// How many decimals the number shows.
pub const HEIGHT_DECIMALS_KEY: &str = ".curva.va.height.decimals";
/// `1` for a finished floor's symbol (filled), absent for a raw floor's (open).
pub const HEIGHT_FILLED_KEY: &str = ".curva.va.height.filled";
/// `1` while the mark's source is gone: its number is the last one it read.
pub const HEIGHT_GONE_KEY: &str = ".curva.va.height.gone";
/// The level that reads zero, by id, when the user chose one other than the ground floor.
pub const HEIGHT_ZERO_KEY: &str = ".curva.va.height.zero";

/// What a new height mark shows: where it reads, its relative or absolute number, its decimals,
/// and whether its symbol is filled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkOptions {
    /// Whether it reads the floor below its point (a plan) or the point's own height.
    pub plan: bool,
    /// Whether its number is the height itself, not the height above the ground floor.
    pub absolute: bool,
    /// The decimals of its number.
    pub decimals: usize,
    /// Whether its symbol is filled (a finished floor).
    pub filled: bool,
    /// The level that reads '±0.00', by id; `None` for the ground floor.
    pub zero: Option<u64>,
}

/// The user text that writes a mark's options and point, to store on its object.
#[must_use]
pub fn user_text(point: curva_kernel::Point, options: MarkOptions) -> Vec<(String, String)> {
    let mut pairs = vec![
        (HEIGHT_KEY.to_owned(), "1".to_owned()),
        (
            HEIGHT_POINT_KEY.to_owned(),
            format!("{} {} {}", point[0], point[1], point[2]),
        ),
        (HEIGHT_DECIMALS_KEY.to_owned(), options.decimals.to_string()),
    ];
    if options.plan {
        pairs.push((HEIGHT_PLAN_KEY.to_owned(), "1".to_owned()));
    }
    if options.absolute {
        pairs.push((HEIGHT_ABSOLUTE_KEY.to_owned(), "1".to_owned()));
    }
    if options.filled {
        pairs.push((HEIGHT_FILLED_KEY.to_owned(), "1".to_owned()));
    }
    if let Some(zero) = options.zero {
        pairs.push((HEIGHT_ZERO_KEY.to_owned(), zero.to_string()));
    }
    pairs
}

/// The point and options a mark's user text holds, or `None` when it is not a mark.
#[must_use]
pub fn read(
    text: &std::collections::BTreeMap<String, String>,
) -> Option<(curva_kernel::Point, MarkOptions)> {
    text.get(HEIGHT_KEY)?;
    let mut parts = text
        .get(HEIGHT_POINT_KEY)?
        .split_whitespace()
        .map(str::parse::<f64>);
    let point = [
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    ];
    let options = MarkOptions {
        plan: text.contains_key(HEIGHT_PLAN_KEY),
        absolute: text.contains_key(HEIGHT_ABSOLUTE_KEY),
        decimals: text
            .get(HEIGHT_DECIMALS_KEY)
            .and_then(|d| d.parse().ok())
            .unwrap_or(2),
        filled: text.contains_key(HEIGHT_FILLED_KEY),
        zero: text.get(HEIGHT_ZERO_KEY).and_then(|z| z.parse().ok()),
    };
    Some((point, options))
}

/// Whether `p` lies inside the closed plan outline `poly` (even-odd rule).
fn inside_plan(poly: &[curva_kernel::Point], p: [f64; 2]) -> bool {
    let mut inside = false;
    let Some(mut j) = poly.len().checked_sub(1) else {
        return false;
    };
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

impl crate::Document {
    /// The height in metres of a model length in the model's unit.
    fn metres_of(&self, model: f64) -> f64 {
        model * self.state().unit.millimetres() / 1000.0
    }

    /// The ground floor's height in metres: the level at zero, else the lowest level at or above
    /// zero, else the highest one below it, else zero with no levels.
    #[must_use]
    pub fn ground_metres(&self) -> f64 {
        self.zero_metres(None)
    }

    /// The height in metres of the level that reads zero: the one chosen by id, else the ground floor.
    #[must_use]
    pub fn zero_metres(&self, zero: Option<u64>) -> f64 {
        let levels = self.state().levels.highest_first();
        if let Some(level) = zero.and_then(|id| levels.iter().find(|l| l.id == id)) {
            return self.metres_of(level.elevation);
        }
        let elevations: Vec<f64> = levels.iter().map(|l| l.elevation).collect();
        let chosen = elevations
            .iter()
            .copied()
            .filter(|e| *e == 0.0)
            .next()
            .or_else(|| {
                elevations
                    .iter()
                    .copied()
                    .filter(|e| *e >= 0.0)
                    .reduce(f64::min)
            })
            .or_else(|| elevations.iter().copied().reduce(f64::max));
        chosen.map_or(0.0, |e| self.metres_of(e))
    }

    /// The reading of a mark at `point`, in metres. A plan reads the floor below the point: the
    /// top of the highest built slab under it at or below the point, else the highest level at or
    /// below it. A section or elevation reads the point's own height. `None` when a plan finds no
    /// floor.
    #[must_use]
    pub fn height_reading(&self, point: curva_kernel::Point, plan: bool) -> Option<f64> {
        let z = self.metres_of(point[2]);
        if !plan {
            return Some(z);
        }
        let below = self
            .state()
            .objects
            .iter()
            .filter_map(|o| {
                let crate::Shape::Opo(slab) = &o.shape else {
                    return None;
                };
                let outline = slab.inputs.get(crate::opo::BOUNDARY)?;
                if !inside_plan(outline, [point[0], point[1]]) {
                    return None;
                }
                let definition = self
                    .state()
                    .blocks
                    .iter()
                    .find(|d| Some(d.id) == slab.built)?;
                definition
                    .objects
                    .iter()
                    .filter_map(|part| part.shape.bounds().map(|(_, hi)| hi[2]))
                    .reduce(f64::max)
                    .map(|top| self.metres_of(top))
            })
            .filter(|top| *top <= z + 1e-9)
            .reduce(f64::max);
        below.or_else(|| {
            self.state()
                .levels
                .highest_first()
                .into_iter()
                .map(|level| self.metres_of(level.elevation))
                .filter(|elevation| *elevation <= z + 1e-9)
                .reduce(f64::max)
        })
    }

    /// The number a mark shows now, from its reading, or `None` when its source is gone.
    #[must_use]
    pub fn height_words(&self, point: curva_kernel::Point, options: MarkOptions) -> Option<String> {
        let reading = self.height_reading(point, options.plan)?;
        let shown = if options.absolute {
            reading
        } else {
            reading - self.zero_metres(options.zero)
        };
        Some(words(shown, options.decimals))
    }

    /// The text of a new mark at `point`, in the work plane, for the command to add with
    /// [`user_text`]. `None` when the point reads nothing.
    #[must_use]
    pub fn height_mark_text(
        &self,
        point: curva_kernel::Point,
        options: MarkOptions,
        height: f64,
    ) -> Option<crate::annotation::Text> {
        let content = self.height_words(point, options)?;
        let [x, y] = self.work_plane();
        let (dx, dy) = number_offset(height);
        Some(crate::annotation::Text {
            content,
            origin: in_plane(point, [x, y], dx, dy),
            x,
            y,
            height,
            font: None,
            align: crate::annotation::TextAlign::Left,
            style: self.current_annotation_style(),
        })
    }

    /// Brings each mark's number up to date with its source, keeping the last number, with the
    /// gone flag set, when the source is gone. Only marks whose number changed are written.
    pub(crate) fn refresh_height_marks(&mut self) {
        let updates: Vec<(usize, String, bool)> = self
            .state()
            .objects
            .iter()
            .enumerate()
            .filter_map(|(index, object)| {
                let (point, options) = read(&object.user_text)?;
                let shown = self.height_words(point, options);
                let gone = shown.is_none();
                let words = shown.or_else(|| match &object.shape {
                    crate::Shape::Annotation(crate::annotation::Annotation::Text(t)) => {
                        Some(t.content.clone())
                    }
                    _ => None,
                })?;
                Some((index, words, gone))
            })
            .collect();
        for (index, words, gone) in updates {
            let object = std::sync::Arc::make_mut(&mut self.state.objects[index]);
            if let crate::Shape::Annotation(crate::annotation::Annotation::Text(text)) =
                &mut object.shape
            {
                text.content = words;
            }
            if gone {
                object
                    .user_text
                    .insert(HEIGHT_GONE_KEY.to_owned(), "1".to_owned());
            } else {
                object.user_text.remove(HEIGHT_GONE_KEY);
            }
        }
    }
}

#[cfg(test)]
mod mark_tests {
    use super::{HEIGHT_GONE_KEY, MarkOptions, read, user_text};
    use crate::Document;
    use crate::Shape;
    use crate::annotation::{Annotation, Text};

    fn options(plan: bool) -> MarkOptions {
        MarkOptions {
            plan,
            absolute: false,
            decimals: 2,
            filled: true,
            zero: None,
        }
    }

    #[test]
    fn a_section_mark_reads_its_point_and_a_plan_mark_its_level_below() {
        let mut doc = Document::default();
        // A millimetre model with a ground floor at 0 and a first floor at 3000 mm.
        doc.add_level("Ground", 0.0);
        doc.add_level("First", 3000.0);
        // A section mark at 3450 mm reads +3.45 m above ground.
        let section = [0.0, 0.0, 3450.0];
        assert_eq!(
            doc.height_words(section, options(false)).as_deref(),
            Some("+3.45")
        );
        // A plan mark at 3450 mm reads the first floor below it: +3.00 above ground.
        assert_eq!(
            doc.height_words([0.0, 0.0, 3450.0], options(true))
                .as_deref(),
            Some("+3.00")
        );
        // Below the first floor, the plan mark reads the ground floor: ±0.00.
        assert_eq!(
            doc.height_words([0.0, 0.0, 1000.0], options(true))
                .as_deref(),
            Some("±0.00")
        );
    }

    #[test]
    fn a_mark_keeps_its_point_and_options_in_user_text() {
        let point = [1.0, 2.0, 3.45];
        let pairs = user_text(point, options(true));
        let text: std::collections::BTreeMap<String, String> = pairs.into_iter().collect();
        assert_eq!(read(&text), Some((point, options(true))));
    }

    #[test]
    fn a_mark_whose_source_is_gone_keeps_its_last_number_and_says_so() {
        let mut doc = Document::default();
        let text = Text {
            content: "+3.45".to_owned(),
            origin: [0.0, 0.0, 3450.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 250.0,
            font: None,
            align: crate::annotation::TextAlign::Left,
            style: doc.current_annotation_style(),
        };
        let id = doc.add_annotation(Annotation::Text(text));
        // A plan mark with no slab and no level under it: no floor, so it is gone.
        doc.add_user_text(id, &user_text([0.0, 0.0, 1000.0], options(true)));
        doc.refresh_height_marks();
        let object = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .expect("the mark");
        assert!(object.user_text.contains_key(HEIGHT_GONE_KEY));
        match &object.shape {
            Shape::Annotation(Annotation::Text(t)) => assert_eq!(t.content, "+3.45"),
            other => panic!("not a text: {other:?}"),
        }
    }
}

#[cfg(test)]
mod basement_tests {
    use super::{MINUS, MarkOptions};
    use crate::Document;

    fn section(zero: Option<u64>) -> MarkOptions {
        MarkOptions {
            plan: false,
            absolute: false,
            decimals: 2,
            filled: false,
            zero,
        }
    }

    #[test]
    fn with_a_basement_the_ground_floor_reads_zero_and_the_basement_minus_2_70() {
        let mut doc = Document::default();
        // A millimetre model: a basement at -2700 mm and the ground floor at 0.
        doc.add_level("Basement", -2700.0);
        doc.add_level("Ground", 0.0);
        assert_eq!(
            doc.height_words([0.0, 0.0, 0.0], section(None)).as_deref(),
            Some("±0.00")
        );
        assert_eq!(
            doc.height_words([0.0, 0.0, -2700.0], section(None))
                .as_deref(),
            Some(format!("{MINUS}2.70").as_str())
        );
    }

    #[test]
    fn a_chosen_zero_level_reads_zero_and_the_ground_floor_reads_above_it() {
        let mut doc = Document::default();
        let basement = doc.add_level("Basement", -2700.0).expect("a level");
        doc.add_level("Ground", 0.0);
        assert_eq!(
            doc.height_words([0.0, 0.0, -2700.0], section(Some(basement)))
                .as_deref(),
            Some("±0.00")
        );
        assert_eq!(
            doc.height_words([0.0, 0.0, 0.0], section(Some(basement)))
                .as_deref(),
            Some("+2.70")
        );
    }

    #[test]
    fn without_a_level_at_zero_the_lowest_level_at_or_above_zero_is_zero() {
        let mut doc = Document::default();
        doc.add_level("Basement", -2700.0);
        doc.add_level("First", 3000.0);
        assert_eq!(doc.ground_metres(), 3.0);
    }
}

/// The symbol's size as a share of the mark's text height: its width and height both.
const SYMBOL_SHARE: f64 = 0.6;
/// The gap between the symbol's base and the number, as a share of the text height.
const GAP_SHARE: f64 = 0.25;

/// The symbol's size, from the text's height.
#[must_use]
pub fn symbol_size(height: f64) -> f64 {
    height * SYMBOL_SHARE
}

/// Where the number's origin sits from the mark's point, in the work plane: left of the symbol by
/// half its size, and above its base by a gap, so the number is clear of the triangle.
#[must_use]
pub fn number_offset(height: f64) -> (f64, f64) {
    (
        -symbol_size(height) / 2.0,
        symbol_size(height) + height * GAP_SHARE,
    )
}

/// The point `u` along the plane's first axis and `v` along its second, from `point`.
fn in_plane(
    point: curva_kernel::Point,
    axes: [curva_kernel::Point; 2],
    u: f64,
    v: f64,
) -> curva_kernel::Point {
    std::array::from_fn(|i| point[i] + axes[0][i] * u + axes[1][i] * v)
}

/// Adds a height mark's symbol to what its text draws: a triangle with its tip on the mark's point
/// and its base above it, filled for a finished floor and open for a raw one. The symbol is worked
/// out each time it is drawn, from the text's height, so nothing is stored for it and it keeps its
/// size with the text. The number sits above the base, clear of the triangle. `drawing` is returned
/// unchanged for an annotation that is not a mark.
#[must_use]
pub fn with_symbol(
    drawing: crate::shape::AnnotationDrawing,
    annotation: &crate::annotation::Annotation,
    user_text: &std::collections::BTreeMap<String, String>,
) -> crate::shape::AnnotationDrawing {
    let crate::annotation::Annotation::Text(text) = annotation else {
        return drawing;
    };
    let Some((point, options)) = read(user_text) else {
        return drawing;
    };
    let size = symbol_size(text.height);
    let axes = [text.x, text.y];
    let points: Vec<curva_kernel::Point> = triangle([0.0, 0.0], size, size)[..3]
        .iter()
        .map(|p| in_plane(point, axes, p[0], p[1]))
        .collect();
    let Ok(curve) = curva_kernel::Curve::polyline(points, true) else {
        return drawing;
    };
    let mut drawing = drawing;
    if options.filled {
        drawing.fills.push(vec![curve.clone()]);
    }
    drawing.lines.push(curve);
    drawing
}

#[cfg(test)]
mod symbol_drawing_tests {
    use super::{MarkOptions, model_length, user_text, with_symbol};
    use crate::Document;
    use crate::annotation::Annotation;

    /// The mark at 1:`denominator` on a millimetre model: a 3.5 mm text, 3.45 m up.
    fn check(denominator: f64, filled: bool) {
        let mut doc = Document::default();
        let height = model_length(3.5, denominator, 1.0);
        let size = height * 0.6;
        let point = [1000.0, 2000.0, 3450.0];
        let options = MarkOptions {
            plan: false,
            absolute: false,
            decimals: 2,
            filled,
            zero: None,
        };
        let text = doc
            .height_mark_text(point, options, height)
            .expect("a mark");
        // The number: left of the symbol's centre by half its size, above its base by a gap.
        let number = [1000.0 - size / 2.0, 2000.0 + size + height * 0.25, 3450.0];
        for i in 0..3 {
            assert!((text.origin[i] - number[i]).abs() < 1e-6, "number axis {i}");
        }
        let text_map = user_text(point, options).into_iter().collect();
        let drawing = with_symbol(
            Default::default(),
            &Annotation::Text(text.clone()),
            &text_map,
        );
        let triangle = drawing.lines.last().expect("the symbol");
        let corners = triangle.control_points().expect("a triangle");
        // The tip is on the point; the base is `size` above it, `size` wide.
        let expected = [
            point,
            [1000.0 - size / 2.0, 2000.0 + size, 3450.0],
            [1000.0 + size / 2.0, 2000.0 + size, 3450.0],
        ];
        for (corner, want) in corners.iter().zip(expected) {
            for i in 0..3 {
                assert!((corner[i] - want[i]).abs() < 1e-6, "corner axis {i}");
            }
        }
        // The number is above the base, so it clears the triangle.
        assert!(text.origin[1] > 2000.0 + size);
        assert_eq!(drawing.fills.len(), usize::from(filled));
    }

    #[test]
    fn at_1_50_the_tip_base_and_number_are_placed_and_a_finished_floor_fills() {
        check(50.0, true);
    }

    #[test]
    fn at_1_100_the_tip_base_and_number_are_placed_and_a_raw_floor_is_open() {
        check(100.0, false);
    }
}
