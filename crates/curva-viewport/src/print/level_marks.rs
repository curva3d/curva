//! Level marks and the ground line on an elevation or section detail. Each level inside the frame
//! gets, at the frame's left side, a thin line with a small triangle at its start, and its name and
//! height beside it (`+3.000` in metres, `±0.000` for the ground). The ground line is heavy and runs
//! across the frame at the ground level: the level at height 0, or the lowest level when none is 0.

use curva_document::drawing::Mark;

/// The text height of a level mark, in paper millimetres.
const TEXT_MM: f64 = 2.5;
/// How far a level mark's line runs, in paper millimetres.
const LINE_MM: f64 = 14.0;
/// The gap from the frame's left side to a level mark, in paper millimetres.
const INSET_MM: f64 = 4.0;
/// The width of a level mark's line, in paper millimetres: a thin line.
const THIN_MM: f64 = 0.18;
/// The width of the ground line, in paper millimetres: heavy.
const GROUND_MM: f64 = 0.5;

/// A level's height as a label, in metres: `+3.000`, `-1.200`, or `±0.000` at the ground. The
/// elevation is in the model's units; `model_mm` is how many millimetres one of them is.
#[must_use]
pub fn height_label(elevation: f64, model_mm: f64) -> String {
    let metres = elevation * model_mm / 1000.0;
    if metres.abs() < 0.0005 {
        "±0.000".to_owned()
    } else {
        format!("{metres:+.3}")
    }
}

/// The level marks and the ground line for one detail's frame, added to `marks`. `levels` are the
/// levels' names and elevations; `height_at` gives the paper height of an elevation on the detail,
/// or `None` when it is off the paper; `frame` is the frame's corners on the paper, low then high.
/// The user text on a detail's frame that hides its level marks and ground line when it is `hide`.
pub const HIDE_KEY: &str = curva_document::layouts::LEVEL_MARKS_KEY;

pub fn add_level_marks(
    levels: &[(String, f64)],
    height_at: &dyn Fn(f64) -> Option<f64>,
    frame: [[f64; 2]; 2],
    model_mm: f64,
    cut: Option<(f64, f64)>,
    marks: &mut Vec<Mark>,
) {
    let (low, high) = (frame[0], frame[1]);
    let inside = |y: f64| y >= low[1].min(high[1]) && y <= low[1].max(high[1]);
    let left = low[0];
    for (name, elevation) in levels {
        let Some(y) = height_at(*elevation).filter(|y| inside(*y)) else {
            continue;
        };
        let x = left + INSET_MM;
        marks.push(line(vec![[x, y], [x + LINE_MM, y]], THIN_MM));
        marks.push(triangle([x, y]));
        marks.push(Mark::Text {
            content: format!("{name}  {}", height_label(*elevation, model_mm)),
            origin: [x + LINE_MM + 2.0, y + 0.8],
            direction: [1.0, 0.0],
            letters: TEXT_MM,
            source: None,
        });
    }
    if let Some(ground) = ground_height(levels)
        .and_then(height_at)
        .filter(|y| inside(*y))
    {
        // The ground runs across the frame, except where the building's own cut lies on it.
        for (from, to) in ground_runs(low[0], high[0], cut) {
            marks.push(line(vec![[from, ground], [to, ground]], GROUND_MM));
        }
    }
}

/// The stretches of the ground between `left` and `right` that the cut `span` does not cover.
fn ground_runs(left: f64, right: f64, span: Option<(f64, f64)>) -> Vec<(f64, f64)> {
    let Some((cut_left, cut_right)) = span else {
        return vec![(left, right)];
    };
    let mut runs = Vec::new();
    if cut_left > left {
        runs.push((left, cut_left.min(right)));
    }
    if cut_right < right {
        runs.push((cut_right.max(left), right));
    }
    runs
}

/// The horizontal span of the cut fills on the paper, or `None` when there is no cut.
#[must_use]
pub fn cut_span(marks: &[Mark]) -> Option<(f64, f64)> {
    marks
        .iter()
        .flat_map(|mark| {
            let xs: Vec<f64> = match mark {
                Mark::Fill { contours, .. } => contours.iter().flatten().map(|p| p[0]).collect(),
                _ => Vec::new(),
            };
            xs
        })
        .fold(None, |span, x| match span {
            None => Some((x, x)),
            Some((lo, hi)) => Some((lo.min(x), hi.max(x))),
        })
}

/// The elevation of the ground: 0 when a level is there, else the lowest level's.
fn ground_height(levels: &[(String, f64)]) -> Option<f64> {
    if let Some((_, zero)) = levels.iter().find(|(_, elevation)| elevation.abs() < 1e-9) {
        return Some(*zero);
    }
    levels
        .iter()
        .map(|(_, elevation)| *elevation)
        .fold(None, |lowest: Option<f64>, e| {
            Some(lowest.map_or(e, |l| l.min(e)))
        })
}

/// A thin black line.
fn line(points: Vec<[f64; 2]>, width: f64) -> Mark {
    Mark::Line {
        points,
        closed: false,
        colour: [0.0; 3],
        width,
        dashes: Vec::new(),
        source: None,
        arc: None,
    }
}

/// The small solid triangle at a level mark's start, pointing along its line.
fn triangle(at: [f64; 2]) -> Mark {
    let [x, y] = at;
    Mark::Fill {
        contours: vec![vec![
            [x, y],
            [x + TEXT_MM, y + TEXT_MM * 0.6],
            [x + TEXT_MM, y - TEXT_MM * 0.6],
        ]],
        colour: [0.0; 3],
        source: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Paper height falls 10 mm for each metre of elevation, from 100 mm at the ground.
    fn height(elevation: f64) -> Option<f64> {
        Some(100.0 - elevation * 10.0)
    }

    fn texts(marks: &[Mark]) -> Vec<String> {
        marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Text { content, .. } => Some(content.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn heights_read_in_metres_with_the_ground_as_plus_or_minus() {
        assert_eq!(height_label(3.0, 1000.0), "+3.000");
        assert_eq!(height_label(-1.2, 1000.0), "-1.200");
        assert_eq!(height_label(0.0, 1000.0), "±0.000");
        // In millimetres, 3000 units are 3 m.
        assert_eq!(height_label(3000.0, 1.0), "+3.000");
    }

    #[test]
    fn each_level_inside_the_frame_gets_its_line_triangle_and_label() {
        let levels = vec![("Level 1".to_owned(), 3.0), ("Level 2".to_owned(), 6.0)];
        let mut marks = Vec::new();
        add_level_marks(
            &levels,
            &height,
            [[0.0, 0.0], [100.0, 100.0]],
            1000.0,
            None,
            &mut marks,
        );
        assert_eq!(texts(&marks), vec!["Level 1  +3.000", "Level 2  +6.000"]);
        // Level 1 sits at paper height 70: its line runs from x 4 to x 18.
        let first = marks
            .iter()
            .find(|m| matches!(m, Mark::Line { width, .. } if (*width - THIN_MM).abs() < 1e-9))
            .expect("a thin line");
        match first {
            Mark::Line { points, .. } => {
                assert_eq!(points, &vec![[4.0, 70.0], [18.0, 70.0]]);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_level_off_the_frame_gets_no_mark() {
        let levels = vec![("High".to_owned(), 20.0)];
        let mut marks = Vec::new();
        add_level_marks(
            &levels,
            &height,
            [[0.0, 0.0], [100.0, 100.0]],
            1000.0,
            None,
            &mut marks,
        );
        assert!(
            marks.is_empty(),
            "height 20 falls at paper height -100, off the frame"
        );
    }

    #[test]
    fn the_ground_line_runs_across_the_frame_at_the_zero_level() {
        let levels = vec![("Ground".to_owned(), 0.0), ("Level 1".to_owned(), 3.0)];
        let mut marks = Vec::new();
        add_level_marks(
            &levels,
            &height,
            [[0.0, 0.0], [100.0, 100.0]],
            1000.0,
            None,
            &mut marks,
        );
        let ground = marks
            .iter()
            .find(|m| matches!(m, Mark::Line { width, .. } if (*width - GROUND_MM).abs() < 1e-9))
            .expect("a heavy ground line");
        match ground {
            Mark::Line { points, .. } => assert_eq!(points, &vec![[0.0, 100.0], [100.0, 100.0]]),
            _ => unreachable!(),
        }
    }

    #[test]
    fn without_a_zero_level_the_lowest_level_is_the_ground() {
        assert_eq!(
            ground_height(&[("A".to_owned(), 3.0), ("B".to_owned(), 6.0)]),
            Some(3.0)
        );
        assert_eq!(ground_height(&[]), None);
    }
}

#[cfg(test)]
mod ground_tests {
    use super::*;

    #[test]
    fn the_ground_stops_where_the_cut_lies_on_it() {
        assert_eq!(
            ground_runs(0.0, 100.0, Some((30.0, 60.0))),
            vec![(0.0, 30.0), (60.0, 100.0)]
        );
        assert_eq!(ground_runs(0.0, 100.0, None), vec![(0.0, 100.0)]);
        assert!(ground_runs(0.0, 100.0, Some((-5.0, 120.0))).is_empty());
    }

    #[test]
    fn the_cut_span_is_the_fills_horizontal_reach() {
        let fill = Mark::Fill {
            contours: vec![vec![[30.0, 0.0], [60.0, 5.0], [45.0, 9.0]]],
            colour: [0.5; 3],
            source: None,
        };
        assert_eq!(cut_span(&[fill]), Some((30.0, 60.0)));
        assert_eq!(cut_span(&[]), None);
    }
}
