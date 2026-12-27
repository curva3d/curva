//! Level marks: a point's height above the model's zero, read from the point itself, so the mark
//! follows when the object the point is tied to moves.

#[allow(clippy::wildcard_imports)]
use super::*;
use crate::Unit;
use crate::units::rounded_text;

/// The length of a level mark's shelf, in arrow sizes from its base.
const SHELF: f64 = 6.0;

/// A level mark: a triangle whose tip is on a point, a shelf beside it, and its height written
/// above the shelf. The height is the point's Z in the model's unit, measured from the project
/// zero, so it is always the model's own number.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelMark {
    /// The point marked. When it is tied to an object, it moves with the object.
    pub point: Point,
    /// The direction the shelf and the text run along, of length 1.
    pub x: Point,
    /// The direction up from the point to the shelf, of length 1.
    pub y: Point,
    /// The annotation style it takes its looks from, by id.
    #[serde(default)]
    pub style: u64,
}

/// The decimal places a level shows: the mark style's own decimals when it sets them (its linear
/// resolution); otherwise none in millimetres and three in metres (as Rhino's levels), and the
/// style's linear resolution in feet and inches.
#[must_use]
pub fn level_places(unit: Unit, style: &AnnotationStyle) -> usize {
    match (style.linear_resolution, unit) {
        (Some(places), _) => places.into(),
        (None, Unit::Millimetres) => 0,
        (None, Unit::Metres) => 3,
        (None, Unit::Feet | Unit::Inches) => style.linear_resolution(),
    }
}

/// A height as a level shows it: rounded by `units::rounded_text`, with `+` above zero and `-`
/// below it. A height that rounds to zero shows `±` with its zero, as `±0` in millimetres and
/// `±0.000` in metres.
///
/// Hand-worked example: 3000 mm to no places is `3000`, so `+3000`; 3.0 m to three places is
/// `3.000`, so `+3.000`; -0.25 m to three places is `-0.250`, which keeps its `-`; 0 m to three
/// places is `0.000`, so `±0.000`; 0.4 mm to no places is `0`, so `±0`.
#[must_use]
pub fn level_text(height: f64, places: usize) -> String {
    let shown = rounded_text(height, places);
    let has_digit = shown.chars().any(|c| c.is_ascii_digit() && c != '0');
    if !has_digit {
        format!("±{}", shown.trim_start_matches('-'))
    } else if shown.starts_with('-') {
        shown
    } else {
        format!("+{shown}")
    }
}

/// The user-text key a level mark's record is kept under, on its point in a `.3dm` file.
pub const LEVEL_RECORD_KEY: &str = "curva.levelmark";

impl LevelMark {
    /// Its record for a `.3dm` file: its shelf and up directions, as six numbers.
    #[must_use]
    pub fn record_text(&self) -> String {
        let [x, y] = [self.x, self.y];
        format!(
            "{:?} {:?} {:?} {:?} {:?} {:?}",
            x[0], x[1], x[2], y[0], y[1], y[2]
        )
    }

    /// The mark a record makes on `point`, in `style`; `None` when the record is not six numbers.
    #[must_use]
    pub fn from_record(point: Point, text: &str, style: u64) -> Option<Self> {
        let numbers: Vec<f64> = text
            .split_whitespace()
            .map(|s| s.parse::<f64>())
            .collect::<Result<_, _>>()
            .ok()?;
        let [x0, x1, x2, y0, y1, y2] = numbers[..] else {
            return None;
        };
        Some(Self {
            point,
            x: [x0, x1, x2],
            y: [y0, y1, y2],
            style,
        })
    }

    /// The height it reads, in the model's unit, from the project zero.
    #[must_use]
    pub fn height(&self) -> f64 {
        self.point[2]
    }

    pub(super) fn transformed(
        &self,
        point: &dyn Fn(Point) -> Point,
        direction: &dyn Fn(Point) -> Point,
    ) -> Self {
        Self {
            point: point(self.point),
            x: direction(self.x),
            y: direction(self.y),
            ..self.clone()
        }
    }

    /// Its triangle, shelf and text, with sizes from `style` scaled by `scale`. The text is
    /// `shown`, and sits on the shelf's start, reading along it.
    #[must_use]
    pub fn parts(&self, style: &AnnotationStyle, scale: f64, shown: String) -> DimensionParts {
        let size = style.arrow_size() * scale;
        let shoulder = plus(self.point, self.y, size);
        let left = plus(shoulder, self.x, -size / 2.0);
        let right = plus(shoulder, self.x, size / 2.0);
        let shelf_end = plus(left, self.x, SHELF * size);
        DimensionParts {
            lines: vec![(left, shelf_end)],
            arrows: vec![[self.point, left, right]],
            text: Text {
                content: shown,
                origin: plus(left, self.y, style.text_gap() * scale),
                x: self.x,
                y: self.y,
                height: style.text_height * scale,
                font: style.font.clone(),
                align: TextAlign::Left,
                style: self.style,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_reads_its_height_with_a_sign_and_the_units_places() {
        // 3000 mm in a millimetre model: 0 places, so "3000", with "+" = "+3000".
        assert_eq!(
            level_text(3000.0, level_places(Unit::Millimetres, &standard(false))),
            "+3000"
        );
        // 3.0 m in a metre model: 3 places, so "3.000", with "+" = "+3.000".
        assert_eq!(
            level_text(3.0, level_places(Unit::Metres, &standard(false))),
            "+3.000"
        );
        // -0.25 m: rounds to -0.250 (a tie would go away from zero), keeps its "-".
        assert_eq!(level_text(-0.25, 3), "-0.250");
        // Exactly zero, or rounding to zero, shows the sign of zero: plus or minus.
        assert_eq!(level_text(0.0, 3), "±0.000");
        assert_eq!(level_text(0.4, 0), "±0");
    }

    #[test]
    fn a_level_height_is_the_points_z() {
        let mark = LevelMark {
            point: [4.0, 5.0, 3.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
        };
        assert!((mark.height() - 3.0).abs() < 1e-12);
    }

    /// The level's drawn text in a document of `unit`, for a point at height `z`.
    fn shown_in(unit: Unit, z: f64) -> String {
        let mut doc = crate::Document::default();
        doc.set_unit(unit, false);
        let mark = Annotation::Level(LevelMark {
            point: [0.0, 0.0, z],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
        });
        crate::shape::annotation_parts(&mark, doc.state(), None)
            .expect("a level has parts")
            .text
            .content
    }

    #[test]
    fn a_level_mark_in_a_document_shows_the_point_height_in_its_unit() {
        // A point at 3000 in a millimetre model reads +3000; at 3.0 in a metre model, +3.000.
        assert_eq!(shown_in(Unit::Millimetres, 3000.0), "+3000");
        assert_eq!(shown_in(Unit::Metres, 3.0), "+3.000");
        assert_eq!(shown_in(Unit::Metres, -0.25), "-0.250");
    }

    /// A level whose style sets no decimals shows the places it always showed: none in
    /// millimetres, three in metres, and the style's linear resolution in feet.
    #[test]
    fn a_level_whose_style_sets_no_decimals_keeps_the_old_places() {
        let plain = standard(false);
        assert_eq!(plain.linear_resolution, None);
        assert_eq!(level_places(Unit::Millimetres, &plain), 0);
        assert_eq!(level_places(Unit::Metres, &plain), 3);
        assert_eq!(level_places(Unit::Feet, &plain), plain.linear_resolution());
    }

    /// A mark style that sets four decimals shows four in millimetres.
    #[test]
    fn a_mark_style_with_four_decimals_shows_four_in_millimetres() {
        let mut style = standard(false);
        style.linear_resolution = Some(4);
        assert_eq!(
            level_text(3000.0, level_places(Unit::Millimetres, &style)),
            "+3000.0000"
        );
    }

    fn standard(imperial: bool) -> AnnotationStyle {
        standard_styles(imperial).remove(1)
    }

    /// A mark style with four decimals is saved with the document, and its level shows four after
    /// the document is opened again (as a dimension style is saved).
    #[test]
    fn a_mark_style_with_four_decimals_shows_four_after_a_save_and_reopen() {
        let mut doc = Document::default();
        let mut style = doc.annotation_style(doc.current_annotation_style());
        style.linear_resolution = Some(4);
        let id = doc.add_annotation_style(style);
        doc.set_current_annotation_style(id);
        doc.add_annotation(Annotation::Level(LevelMark {
            point: [1.0, 2.0, 3000.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: id,
        }));
        let folder = std::env::temp_dir().join(format!("curva-mark-style-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("marks.curva");
        doc.save(&file).unwrap();
        let back = Document::open(&file).unwrap();
        std::fs::remove_dir_all(&folder).ok();
        let style = back.annotation_style(id);
        assert_eq!(style.linear_resolution, Some(4));
        let places = level_places(back.state().unit, &style);
        assert_eq!(level_text(3000.0, places), "+3000.0000");
    }
}
