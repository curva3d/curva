//! Linear dimensions: horizontal, vertical, aligned and rotated.

#[allow(clippy::wildcard_imports)]
use super::*;

/// Which way a linear dimension measures.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum DimensionKind {
    /// Along the construction plane's X (Rhino's Dim, Horizontal).
    Horizontal,
    /// Along the construction plane's Y (Rhino's Dim, Vertical).
    Vertical,
    /// Parallel to the two points (DimAligned).
    Aligned,
    /// At an angle, in radians from the construction plane's X (DimRotated).
    Rotated(f64),
}

/// A linear dimension: the distance between two points, drawn with extension lines, a dimension
/// line with arrowheads, and its value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dimension {
    /// Which way it measures.
    pub kind: DimensionKind,
    /// The first point measured.
    pub first: Point,
    /// The second point measured.
    pub second: Point,
    /// A point the dimension line passes through.
    pub line: Point,
    /// The plane it lies on: its X and Y directions, of length 1.
    pub x: Point,
    /// The plane's Y direction.
    pub y: Point,
    /// The annotation style it takes its looks from, by id.
    #[serde(default)]
    pub style: u64,
    /// Typed text in place of the value; `<>` in it stands for the value, as in Rhino.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Where the value's text is moved to, from where it is measured: along the plane's X and Y,
    /// so it follows the dimension when the dimension moves. Missing means it sits where it is
    /// measured; more than twice its height away, a leader joins it to the dimension line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_offset: Option<[f64; 2]>,
}

/// The two arrowheads of a dimension from `ends[0]` to `ends[1]`, pointing outwards, each a triangle
/// `arrow` long on the plane with the normal `normal`.
fn arrowheads(ends: [Point; 2], toward: Point, normal: Point, arrow: f64) -> Vec<[Point; 3]> {
    let width = arrow / 3.0;
    let head = |tip: Point, back: Point| {
        let base = plus(tip, back, arrow);
        [
            tip,
            plus(base, normal, width / 2.0),
            plus(base, normal, -width / 2.0),
        ]
    };
    let [a, b] = ends;
    vec![head(a, toward), head(b, toward.map(|v| -v))]
}

impl Dimension {
    /// The direction it measures along, of length 1, on its plane.
    #[must_use]
    pub fn direction(&self) -> Point {
        let (x, y) = (self.x, self.y);
        match self.kind {
            DimensionKind::Horizontal => x,
            DimensionKind::Vertical => y,
            DimensionKind::Rotated(angle) => {
                let (s, c) = angle.sin_cos();
                std::array::from_fn(|i| x[i] * c + y[i] * s)
            }
            DimensionKind::Aligned => {
                let d: Point = std::array::from_fn(|i| self.second[i] - self.first[i]);
                // Along the plane only.
                let on: Point = std::array::from_fn(|i| x[i] * dot(d, x) + y[i] * dot(d, y));
                let length = dot(on, on).sqrt();
                if length < 1e-12 {
                    x
                } else {
                    on.map(|v| v / length)
                }
            }
        }
    }

    /// The distance it measures.
    #[must_use]
    pub fn value(&self) -> f64 {
        let d: Point = std::array::from_fn(|i| self.second[i] - self.first[i]);
        dot(d, self.direction()).abs()
    }

    /// Its lines, arrowheads and value text, with sizes from `style` scaled by `scale` (from the
    /// style's unit to where it is drawn), and `shown` as its text.
    #[must_use]
    pub fn parts(&self, style: &AnnotationStyle, scale: f64, shown: String) -> DimensionParts {
        let along = self.direction();
        // Across the dimension, on the plane, pointing to where the dimension line lies.
        let normal: Point = {
            let n = [
                self.x[1] * self.y[2] - self.x[2] * self.y[1],
                self.x[2] * self.y[0] - self.x[0] * self.y[2],
                self.x[0] * self.y[1] - self.x[1] * self.y[0],
            ];
            [
                n[1] * along[2] - n[2] * along[1],
                n[2] * along[0] - n[0] * along[2],
                n[0] * along[1] - n[1] * along[0],
            ]
        };
        let line_offset = dot(
            std::array::from_fn(|i| self.line[i] - self.first[i]),
            normal,
        );
        let side = if line_offset >= 0.0 { 1.0 } else { -1.0 };
        // Where each measured point meets the dimension line.
        let foot = |p: Point| {
            let offset = dot(std::array::from_fn(|i| self.line[i] - p[i]), normal);
            plus(p, normal, offset)
        };
        let (a, b) = (foot(self.first), foot(self.second));
        let gap = style.extension_offset() * scale;
        let beyond = style.extension_extension() * scale;
        let mut lines = Vec::new();
        for (p, f) in [(self.first, a), (self.second, b)] {
            let reach = dot(std::array::from_fn(|i| f[i] - p[i]), normal) * side;
            if reach > gap {
                lines.push((plus(p, normal, gap * side), plus(f, normal, beyond * side)));
            }
        }
        lines.push((a, b));
        // Arrowheads pointing outwards to the extension lines, from a to b.
        let arrow = style.arrow_size() * scale;
        let toward: Point = {
            let d: Point = std::array::from_fn(|i| b[i] - a[i]);
            let length = dot(d, d).sqrt().max(1e-12);
            d.map(|v| v / length)
        };
        let arrows = arrowheads([a, b], toward, normal, arrow);
        // The value, centred on the dimension line, a text gap above it.
        let height = style.text_height * scale;
        let (reads, up) = self.reading(toward, normal, side);
        let (origin, leader) = self.value_origin(style, scale, &shown, [a, b], up, toward);
        lines.extend(leader);
        let text = Text {
            content: shown,
            origin,
            x: reads,
            y: up,
            height,
            font: style.font.clone(),
            align: TextAlign::Centre,
            style: self.style,
        };
        DimensionParts {
            lines,
            arrows,
            text,
        }
    }

    /// Where the value's text starts, and the leader that joins it to the dimension line. Text
    /// wider than the space between the extension lines sits past the end at `b`, with its leader
    /// from that end, unless it was moved by hand; moved text leads back to the line's middle once
    /// it is more than twice its height away. Otherwise it is centred a text gap above the middle.
    fn value_origin(
        &self,
        style: &AnnotationStyle,
        scale: f64,
        shown: &str,
        ends: [Point; 2],
        up: Point,
        toward: Point,
    ) -> (Point, Option<(Point, Point)>) {
        let [a, b] = ends;
        let height = style.text_height * scale;
        let gap = style.text_gap() * scale;
        let middle: Point = std::array::from_fn(|i| (a[i] + b[i]) / 2.0);
        let width = text_width_estimate(shown, height);
        let span = dot(sub(b, a), sub(b, a)).sqrt();
        let outside = self.text_offset.is_none() && width > span;
        let base = if outside {
            plus(plus(b, toward, width / 2.0 + gap), up, gap)
        } else {
            plus(middle, up, gap)
        };
        let origin = match self.text_offset {
            Some([u, v]) => std::array::from_fn(|i| base[i] + self.x[i] * u + self.y[i] * v),
            None => base,
        };
        let away: Point = std::array::from_fn(|i| origin[i] - base[i]);
        let leader = if outside {
            Some((b, origin))
        } else if self.text_offset.is_some() && dot(away, away).sqrt() > 2.0 * height {
            Some((middle, origin))
        } else {
            None
        };
        (origin, leader)
    }

    /// The directions the value reads in and rises in, on the plane: left to right and upwards.
    fn reading(&self, along: Point, normal: Point, side: f64) -> (Point, Point) {
        let (mut reads, mut up) = (along, normal.map(|v| v * side));
        if dot(reads, self.x) < -1e-9
            || (dot(reads, self.x).abs() < 1e-9 && dot(reads, self.y) < 0.0)
        {
            reads = reads.map(|v| -v);
        }
        if dot(up, self.y) < -1e-9 || (dot(up, self.y).abs() < 1e-9 && dot(up, self.x) > 0.0) {
            up = up.map(|v| -v);
        }
        (reads, up)
    }

    /// The dimension moved by `by`.
    #[must_use]
    pub fn translated(&self, by: Point) -> Self {
        Self {
            first: plus(self.first, by, 1.0),
            second: plus(self.second, by, 1.0),
            line: plus(self.line, by, 1.0),
            ..self.clone()
        }
    }

    /// The dimension turned, mirrored or resized.
    #[must_use]
    pub fn mapped(&self, change: &Similarity) -> Self {
        let origin = change.point([0.0; 3]);
        let direction = |d: Point| {
            let tip = change.point(d);
            let v: Point = std::array::from_fn(|i| tip[i] - origin[i]);
            let length = dot(v, v).sqrt().max(1e-12);
            v.map(|c| c / length)
        };
        Self {
            first: change.point(self.first),
            second: change.point(self.second),
            line: change.point(self.line),
            x: direction(self.x),
            y: direction(self.y),
            ..self.clone()
        }
    }

    /// The dimension placed by an affine placement, as inside a block.
    #[must_use]
    pub fn placed(&self, m: &[[f64; 4]; 4]) -> Self {
        let point = |p: Point| -> Point {
            std::array::from_fn(|k| p[0] * m[0][k] + p[1] * m[1][k] + p[2] * m[2][k] + m[3][k])
        };
        let direction = |d: Point| -> Point {
            let v: Point =
                std::array::from_fn(|k| d[0] * m[0][k] + d[1] * m[1][k] + d[2] * m[2][k]);
            let length = dot(v, v).sqrt().max(1e-12);
            v.map(|c| c / length)
        };
        Self {
            first: point(self.first),
            second: point(self.second),
            line: point(self.line),
            x: direction(self.x),
            y: direction(self.y),
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dimension of 10 mm, its dimension line 5 mm below the points, in a millimetre model at ISO
    /// 2.5 (text height 2.5, so the space between extension lines is 10 mm and the text gap 0.75).
    fn ten_mm() -> Dimension {
        Dimension {
            kind: DimensionKind::Aligned,
            first: [0.0, 0.0, 0.0],
            second: [10.0, 0.0, 0.0],
            line: [0.0, -5.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: None,
            text_offset: None,
        }
    }

    #[test]
    fn a_short_value_stays_between_the_extension_lines() {
        // "3000": 4 characters * 0.6 * 2.5 = 6 mm, under the 10 mm between the extension lines.
        let style = standard_styles(false).remove(1);
        let parts = ten_mm().parts(&style, 1.0, "3000".to_owned());
        // Two extension lines and the dimension line: no leader.
        assert_eq!(parts.lines.len(), 3);
        // Centred on the dimension line's middle, x = 5.
        assert!((parts.text.origin[0] - 5.0).abs() < 1e-9);
    }

    #[test]
    fn a_long_value_goes_outside_with_a_leader() {
        // 20 characters * 0.6 * 2.5 = 30 mm, over the 10 mm between the extension lines.
        let style = standard_styles(false).remove(1);
        let parts = ten_mm().parts(&style, 1.0, "12345678901234567890".to_owned());
        // Two extension lines, the dimension line and the leader from its end.
        assert_eq!(parts.lines.len(), 4);
        // Its centre is 30 / 2 + 0.75 = 15.75 mm past the end at x = 10, so at x = 25.75.
        assert!((parts.text.origin[0] - 25.75).abs() < 1e-9);
        let (from, to) = parts.lines[3];
        assert!((from[0] - 10.0).abs() < 1e-9 && (to[0] - parts.text.origin[0]).abs() < 1e-9);
    }
}
