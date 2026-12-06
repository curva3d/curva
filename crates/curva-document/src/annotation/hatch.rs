//! Hatches.

#[allow(clippy::wildcard_imports)]
use super::*;

/// A hatch (Rhino's Hatch, spec `annotation.md` §5): closed flat outlines filled with a pattern
/// or solid. Inside is even–odd, so an outline inside another is a hole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hatch {
    /// Its closed outlines, all in its plane.
    pub loops: Vec<curva_kernel::Curve>,
    /// The pattern's name (see [`crate::State::patterns`]).
    pub pattern: String,
    /// What the pattern's sizes are multiplied by.
    #[serde(default = "Hatch::usual_scale")]
    pub scale: f64,
    /// How far the pattern is turned from the plane's X, in radians.
    #[serde(default)]
    pub rotation: f64,
    /// Where the pattern starts.
    pub base: Point,
    /// The plane's X direction.
    pub x: Point,
    /// The plane's Y direction.
    pub y: Point,
}

impl Hatch {
    /// A pattern at its own size.
    #[must_use]
    pub fn usual_scale() -> f64 {
        1.0
    }

    pub(super) fn with_loops(
        &self,
        loops: Vec<curva_kernel::Curve>,
        point: &dyn Fn(Point) -> Point,
        direction: &dyn Fn(Point) -> Point,
    ) -> Self {
        Self {
            loops,
            base: point(self.base),
            x: direction(self.x),
            y: direction(self.y),
            ..self.clone()
        }
    }

    /// Its outlines as polygons in its plane's own coordinates, from its base point.
    #[must_use]
    pub fn rings(&self) -> Vec<Vec<[f64; 2]>> {
        self.outlines().into_iter().map(|(ring, _)| ring).collect()
    }

    /// Its outlines as polygons in its plane's own coordinates, each with the curve it is drawn
    /// from.
    fn outlines(&self) -> Vec<(Vec<[f64; 2]>, &curva_kernel::Curve)> {
        self.loops
            .iter()
            .filter_map(|c| Some((c.sample().ok()?, c)))
            .map(|(points, c)| (points.iter().map(|p| self.flat(*p)).collect(), c))
            .collect()
    }

    /// `p` in its plane's own coordinates, from its base point.
    fn flat(&self, p: Point) -> [f64; 2] {
        let d: Point = std::array::from_fn(|i| p[i] - self.base[i]);
        [dot(d, self.x), dot(d, self.y)]
    }

    /// The point of its plane at `p` in the plane's own coordinates.
    fn placed(&self, p: [f64; 2]) -> Point {
        std::array::from_fn(|i| self.base[i] + self.x[i] * p[0] + self.y[i] * p[1])
    }

    /// The pattern's line pieces in the model, or nothing for a solid fill. The pattern's sizes
    /// are millimetres; `per_millimetre` is how many of the space's units one millimetre is.
    #[must_use]
    pub fn pieces(
        &self,
        pattern: &crate::hatch::Pattern,
        per_millimetre: f64,
    ) -> Vec<(Point, Point)> {
        let outlines = self.outlines();
        let rings: Vec<Vec<[f64; 2]>> = outlines.iter().map(|(ring, _)| ring.clone()).collect();
        let exact = |ring: usize, at: [f64; 2], along: [f64; 2]| {
            outlines
                .get(ring)
                .filter(|(_, curve)| !is_straight(curve))
                .map_or(at, |(_, curve)| self.on_curve(curve, at, along))
        };
        let flat = crate::hatch::pattern_pieces_exact(
            pattern,
            &rings,
            (self.scale * per_millimetre, self.rotation),
            [0.0, 0.0],
            &exact,
        );
        flat.into_iter()
            .map(|(a, b)| (self.placed(a), self.placed(b)))
            .collect()
    }

    /// Where the line through `at` going `along` crosses `curve`, from `at` where it crosses the
    /// curve drawn as short straight lines. The pieces were clipped to that, so on a circle they
    /// ended up to 3e-4 of its radius short or long; Rhino 8 ends them on the curve itself
    /// (#477). Each step crosses the line with the curve's tangent at the point nearest.
    fn on_curve(&self, curve: &curva_kernel::Curve, at: [f64; 2], along: [f64; 2]) -> [f64; 2] {
        let mut p = at;
        for _ in 0..4 {
            let Ok(near) = curve.closest_point(self.placed(p)) else {
                return at;
            };
            let q = self.flat(near);
            let off = [p[0] - q[0], p[1] - q[1]];
            let gap = off[0].hypot(off[1]);
            let across = (off[0] * along[0] + off[1] * along[1]) / gap.max(f64::MIN_POSITIVE);
            if gap < 1e-12 || across.abs() < 1e-3 {
                break;
            }
            let s = -gap / across;
            p = [p[0] + along[0] * s, p[1] + along[1] * s];
        }
        // A step that strayed is not taken: the polygon's crossing is near enough.
        if (p[0] - at[0]).hypot(p[1] - at[1]) > 1e-2 * (1.0 + at[0].hypot(at[1])) {
            return at;
        }
        p
    }
}

/// Whether `curve` is drawn exactly by its points: lines and polylines, or a degree 1 curve.
fn is_straight(curve: &curva_kernel::Curve) -> bool {
    match curve {
        curva_kernel::Curve::Line { .. } | curva_kernel::Curve::Polyline { .. } => true,
        curva_kernel::Curve::Nurbs { degree, .. } => *degree == 1,
        curva_kernel::Curve::Compound { segments } => segments.iter().all(is_straight),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hatch::{Pattern, PatternLine};
    use curva_kernel::Curve;

    /// A rectangle held as a degree 1 NURBS curve, as Rhino 8 keeps a hatch's outlines.
    fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64) -> Curve {
        let points = vec![
            [x0, y0, 0.0],
            [x1, y0, 0.0],
            [x1, y1, 0.0],
            [x0, y1, 0.0],
            [x0, y0, 0.0],
        ];
        Curve::nurbs(1, vec![0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0], points, vec![]).unwrap()
    }

    /// One of Rhino 8's patterns, as its own files define it: angle in degrees, base point,
    /// offset along and across, dashes.
    fn rhino(name: &str) -> Pattern {
        let line = |angle: f64, origin: [f64; 2], spacing: f64, dashes: &[f64]| PatternLine {
            angle,
            origin,
            shift: 0.0,
            spacing,
            dashes: dashes.to_vec(),
        };
        let lines = match name {
            "Single" => vec![line(0.0, [0.0; 2], 1.0, &[])],
            "Grid" => vec![
                line(0.0, [0.0; 2], 0.25, &[]),
                line(90.0, [0.0; 2], 0.25, &[]),
            ],
            "HatchDash" => vec![
                line(0.0, [0.0; 2], 0.25, &[]),
                line(0.0, [0.0, 0.125], 0.25, &[0.125, -0.125]),
            ],
            "Plus" => vec![
                line(0.0, [-0.125, 0.0], 1.0, &[0.25, -0.75]),
                line(90.0, [0.0, -0.125], 1.0, &[0.25, -0.75, 0.25, -0.75]),
            ],
            _ => unreachable!(),
        };
        Pattern {
            name: name.to_owned(),
            description: String::new(),
            lines,
        }
    }

    /// How many pieces the hatch draws and how long they are together.
    fn drawn(
        loops: Vec<Curve>,
        pattern: &str,
        scale: f64,
        degrees: f64,
        base: Point,
    ) -> (usize, f64) {
        let hatch = Hatch {
            loops,
            pattern: pattern.to_owned(),
            scale,
            rotation: degrees.to_radians(),
            base,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        };
        let pieces = hatch.pieces(&rhino(pattern), 1.0);
        let length = pieces.iter().map(|(a, b)| curva_kernel::gap(*a, *b)).sum();
        (pieces.len(), length)
    }

    /// Rhino 8, 6 December 2026 (#477): a 20 by 10 rectangle with a 4 by 4 hole, hatched and
    /// exploded. A line along the outer edge draws nothing and one along the hole's edge stops
    /// at the hole; the corners are kept, not cut.
    #[test]
    fn rhinos_patterns_fill_a_rectangle_with_a_hole_as_rhino_8_does() {
        for (pattern, at, scale, degrees, base, want) in [
            ("Single", [0.0, 0.0], 1.0, 0.0, [0.0; 3], (14, 160.0)),
            ("Grid", [0.0, 45.0], 1.0, 0.0, [0.0; 3], (152, 1434.0)),
            ("Plus", [30.0, 135.0], 2.0, 30.0, [0.0; 3], (98, 46.229_591)),
            (
                "HatchDash",
                [60.0, 105.0],
                1.5,
                -15.0,
                [63.3, 106.7, 0.0],
                (1386, 735.949_656),
            ),
        ] {
            let [x, y] = at;
            let loops = vec![
                rectangle(x, y, x + 20.0, y + 10.0),
                rectangle(x + 6.0, y + 3.0, x + 10.0, y + 7.0),
            ];
            let (count, length) = drawn(loops, pattern, scale, degrees, base);
            assert_eq!(count, want.0, "{pattern}");
            assert!((length - want.1).abs() < 2e-4, "{pattern}: {length}");
        }
    }

    /// Rhino 8, 6 December 2026 (#477): Grid turned 10° in a circle of radius 8 with a hole of
    /// radius 3. The pieces end on the circles themselves, not on the short lines they are drawn
    /// with, which put them up to 1.2e-3 out.
    #[test]
    fn pieces_end_on_round_outlines_as_in_rhino_8() {
        let loops = vec![
            Curve::circle([0.0; 3], 8.0).unwrap(),
            Curve::circle([2.0, 1.0, 0.0], 3.0).unwrap(),
        ];
        let (count, length) = drawn(loops, "Grid", 1.0, 10.0, [0.0; 3]);
        assert_eq!(count, 174);
        assert!((length - 1_378.407_365).abs() < 2e-4, "{length}");
    }
}
