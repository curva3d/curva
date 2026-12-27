//! A drawing on paper, ready to print or export (spec `drawing-output.md` §2): pages of lines and
//! filled shapes in millimetres, measured from the sheet's lower left corner. The viewport makes
//! pages from layouts and views; writers such as `curva-pdf` turn them into files.

/// A colour, red, green and blue from 0 to 1.
pub type Colour = [f32; 3];

/// An arc or a circle on paper, in millimetres, as the projection of a true arc or circle of the
/// model keeps it. An arc starts `start_deg` counter-clockwise from the paper's horizontal and
/// turns `sweep_deg` counter-clockwise, so `sweep_deg` is positive.
#[derive(Clone, Debug, PartialEq)]
pub enum PageArc {
    /// Part of a circle.
    Arc {
        /// The centre.
        centre: [f64; 2],
        /// The radius.
        radius: f64,
        /// Where it starts, in degrees counter-clockwise from the paper's horizontal.
        start_deg: f64,
        /// How far it turns, in degrees counter-clockwise; positive.
        sweep_deg: f64,
    },
    /// A whole circle.
    Circle {
        /// The centre.
        centre: [f64; 2],
        /// The radius.
        radius: f64,
    },
}

/// One mark on paper.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// A line through points.
    Line {
        /// Its points, in millimetres.
        points: Vec<[f64; 2]>,
        /// Whether it runs back to its first point.
        closed: bool,
        /// Its colour.
        colour: Colour,
        /// Its width in millimetres; zero is a hairline, the thinnest the device draws.
        width: f64,
        /// Dash and gap lengths in millimetres, alternating; solid when empty.
        dashes: Vec<f64>,
        /// The object it was drawn from, for picking and snapping on the page; `None` for a mark
        /// drawn from no object. Writers ignore it (spec `live-plans.md` §5).
        source: Option<u64>,
        /// The arc or circle the points are sampled from, when it is one whole curve on paper: a
        /// writer may keep it as an arc. The points are the same either way.
        arc: Option<PageArc>,
    },
    /// A filled shape: closed outlines, inside even–odd so inner outlines are holes.
    Fill {
        /// The outlines, in millimetres.
        contours: Vec<Vec<[f64; 2]>>,
        /// Its colour.
        colour: Colour,
        /// The object it was drawn from, as for a line.
        source: Option<u64>,
    },
    /// A hatch: one item for a whole filled region, whose pattern lines are made only when the
    /// mark is drawn. The page holds one item per hatched fill, not one stroke per hatch line, so
    /// the screen and the print hold the same thing. A writer that needs lines calls
    /// [`Mark::strokes`], and the screen makes its mesh from them.
    Hatch {
        /// The region's outlines, in millimetres: the fill's outline, for picking and checks.
        rings: Vec<Vec<[f64; 2]>>,
        /// The hatch pattern, in millimetres, as the pattern is defined.
        pattern: crate::hatch::Pattern,
        /// The pattern's scale on the page (paper millimetres per pattern millimetre).
        scale: f64,
        /// The point the pattern starts from, in page millimetres.
        base: [f64; 2],
        /// Its colour.
        colour: Colour,
        /// Its width in millimetres.
        width: f64,
        /// The object it was drawn from, as for a line.
        source: Option<u64>,
    },
    /// Text, invisible over the outlines it is drawn with, so that a reader can search and copy it.
    Text {
        /// One line of the text.
        content: String,
        /// Where the line starts, in page millimetres.
        origin: [f64; 2],
        /// The direction its letters run, a unit vector in page millimetres.
        direction: [f64; 2],
        /// The height of its capitals, in page millimetres.
        letters: f64,
        /// The object it came from, if any.
        source: Option<u64>,
    },
}

impl Mark {
    /// The lines a hatch is drawn with, as plain line marks of the same colour, width and object;
    /// a mark that is not a hatch gives itself. Writers that draw lines use this.
    #[must_use]
    pub fn strokes(&self) -> Vec<Mark> {
        match self {
            Mark::Hatch {
                rings,
                pattern,
                scale,
                base,
                colour,
                width,
                source,
            } => crate::hatch::pattern_pieces(pattern, rings, *scale, 0.0, *base)
                .into_iter()
                .map(|(from, to)| Mark::Line {
                    points: vec![from, to],
                    closed: false,
                    colour: *colour,
                    width: *width,
                    dashes: Vec::new(),
                    source: *source,
                    arc: None,
                })
                .collect(),
            other => vec![other.clone()],
        }
    }

    /// The outlines of a filled shape or hatch, in millimetres; `None` for a line or text.
    #[must_use]
    pub fn outline(&self) -> Option<&[Vec<[f64; 2]>]> {
        match self {
            Mark::Fill { contours, .. } => Some(contours),
            Mark::Hatch { rings, .. } => Some(rings),
            _ => None,
        }
    }
}

/// The marks of a page with each hatch made into its lines, as a writer draws them.
#[must_use]
pub fn with_strokes(marks: &[Mark]) -> Vec<Mark> {
    marks.iter().flat_map(Mark::strokes).collect()
}

/// PDF points in a millimetre (1/72 inch over 25.4 mm).
pub const POINTS_PER_MM: f64 = 72.0 / 25.4;

/// Where a paper point lies on a PDF page `height` millimetres tall, in points. Paper is up from
/// the page's bottom edge in millimetres; the PDF is down from its top edge in points. This is the
/// one mapping of paper to PDF, which the PDF writer uses and the screen is tested against.
#[must_use]
pub fn pdf_point(p: [f64; 2], height: f64) -> [f32; 2] {
    [
        (p[0] * POINTS_PER_MM) as f32,
        ((height - p[1]) * POINTS_PER_MM) as f32,
    ]
}

/// A sheet of paper and what is on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// Its name, such as the layout's.
    pub name: String,
    /// Its width and height in millimetres.
    pub size: [f64; 2],
    /// Its marks, in drawing order.
    pub marks: Vec<Mark>,
}

/// The piece of a line from `a` to `b` inside the box `[low, high]`, if any (Liang and Barsky's
/// clipping).
#[must_use]
pub fn clip_segment(
    a: [f64; 2],
    b: [f64; 2],
    [low, high]: [[f64; 2]; 2],
) -> Option<([f64; 2], [f64; 2])> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for axis in 0..2 {
        for (p, q) in [
            (-d[axis], a[axis] - low[axis]),
            (d[axis], high[axis] - a[axis]),
        ] {
            if p == 0.0 {
                if q < 0.0 {
                    return None;
                }
            } else {
                let t = q / p;
                if p < 0.0 {
                    from = from.max(t);
                } else {
                    to = to.min(t);
                }
            }
        }
    }
    (from <= to).then(|| {
        let at = |t: f64| [a[0] + d[0] * t, a[1] + d[1] * t];
        (at(from), at(to))
    })
}

/// The runs of a polyline inside a box: each a list of points, broken where it leaves the box.
#[must_use]
pub fn clip_polyline(points: &[[f64; 2]], frame: [[f64; 2]; 2]) -> Vec<Vec<[f64; 2]>> {
    let mut runs: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut current: Vec<[f64; 2]> = Vec::new();
    for pair in points.windows(2) {
        match clip_segment(pair[0], pair[1], frame) {
            Some((a, b)) => {
                if current.last() != Some(&a) {
                    if current.len() > 1 {
                        runs.push(std::mem::take(&mut current));
                    }
                    current = vec![a];
                }
                current.push(b);
                // Leaving the box ends the run.
                if b != pair[1] {
                    runs.push(std::mem::take(&mut current));
                }
            }
            None => {
                if current.len() > 1 {
                    runs.push(std::mem::take(&mut current));
                }
                current.clear();
            }
        }
    }
    if current.len() > 1 {
        runs.push(current);
    }
    runs
}

/// A closed outline cut to a box (Sutherland and Hodgman's clipping); empty when it lies outside.
#[must_use]
pub fn clip_polygon(points: &[[f64; 2]], [low, high]: [[f64; 2]; 2]) -> Vec<[f64; 2]> {
    let mut out = points.to_vec();
    // Each side of the box: which axis, the limit, and whether inside is above it.
    for (axis, limit, above) in [
        (0, low[0], true),
        (0, high[0], false),
        (1, low[1], true),
        (1, high[1], false),
    ] {
        let inside = |p: &[f64; 2]| {
            if above {
                p[axis] >= limit
            } else {
                p[axis] <= limit
            }
        };
        let input = std::mem::take(&mut out);
        for (i, p) in input.iter().enumerate() {
            let q = input[(i + 1) % input.len()];
            let cross = |a: [f64; 2], b: [f64; 2]| {
                let t = (limit - a[axis]) / (b[axis] - a[axis]);
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            };
            match (inside(p), inside(&q)) {
                (true, true) => out.push(q),
                (true, false) => out.push(cross(*p, q)),
                (false, true) => {
                    out.push(cross(*p, q));
                    out.push(q);
                }
                (false, false) => {}
            }
        }
        if out.is_empty() {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: [[f64; 2]; 2] = [[0.0, 0.0], [10.0, 10.0]];

    #[test]
    fn a_line_is_cut_where_it_leaves_the_box() {
        assert_eq!(
            clip_segment([-5.0, 5.0], [15.0, 5.0], BOX),
            Some(([0.0, 5.0], [10.0, 5.0]))
        );
        assert_eq!(clip_segment([-5.0, -5.0], [-1.0, 20.0], BOX), None);
        assert_eq!(
            clip_segment([2.0, 2.0], [3.0, 3.0], BOX),
            Some(([2.0, 2.0], [3.0, 3.0]))
        );
    }

    #[test]
    fn a_polyline_leaving_and_coming_back_makes_two_runs() {
        let runs = clip_polyline(&[[2.0, 5.0], [15.0, 5.0], [15.0, 8.0], [2.0, 8.0]], BOX);
        assert_eq!(
            runs,
            vec![vec![[2.0, 5.0], [10.0, 5.0]], vec![[10.0, 8.0], [2.0, 8.0]]]
        );
    }

    #[test]
    fn a_polygon_is_cut_to_the_box() {
        let cut = clip_polygon(&[[5.0, 5.0], [15.0, 5.0], [15.0, 15.0], [5.0, 15.0]], BOX);
        let area: f64 = (0..cut.len())
            .map(|i| {
                let (a, b) = (cut[i], cut[(i + 1) % cut.len()]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            / 2.0;
        assert!((area.abs() - 25.0).abs() < 1e-9);
        assert!(clip_polygon(&[[20.0, 20.0], [30.0, 20.0], [30.0, 30.0]], BOX).is_empty());
    }
}
