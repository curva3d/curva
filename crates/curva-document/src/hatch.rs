//! Hatch patterns (spec `annotation.md` §5): families of parallel, maybe dashed, lines in the
//! `.pat` form AutoCAD, Rhino and most CAD programs share, and the lines of a pattern clipped to
//! a region. No Rust crate reads `.pat` files (checked on 14 November 2026: crates.io and
//! acadrust, which reads DXF and DWG only), and solidcore has no pattern clipping, so both are
//! here; the region's inside is decided even–odd, as Rhino fills hatches.
//!
//! A `.pat` line family is `angle, x-origin, y-origin, delta-x, delta-y [, dash, ...]`: lines at
//! `angle` degrees through the origin, each next line shifted `delta-x` along and `delta-y`
//! across, dashes positive for pen down and negative for gaps (zero is a dot).

use serde::{Deserialize, Serialize};

/// One family of parallel lines in a pattern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatternLine {
    /// Their direction, in degrees from the plane's X.
    pub angle: f64,
    /// A point the first line passes through.
    pub origin: [f64; 2],
    /// How far each next line's dashes move along it.
    pub shift: f64,
    /// How far apart the lines are.
    pub spacing: f64,
    /// Dash lengths, pen down when positive, a gap when negative; solid lines when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dashes: Vec<f64>,
}

/// A named hatch pattern. Sizes are millimetres, so a pattern looks the same in any unit; a
/// hatch's scale multiplies them (spec `annotation.md` §5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    /// Its name, as listed.
    pub name: String,
    /// What it shows, from the `.pat` header.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Its line families; none for a solid fill.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<PatternLine>,
}

impl Pattern {
    /// Whether it fills solid rather than with lines.
    #[must_use]
    pub fn is_solid(&self) -> bool {
        self.lines.is_empty()
    }
}

/// The patterns every document starts with: Rhino's usual set, then ANSI31 to ANSI38. The ANSI
/// patterns are defined in inches in `acad.pat`; they are given here in millimetres.
const BUILT_IN: &str = "
*Solid, Solid fill
*Hatch1, Lines at 45 degrees
45, 0,0, 0,3
*Hatch2, Close lines at 45 degrees
45, 0,0, 0,1.5
*Hatch3, Crossed lines at 45 degrees
45, 0,0, 0,3
135, 0,0, 0,3
*Dash, Dashed lines at 45 degrees
45, 0,0, 1.5,3, 3,-1.5
*Grid, Square grid
0, 0,0, 0,5
90, 0,0, 0,5
*Grid60, Grid at 60 degrees
0, 0,0, 0,5
60, 0,0, 0,5
*Plus, Plus signs
0, -1,0, 5,5, 2,-8
90, 0,-1, 5,5, 2,-8
*Squares, Small squares
0, 0,0, 0,5, 2.5,-2.5
90, 0,0, 0,5, 2.5,-2.5
*ANSI31, ANSI iron, brick, stone masonry
45, 0,0, 0,3.175
*ANSI32, ANSI steel
45, 0,0, 0,9.525
45, 4.49013,0, 0,9.525
*ANSI33, ANSI bronze, brass, copper
45, 0,0, 0,6.35
45, 4.49013,0, 0,6.35, 3.175,-1.5875
*ANSI34, ANSI plastic, rubber
45, 0,0, 0,19.05
45, 4.49013,0, 0,19.05
45, 8.98026,0, 0,19.05
45, 13.47038,0, 0,19.05
*ANSI35, ANSI fire brick, refractory material
45, 0,0, 0,6.35
45, 4.49013,0, 0,6.35, 7.9375,-1.5875,0,-1.5875
*ANSI36, ANSI marble, slate, glass
45, 0,0, 5.55625,3.175, 7.9375,-1.5875,0,-1.5875
*ANSI37, ANSI lead, zinc, magnesium, sound/heat/electric insulation
45, 0,0, 0,3.175
135, 0,0, 0,3.175
*ANSI38, ANSI aluminum
45, 0,0, 0,3.175
135, 0,0, 6.35,3.175, 7.9375,-4.7625
";

/// The patterns a new document has.
#[must_use]
pub fn built_in_patterns() -> Vec<Pattern> {
    built_in_slice().to_vec()
}

/// The built-in patterns, parsed once: the text is fixed, and parsing it took most of a frame when
/// a table asked for the patterns on every row.
fn built_in_slice() -> &'static [Pattern] {
    static PATTERNS: std::sync::OnceLock<Vec<Pattern>> = std::sync::OnceLock::new();
    PATTERNS.get_or_init(|| parse_pat(BUILT_IN).unwrap_or_default())
}

/// The patterns in the text of a `.pat` file, in the file's own units. Comments start with `;`;
/// a pattern starts with `*name, description` and its line families follow, one to a line.
///
/// # Errors
///
/// A message naming the line that is not a number list, or a family before any name.
pub fn parse_pat(text: &str) -> Result<Vec<Pattern>, String> {
    let mut patterns: Vec<Pattern> = Vec::new();
    for (number, raw) in text.lines().enumerate() {
        let line = raw.split(';').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(header) = line.strip_prefix('*') {
            let (name, description) = header.split_once(',').unwrap_or((header, ""));
            patterns.push(Pattern {
                name: name.trim().to_owned(),
                description: description.trim().to_owned(),
                lines: Vec::new(),
            });
            continue;
        }
        let numbers: Result<Vec<f64>, _> =
            line.split(',').map(|n| n.trim().parse::<f64>()).collect();
        let numbers = match numbers {
            Ok(n) if n.len() >= 5 && n.iter().all(|v| v.is_finite()) => n,
            _ => return Err(format!("line {}: {raw}", number + 1)),
        };
        let Some(pattern) = patterns.last_mut() else {
            return Err(format!(
                "line {}: a line family before any pattern name",
                number + 1
            ));
        };
        pattern.lines.push(PatternLine {
            angle: numbers[0],
            origin: [numbers[1], numbers[2]],
            shift: numbers[3],
            spacing: numbers[4],
            dashes: numbers[5..].to_vec(),
        });
    }
    Ok(patterns)
}

/// The unit a `.pat` file's sizes are in, by AutoCAD's `;%UNITS=INCH` or `;%UNITS=MM` line;
/// `None` when it does not say.
#[must_use]
pub fn pat_units(text: &str) -> Option<crate::Unit> {
    text.lines().find_map(|line| {
        let value = line
            .trim()
            .strip_prefix(";%")?
            .trim()
            .strip_prefix("UNITS")?
            .trim()
            .strip_prefix('=')?
            .trim();
        match value.to_ascii_uppercase().as_str() {
            "INCH" | "INCHES" => Some(crate::Unit::Inches),
            "MM" | "MILLIMETERS" | "MILLIMETRES" => Some(crate::Unit::Millimetres),
            _ => None,
        }
    })
}

/// The patterns of a `.pat` file in millimetres, as Curva keeps them: sizes in inches when the
/// file says so (`;%UNITS=INCH`, as AutoCAD's `acad.pat`), otherwise taken as millimetres.
///
/// # Errors
///
/// As [`parse_pat`].
pub fn pat_file_patterns(text: &str) -> Result<Vec<Pattern>, String> {
    let factor = match pat_units(text) {
        Some(crate::Unit::Inches) => 25.4,
        _ => 1.0,
    };
    let mut patterns = parse_pat(text)?;
    for line in patterns.iter_mut().flat_map(|p| p.lines.iter_mut()) {
        line.origin = line.origin.map(|v| v * factor);
        line.shift *= factor;
        line.spacing *= factor;
        for dash in &mut line.dashes {
            *dash *= factor;
        }
    }
    Ok(patterns)
}

/// The most line pieces one hatch draws; a pattern far too fine for its region stops here
/// rather than freezing the program.
pub const MOST_PIECES: usize = 20_000;

/// Moves a place where a pattern line crosses a ring onto the true outline, given the ring's
/// index, the place and the line's direction.
pub type Exact<'a> = &'a dyn Fn(usize, [f64; 2], [f64; 2]) -> [f64; 2];

/// The pieces of a pattern's lines inside a region, in the region's plane coordinates. `rings`
/// are closed polygons (outer outline and holes alike; inside is even–odd), `scale` multiplies
/// the pattern's sizes, `rotation` (radians) turns it about `base`.
#[must_use]
pub fn pattern_pieces(
    pattern: &Pattern,
    rings: &[Vec<[f64; 2]>],
    scale: f64,
    rotation: f64,
    base: [f64; 2],
) -> Vec<([f64; 2], [f64; 2])> {
    pattern_pieces_exact(pattern, rings, (scale, rotation), base, &|_, at, _| at)
}

/// As [`pattern_pieces`], with `(scale, rotation)` together, and each place a line crosses a ring
/// handed to `exact`, to be moved onto the curve the ring was drawn from.
#[must_use]
// CUSTOM KERNEL OPERATION: hatch-patterns
pub fn pattern_pieces_exact(
    pattern: &Pattern,
    rings: &[Vec<[f64; 2]>],
    (scale, rotation): (f64, f64),
    base: [f64; 2],
    exact: Exact<'_>,
) -> Vec<([f64; 2], [f64; 2])> {
    let mut pieces = Vec::new();
    let points: Vec<[f64; 2]> = rings.iter().flatten().copied().collect();
    if points.is_empty() || !scale.is_finite() || scale <= 0.0 {
        return pieces;
    }
    for line in &pattern.lines {
        let Some(family) = Family::new(line, scale, rotation, base) else {
            continue;
        };
        if family
            .add_pieces(rings, &points, exact, &mut pieces)
            .is_break()
        {
            break;
        }
    }
    pieces
}

/// One family of a pattern's lines, scaled and turned into the region's plane.
struct Family {
    origin: [f64; 2],
    along: [f64; 2],
    across: [f64; 2],
    spacing: f64,
    shift: f64,
    dashes: Vec<f64>,
    period: f64,
}

impl Family {
    fn new(line: &PatternLine, scale: f64, rotation: f64, base: [f64; 2]) -> Option<Self> {
        let spacing = (line.spacing * scale).abs();
        if !spacing.is_finite() || spacing <= 1e-12 {
            return None;
        }
        let angle = line.angle.to_radians() + rotation;
        let along = [angle.cos(), angle.sin()];
        // The family's origin, turned with the pattern about the base point.
        let (s, c) = rotation.sin_cos();
        let o = [line.origin[0] * scale, line.origin[1] * scale];
        // The spacing's sign says which way successive lines go; either way, cover the region.
        let sign = line.spacing.signum() * scale.signum();
        let dashes: Vec<f64> = line.dashes.iter().map(|d| d * scale).collect();
        Some(Self {
            origin: [base[0] + o[0] * c - o[1] * s, base[1] + o[0] * s + o[1] * c],
            along,
            across: [-along[1], along[0]],
            spacing,
            shift: line.shift * scale * sign,
            period: dashes.iter().map(|d| d.abs()).sum(),
            dashes,
        })
    }

    /// How far `p` is along the lines and across them, from the family's origin.
    fn place(&self, p: [f64; 2]) -> (f64, f64) {
        let rel = [p[0] - self.origin[0], p[1] - self.origin[1]];
        let dot = |a: [f64; 2]| rel[0] * a[0] + rel[1] * a[1];
        (dot(self.along), dot(self.across))
    }

    /// The point `t` along the line `offset` across.
    fn at(&self, offset: f64, t: f64) -> [f64; 2] {
        std::array::from_fn(|i| self.origin[i] + self.across[i] * offset + self.along[i] * t)
    }

    /// Adds the pieces of every line of the family that crosses the region, stopping at
    /// [`MOST_PIECES`].
    fn add_pieces(
        &self,
        rings: &[Vec<[f64; 2]>],
        points: &[[f64; 2]],
        exact: Exact<'_>,
        pieces: &mut Vec<([f64; 2], [f64; 2])>,
    ) -> std::ops::ControlFlow<()> {
        let (low, high) = points.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            let v = self.place(*p).1;
            (lo.min(v), hi.max(v))
        });
        // How near a corner must be to a line to count as on it.
        let tolerance = (high - low).max(self.spacing) * 1e-9;
        let first = (low / self.spacing).floor() as i64;
        let last = (high / self.spacing).ceil() as i64;
        for k in first..=last {
            let offset = k as f64 * self.spacing;
            for span in self.spans(rings, offset, tolerance, exact) {
                self.add_dashes(k, offset, span, pieces);
                if pieces.len() >= MOST_PIECES {
                    return std::ops::ControlFlow::Break(());
                }
            }
        }
        std::ops::ControlFlow::Continue(())
    }

    /// The stretches of the line `offset` across that lie strictly inside the region, as
    /// distances along it. As in Rhino 8, a line along an outline leaves that outline out: one
    /// along the outer edge draws nothing, one along a hole's edge stops at the hole (#477).
    fn spans(
        &self,
        rings: &[Vec<[f64; 2]>],
        offset: f64,
        tolerance: f64,
        exact: Exact<'_>,
    ) -> Vec<[f64; 2]> {
        let mut hits = Vec::new();
        let mut on = Vec::new();
        for (r, ring) in rings.iter().enumerate() {
            for (i, a) in ring.iter().enumerate() {
                let b = ring[(i + 1) % ring.len()];
                let ((ta, da), (tb, db)) = (self.place(*a), self.place(b));
                let side = |d: f64| {
                    if (d - offset).abs() <= tolerance {
                        0.0
                    } else {
                        d - offset
                    }
                };
                let (da, db) = (side(da), side(db));
                if da == 0.0 && db == 0.0 {
                    on.push([ta.min(tb), ta.max(tb)]);
                } else if (da > 0.0) != (db > 0.0) {
                    let t = da / (da - db);
                    let p = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
                    hits.push(self.place(exact(r, p, self.along)).0);
                }
            }
        }
        hits.sort_by(f64::total_cmp);
        let mut spans: Vec<[f64; 2]> = hits.as_chunks::<2>().0.to_vec();
        for [c0, c1] in on {
            spans = spans
                .into_iter()
                .flat_map(|[a, b]| {
                    if c1 <= a || c0 >= b {
                        return vec![[a, b]];
                    }
                    [[a, c0], [c1, b]]
                        .into_iter()
                        .filter(|[p, q]| q > p)
                        .collect()
                })
                .collect();
        }
        spans
    }

    /// Adds the dashes of line `k` that fall in `[from, to]`, or all of it for a solid line.
    fn add_dashes(
        &self,
        k: i64,
        offset: f64,
        [from, to]: [f64; 2],
        pieces: &mut Vec<([f64; 2], [f64; 2])>,
    ) {
        if self.dashes.is_empty() || self.period < 1e-12 {
            pieces.push((self.at(offset, from), self.at(offset, to)));
            return;
        }
        // Dashes start from where the line's own shift puts them.
        let phase = k as f64 * self.shift;
        let mut t = phase + ((from - phase) / self.period).floor() * self.period;
        while t < to {
            for d in &self.dashes {
                let end = t + d.abs();
                if *d >= 0.0 {
                    let (a, b) = (t.max(from), end.min(to));
                    if *d == 0.0 && t >= from && t <= to {
                        pieces.push((self.at(offset, t), self.at(offset, t)));
                    } else if b > a {
                        pieces.push((self.at(offset, a), self.at(offset, b)));
                    }
                }
                t = end;
                if pieces.len() >= MOST_PIECES || t >= to {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pat_file_in_inches_comes_in_millimetres() {
        let file = ";%UNITS=INCH\n*ANSI31, ANSI Iron, Brick, Stone masonry\n45, 0,0, 0,.125\n\
                    *DASH, Dashed lines\n0, 0,0, 0,.125, .125,-.125\n";
        assert_eq!(pat_units(file), Some(crate::Unit::Inches));
        let patterns = pat_file_patterns(file).unwrap();
        assert_eq!(patterns.len(), 2);
        assert!((patterns[0].lines[0].spacing - 3.175).abs() < 1e-12);
        assert_eq!(patterns[0].lines[0].angle, 45.0);
        assert!((patterns[1].lines[0].dashes[1] + 3.175).abs() < 1e-12);
    }

    #[test]
    fn a_pat_file_without_units_is_taken_as_millimetres() {
        let file = "*LINES, Lines\n0, 0,0, 0,3\n";
        assert_eq!(pat_units(file), None);
        assert!((pat_file_patterns(file).unwrap()[0].lines[0].spacing - 3.0).abs() < 1e-12);
        assert_eq!(pat_units(";%UNITS=MM\n"), Some(crate::Unit::Millimetres));
    }

    fn square(size: f64) -> Vec<[f64; 2]> {
        vec![[0.0, 0.0], [size, 0.0], [size, size], [0.0, size]]
    }

    fn pattern(name: &str) -> Pattern {
        built_in_patterns()
            .into_iter()
            .find(|p| p.name == name)
            .unwrap()
    }

    #[test]
    fn the_built_in_patterns_read() {
        let all = built_in_patterns();
        assert_eq!(all.len(), 17);
        assert!(all[0].is_solid());
        assert_eq!(pattern("ANSI37").lines.len(), 2);
        assert_eq!(pattern("ANSI38").lines[1].dashes, vec![7.9375, -4.7625]);
    }

    #[test]
    fn a_bad_line_is_named() {
        assert!(
            parse_pat("*A\n0,0,0,0,x\n")
                .unwrap_err()
                .starts_with("line 2")
        );
        assert!(parse_pat("0,0,0,0,1\n").is_err());
        assert_eq!(parse_pat("; only a comment\n").unwrap(), Vec::new());
    }

    #[test]
    fn level_lines_fill_a_square_at_their_spacing() {
        let level = Pattern {
            name: "Level".into(),
            description: String::new(),
            lines: vec![PatternLine {
                angle: 0.0,
                origin: [0.0, 0.5],
                shift: 0.0,
                spacing: 1.0,
                dashes: Vec::new(),
            }],
        };
        let pieces = pattern_pieces(&level, &[square(10.0)], 1.0, 0.0, [0.0, 0.0]);
        assert_eq!(pieces.len(), 10);
        for (a, b) in &pieces {
            assert!((a[0].min(b[0])).abs() < 1e-9 && (a[0].max(b[0]) - 10.0).abs() < 1e-9);
        }
        // Twice the scale, half the lines.
        assert_eq!(
            pattern_pieces(&level, &[square(10.0)], 2.0, 0.0, [0.0, 0.0]).len(),
            5
        );
    }

    #[test]
    fn a_hole_is_left_empty() {
        let hole = vec![[4.0, 4.0], [6.0, 4.0], [6.0, 6.0], [4.0, 6.0]];
        let pieces = pattern_pieces(
            &pattern("Grid"),
            &[square(20.0), hole],
            0.2,
            0.0,
            [0.0, 0.0],
        );
        let middle = [5.0, 5.0];
        for (a, b) in &pieces {
            // No piece passes through the middle of the hole.
            let on = (a[0] - middle[0]).abs() < 1e-9 && (b[0] - middle[0]).abs() < 1e-9;
            let level = (a[1] - middle[1]).abs() < 1e-9 && (b[1] - middle[1]).abs() < 1e-9;
            let spans = |lo: f64, hi: f64, v: f64| lo.min(hi) < v && v < lo.max(hi);
            assert!(!(on && spans(a[1], b[1], 5.0)) && !(level && spans(a[0], b[0], 5.0)));
        }
    }

    #[test]
    fn dashes_break_the_lines() {
        let solid = pattern_pieces(&pattern("Hatch1"), &[square(30.0)], 1.0, 0.0, [0.0, 0.0]);
        let dashed = pattern_pieces(&pattern("Dash"), &[square(30.0)], 1.0, 0.0, [0.0, 0.0]);
        assert!(dashed.len() > solid.len());
        let length = |ps: &[([f64; 2], [f64; 2])]| -> f64 {
            ps.iter()
                .map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]))
                .sum()
        };
        // Two thirds pen down.
        let share = length(&dashed) / length(&solid);
        assert!((share - 2.0 / 3.0).abs() < 0.08, "{share}");
    }

    #[test]
    fn a_pattern_far_too_fine_stops() {
        let pieces = pattern_pieces(&pattern("Hatch1"), &[square(1000.0)], 0.001, 0.0, [0.0; 2]);
        assert!(pieces.len() <= MOST_PIECES);
    }
}
