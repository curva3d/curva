//! Slope marks: an arrow pointing down the slope of a line or a face, drawn in plan, with the slope
//! written beside it. The slope is read when the mark is placed, from the line or the face under
//! it, and kept as the downhill direction.

#[allow(clippy::wildcard_imports)]
use super::*;
use crate::Shape;
use crate::tie::{Place, Tie, face_of_tie};
use crate::units::rounded_text;
use curva_kernel::Curve;

/// How a slope mark writes its slope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlopeUnit {
    /// Rise over run as a percentage: 10 % for 1 in 10. The default.
    #[default]
    Percent,
    /// The angle from the horizontal: 5.711° for 1 in 10.
    Degrees,
    /// The ratio of run to rise, as `1:10` for 1 in 10.
    Ratio,
}

/// A slope mark: an arrow on a point, pointing down the slope in plan, with its slope written
/// beside the arrow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlopeMark {
    /// The point the arrow starts from. When it is tied to a line, it moves with the line.
    pub point: Point,
    /// The downhill direction, of length 1, in the model: its horizontal part is the arrow's
    /// direction in plan, its vertical part the fall.
    pub down: Point,
    /// How the slope is written.
    #[serde(default)]
    pub unit: SlopeUnit,
    /// The annotation style it takes its looks from, by id.
    #[serde(default)]
    pub style: u64,
}

/// The arrow's length in arrow sizes.
const SHAFT: f64 = 4.0;

/// The downhill direction of a line from `a` to `b`, of length 1: from the higher end to the lower.
/// `None` for a level line, which has no downhill.
#[must_use]
pub fn downhill_of_line(a: Point, b: Point) -> Option<Point> {
    let fall = sub(b, a);
    if fall[2].abs() < 1e-12 || dot(fall, fall).sqrt() < 1e-12 {
        return None;
    }
    // Going from the higher end to the lower: `a - b` when `b` is the higher.
    let downhill = if fall[2] > 0.0 { sub(a, b) } else { fall };
    Some(unit(downhill))
}

/// The downhill direction of a face with outward normal `normal`, of length 1: the fall of the
/// plane, `(0, 0, -1)` less its part along the normal. `None` for a level face.
#[must_use]
pub fn downhill_of_face(normal: Point) -> Option<Point> {
    let n = unit(normal);
    // The projection of straight down onto the plane: `e + n_z * n`, with `e` straight down.
    let g: Point = std::array::from_fn(|i| {
        let straight_down = if i == 2 { -1.0 } else { 0.0 };
        straight_down + n[2] * n[i]
    });
    let length = dot(g, g).sqrt();
    (length > 1e-9).then(|| g.map(|c| c / length))
}

/// The two ends of the straight piece of `curve` a place is on: a line, or the segment of a
/// polyline that the place names.
fn line_ends(curve: &Curve, place: Place) -> Option<(Point, Point)> {
    match curve {
        Curve::Line { start, end } => Some((*start, *end)),
        Curve::Polyline { points, .. } => {
            let segment = match place {
                Place::SegmentMid(i) => i,
                Place::Corner(i) if i + 1 < points.len() => i,
                Place::Corner(i) => i.checked_sub(1)?,
                _ => return None,
            };
            Some((*points.get(segment)?, *points.get(segment + 1)?))
        }
        _ => None,
    }
}

/// The downhill direction a slope mark reads from the part its tie names, on `shape` now: a face
/// of a solid (its tie's face, found by its pose or else by its part, with its place
/// `Place::Face`), or a straight line or a straight segment of a joined curve. `None` when the
/// part is level or is not there.
#[must_use]
pub fn downhill_on(shape: &Shape, tie: &Tie, at: Point) -> Option<Point> {
    match (shape, tie.part, tie.place) {
        (Shape::Body(body), _, Place::Face) => {
            let face = face_of_tie(body, tie)?;
            downhill_of_face(body.face_normal_near(face, at).ok()?)
        }
        (Shape::Curve(curve), part, place) if place != Place::Face => {
            let curve = match (curve, part) {
                (Curve::Compound { segments }, Some(i)) => segments.get(i)?,
                _ => curve,
            };
            let (a, b) = line_ends(curve, place)?;
            downhill_of_line(a, b)
        }
        _ => None,
    }
}

impl Document {
    /// A slope mark with its downhill read again from the part its tie names, as it is now. Other
    /// annotation, and a mark whose object is gone, come back as they were.
    #[must_use]
    pub fn reread_slope(&self, annotation: Annotation, tie: Option<Tie>) -> Annotation {
        let Annotation::Slope(mark) = annotation.clone() else {
            return annotation;
        };
        let Some(tie) = tie else {
            return annotation;
        };
        let Some(object) = self.state.object(tie.object) else {
            return annotation;
        };
        match downhill_on(&object.shape, &tie, mark.point) {
            Some(down) => Annotation::Slope(SlopeMark { down, ..mark }),
            None => annotation,
        }
    }
}

/// The rise over run of a downhill direction: its fall over its horizontal part. `None` for a
/// vertical direction, which has no horizontal run.
#[must_use]
pub fn rise_over_run(down: Point) -> Option<f64> {
    let run = down[0].hypot(down[1]);
    (run > 1e-12).then(|| down[2].abs() / run)
}

/// A slope as it is written: a percentage, an angle from the horizontal, or a ratio of run to
/// rise, from its rise over run. A flat slope reads `0 %`; a flat ratio, which has no finite run
/// over rise, reads `0 %` too, never infinity.
///
/// Hand-worked example: a line rising 1 m over 10 m has rise over run 1/10. As a percentage that is
/// 10 (shown `10 %`); as an angle, atan(0.1) = 5.7105931 degrees (shown `5.711°`); as a ratio,
/// run over rise is 10 (shown `1:10`).
#[must_use]
pub fn slope_text(rise_over_run: f64, unit: SlopeUnit) -> String {
    match unit {
        SlopeUnit::Percent => {
            let shown = rounded_text(rise_over_run * 100.0, 1);
            let trimmed = shown.strip_suffix(".0").unwrap_or(shown.as_str());
            format!("{trimmed} %")
        }
        SlopeUnit::Degrees => format!("{}°", rounded_text(rise_over_run.atan().to_degrees(), 3)),
        SlopeUnit::Ratio if rise_over_run > 1e-12 => {
            format!("1:{}", rounded_text(1.0 / rise_over_run, 0))
        }
        SlopeUnit::Ratio => "0 %".to_owned(),
    }
}

/// The user-text key a slope mark's record is kept under, on its point in a `.3dm` file.
pub const SLOPE_RECORD_KEY: &str = "curva.slopemark";

impl SlopeMark {
    /// Its record for a `.3dm` file: its downhill direction and unit, as text.
    #[must_use]
    pub fn record_text(&self) -> String {
        let [x, y, z] = self.down;
        let unit = match self.unit {
            SlopeUnit::Percent => "percent",
            SlopeUnit::Degrees => "degrees",
            SlopeUnit::Ratio => "ratio",
        };
        format!("{x:?} {y:?} {z:?} {unit}")
    }

    /// The mark a record makes on `point`, in `style`; `None` when the record is not a direction
    /// and a unit.
    #[must_use]
    pub fn from_record(point: Point, text: &str, style: u64) -> Option<Self> {
        let mut parts = text.split_whitespace();
        let mut number = || parts.next()?.parse::<f64>().ok();
        let down = [number()?, number()?, number()?];
        let unit = match parts.next()? {
            "percent" => SlopeUnit::Percent,
            "degrees" => SlopeUnit::Degrees,
            "ratio" => SlopeUnit::Ratio,
            _ => return None,
        };
        Some(Self {
            point,
            down,
            unit,
            style,
        })
    }

    /// The slope it reads, as rise over run; a vertical direction reads as level.
    #[must_use]
    pub fn slope(&self) -> f64 {
        rise_over_run(self.down).unwrap_or(0.0)
    }

    /// The text it shows, in its own unit.
    #[must_use]
    pub fn text(&self) -> String {
        slope_text(self.slope(), self.unit)
    }

    pub(super) fn transformed(
        &self,
        point: &dyn Fn(Point) -> Point,
        direction: &dyn Fn(Point) -> Point,
    ) -> Self {
        Self {
            point: point(self.point),
            down: direction(self.down),
            ..self.clone()
        }
    }

    /// Its arrow and text, with sizes from `style` scaled by `scale`. The arrow runs from its
    /// point down the slope in plan, its head at the end; the text reads flat, above the head.
    #[must_use]
    pub fn parts(&self, style: &AnnotationStyle, scale: f64, shown: String) -> DimensionParts {
        const FLAT: (Point, Point) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let size = style.arrow_size() * scale;
        let across = unit([self.down[0], self.down[1], 0.0]);
        let tip = plus(self.point, across, SHAFT * size);
        let base = plus(tip, across, -size);
        let side = [-across[1], across[0], 0.0];
        DimensionParts {
            lines: vec![(self.point, base)],
            arrows: vec![[
                tip,
                plus(base, side, size / 2.0),
                plus(base, side, -size / 2.0),
            ]],
            text: Text {
                content: shown,
                origin: plus(tip, FLAT.1, style.text_gap() * scale),
                x: FLAT.0,
                y: FLAT.1,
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

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_line_rising_one_metre_over_ten_reads_ten_percent() {
        // From (0,0,0) to (10,0,1), in metres: rise 1, run 10, so rise over run is 1/10.
        let down = downhill_of_line([0.0, 0.0, 0.0], [10.0, 0.0, 1.0]).unwrap();
        // The line rises to the east, so the arrow points west, down the slope.
        assert!(down[0] < 0.0 && close(down[1], 0.0));
        let slope = rise_over_run(down).unwrap();
        assert!(close(slope, 0.1));
        // 10 %, from 0.1 * 100 = 10 with one place, the ".0" taken off.
        assert_eq!(slope_text(slope, SlopeUnit::Percent), "10 %");
        // atan(0.1) = 5.7105931 degrees, to three places: 5.711.
        assert_eq!(slope_text(slope, SlopeUnit::Degrees), "5.711°");
        // Run over rise is 10: 1:10.
        assert_eq!(slope_text(slope, SlopeUnit::Ratio), "1:10");
    }

    #[test]
    fn a_level_line_has_no_downhill_and_a_face_leans_by_its_normal() {
        assert!(downhill_of_line([0.0, 0.0, 2.0], [5.0, 0.0, 2.0]).is_none());
        // A face whose normal leans up and to the east (1, 0, 1) is the plane z = c - x: it falls
        // to the east, so its downhill is east and down. Its slope is |n_h| / |n_z| = 1, 45 degrees.
        let normal = [1.0, 0.0, 1.0];
        let down = downhill_of_face(normal).unwrap();
        assert!(down[0] > 0.0 && close(down[1], 0.0) && down[2] < 0.0);
        assert!(close(rise_over_run(down).unwrap(), 1.0));
        // A flat face has none.
        assert!(downhill_of_face([0.0, 0.0, 1.0]).is_none());
    }
}
