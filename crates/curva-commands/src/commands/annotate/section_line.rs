//! `SectionLine`: draws a section line through picked points, Enter to end the path. Then
//! "Click the side to look at, or type a depth": the click sets the side (left of the path is the
//! default, Flip turns it) and its distance from the nearest piece sets the depth. A typed depth
//! sets the depth and keeps the side; Enter takes the last depth. Options, typed on the command
//! line: `Depth` (in millimetres; remembered in the document, 3000 mm at first), `Reference` (the
//! name on the drawing; when left out, the next free letter) and `Flip` (the side it looks to).

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::section_line::{DEFAULT_DEPTH_MM, LAYER};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

const DEPTH: &str = "Depth";
const REFERENCE: &str = "Reference";
const FLIP: &str = "Flip";

/// The key the last depth is remembered under, in the document.
const DEPTH_KEY: &str = "sectionline.depth_mm";

/// The model's unit, in millimetres.
fn unit_mm(doc: &Document) -> f64 {
    doc.state().unit.millimetres()
}

const UNDO: &str = "Undo";

/// Which typed value the command is waiting for.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Asking {
    #[default]
    Nothing,
    Depth,
    Reference,
}

/// Whether the command is still taking the path, or waiting for the side.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Path,
    Side,
}

/// The running command.
#[derive(Default)]
pub struct SectionLine {
    /// The points picked so far, in order.
    points: Vec<Point>,
    /// Whether the section looks to the right of the path (left is the default).
    flip: bool,
    /// The reference typed; `None` takes the next free letter when the line is made.
    reference: Option<String>,
    /// The value being typed, if any.
    asking: Asking,
    /// Whether the path is still being drawn, or the side is asked.
    phase: Phase,
}

/// The distance from `at` to the nearest piece of `points`, in the plan, and whether `at` is to
/// the left of that piece. `None` with fewer than two points.
fn nearest_piece(points: &[Point], at: Point) -> Option<(f64, bool)> {
    points
        .windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length_sq = dx * dx + dy * dy;
            let t = if length_sq > 0.0 {
                (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / length_sq).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (px, py) = (a[0] + dx * t - at[0], a[1] + dy * t - at[1]);
            let cross = dx * (at[1] - a[1]) - dy * (at[0] - a[0]);
            ((px * px + py * py).sqrt(), cross >= 0.0)
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
}

/// The path offset to the side it looks to, by `depth` (model units), for the preview: each
/// point moved along the normal of the average of the two pieces it joins.
fn offset_path(points: &[Point], depth: f64, flip: bool) -> Vec<Point> {
    let sign = if flip { -1.0 } else { 1.0 };
    (0..points.len())
        .map(|i| {
            let before = i.checked_sub(1).map(|j| points[j]);
            let after = points.get(i + 1).copied();
            let (mut dx, mut dy) = (0.0, 0.0);
            for (a, b) in [(before, Some(points[i])), (Some(points[i]), after)]
                .into_iter()
                .filter_map(|(a, b)| Some((a?, b?)))
            {
                dx += b[0] - a[0];
                dy += b[1] - a[1];
            }
            let length = (dx * dx + dy * dy).sqrt();
            let (nx, ny) = if length > 0.0 {
                (-dy / length, dx / length)
            } else {
                (0.0, 0.0)
            };
            [
                points[i][0] + sign * depth * nx,
                points[i][1] + sign * depth * ny,
                points[i][2],
            ]
        })
        .collect()
}

impl SectionLine {
    fn key(&self) -> &'static str {
        match self.points.len() {
            0 => "prompt.sectionline.start",
            1 => "prompt.sectionline.next",
            _ => "prompt.sectionline.next_or_end",
        }
    }

    fn ask(&self, doc: &Document) -> Step {
        let depth = doc.remembered(DEPTH_KEY).unwrap_or(DEFAULT_DEPTH_MM);
        let reference = self
            .reference
            .clone()
            .unwrap_or_else(|| doc.next_section_reference());
        let request = match (self.asking, self.phase) {
            (Asking::Depth, _) => Request::new("prompt.sectionline.depth", Kind::Number),
            (Asking::Reference, _) => Request::new("prompt.sectionline.reference", Kind::Path),
            (Asking::Nothing, Phase::Side) => Request {
                allow_empty: true,
                from: self.points.last().copied(),
                preview: self.points.clone(),
                ..Request::new("prompt.sectionline.side", Kind::Point)
            },
            (Asking::Nothing, Phase::Path) => Request {
                allow_empty: self.points.len() >= 2,
                from: self.points.last().copied(),
                preview: self.points.clone(),
                ..Request::new(self.key(), Kind::Point)
            },
        };
        let mut options = vec![DEPTH, REFERENCE, FLIP];
        let mut labels = vec![
            format!("{DEPTH}={depth:.0}"),
            format!("{REFERENCE}={reference}"),
            format!("{FLIP}={}", if self.flip { "Yes" } else { "No" }),
        ];
        // Undo takes back the last point while the path is picked.
        if self.phase == Phase::Path && !self.points.is_empty() {
            options.push(UNDO);
            labels.push(UNDO.to_owned());
        }
        Step::Ask(Request {
            options,
            option_labels: labels,
            ..request
        })
    }

    fn finish(&self, doc: &mut Document) -> Step {
        let reference = self
            .reference
            .clone()
            .unwrap_or_else(|| doc.next_section_reference());
        if doc.section_reference_taken(&reference, u64::MAX) {
            return Step::Failed(Message::with("error.sectionline.taken", vec![reference]));
        }
        let depth_mm = doc.remembered(DEPTH_KEY).unwrap_or(DEFAULT_DEPTH_MM);
        let depth = depth_mm / unit_mm(doc);
        match doc.add_section_line(self.points.clone(), depth, &reference) {
            Some(object) => {
                if self.flip {
                    doc.flip_section_line(object);
                }
                // The line goes on the Sections layer, with an arrow at each end that shows the side it looks to.
                let layer = doc.layer_at_path(LAYER);
                doc.move_to_layer(&[object], layer);
                let viewer = if self.flip { -1 } else { 1 };
                for arrow in arrows(&self.points, viewer) {
                    doc.add_shape_on(Shape::Curve(arrow), Some(layer));
                }
                Step::Done(Some(Message::with("done.sectionline", vec![reference])))
            }
            None => Step::Failed(Message::new("error.sectionline")),
        }
    }
}

impl Command for SectionLine {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => self.ask(doc),
            Some(Answer::Option(DEPTH)) => {
                self.asking = Asking::Depth;
                self.ask(doc)
            }
            Some(Answer::Option(REFERENCE)) => {
                self.asking = Asking::Reference;
                self.ask(doc)
            }
            Some(Answer::Option(FLIP)) => {
                self.flip = !self.flip;
                self.ask(doc)
            }
            Some(Answer::Option(UNDO))
                if self.asking == Asking::Nothing
                    && self.phase == Phase::Path
                    && !self.points.is_empty() =>
            {
                self.points.pop();
                self.ask(doc)
            }
            Some(Answer::Number(mm)) if self.asking == Asking::Depth => {
                if mm > 0.0 {
                    doc.remember(DEPTH_KEY, mm);
                }
                self.asking = Asking::Nothing;
                self.ask(doc)
            }
            Some(Answer::Path(text)) if self.asking == Asking::Reference => {
                let text = text.trim().to_owned();
                self.reference = (!text.is_empty()).then_some(text);
                self.asking = Asking::Nothing;
                self.ask(doc)
            }
            Some(Answer::Point(p))
                if self.asking == Asking::Nothing && self.phase == Phase::Path =>
            {
                self.points.push(p);
                self.ask(doc)
            }
            // A click on the side sets the side and the depth, and makes the line.
            Some(Answer::Point(at))
                if self.asking == Asking::Nothing && self.phase == Phase::Side =>
            {
                if let Some((distance, left)) = nearest_piece(&self.points, at) {
                    self.flip = !left;
                    if distance > 0.0 {
                        doc.remember(DEPTH_KEY, distance * unit_mm(doc));
                    }
                }
                self.finish(doc)
            }
            Some(Answer::Empty) if self.asking == Asking::Nothing && self.phase == Phase::Path => {
                if self.points.len() < 2 {
                    return unexpected();
                }
                self.phase = Phase::Side;
                self.ask(doc)
            }
            // Enter on the side step takes the last depth and the side as they are.
            Some(Answer::Empty) if self.asking == Asking::Nothing && self.phase == Phase::Side => {
                self.finish(doc)
            }
            Some(_) => unexpected(),
        }
    }

    /// The path so far, out to the pointer; on the side step, the depth as the pointer sets it.
    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let mut points = self.points.clone();
        if self.phase == Phase::Path {
            points.extend(live.cursor);
            if points.len() < 2 {
                return Vec::new();
            }
            return Curve::polyline(points, false).ok().into_iter().collect();
        }
        let (depth, flip) = match live.cursor.and_then(|at| nearest_piece(&self.points, at)) {
            Some((distance, left)) => (distance, !left),
            None => (
                doc.remembered(DEPTH_KEY).unwrap_or(DEFAULT_DEPTH_MM) / unit_mm(doc),
                self.flip,
            ),
        };
        let mut curves: Vec<Curve> = Curve::polyline(self.points.clone(), false)
            .ok()
            .into_iter()
            .collect();
        if let Ok(depth_line) = Curve::polyline(offset_path(&self.points, depth, flip), false) {
            curves.push(depth_line);
        }
        curves
    }
}

/// Two short arrows, one at each end of the line, pointing to the side the viewer is on: a V of two
/// strokes whose tip stands off the line. `viewer` is +1 for the left of the path's direction, -1 for the right.
fn arrows(points: &[Point], viewer: i32) -> Vec<Curve> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let length: f64 = points
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum();
    let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
    let chord = dx.hypot(dy);
    if chord <= 1e-12 {
        return Vec::new();
    }
    let along = [dx / chord, dy / chord, 0.0];
    let sign = f64::from(viewer);
    let normal = [-along[1] * sign, along[0] * sign, 0.0];
    let size = (length * 0.05).max(1e-6);
    let mut out = Vec::new();
    for (end, direction) in [(*first, along), (*last, [-along[0], -along[1], 0.0])] {
        let tip = [end[0] + normal[0] * size, end[1] + normal[1] * size, 0.0];
        let back = [
            tip[0] - direction[0] * size,
            tip[1] - direction[1] * size,
            0.0,
        ];
        let wing_a = [
            back[0] + normal[1] * size * 0.5,
            back[1] - normal[0] * size * 0.5,
            0.0,
        ];
        let wing_b = [
            back[0] - normal[1] * size * 0.5,
            back[1] + normal[0] * size * 0.5,
            0.0,
        ];
        if let Ok(arrow) = Curve::polyline(vec![wing_a, tip, wing_b], false) {
            out.push(arrow);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn undo_takes_back_the_last_point_of_the_path() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["SectionLine", "0,0", "5000,0", "1000,0", "Undo", "", ""],
        );
        let lines = &doc.state().section_lines;
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].reference, "S1");
    }

    #[test]
    fn a_picked_path_becomes_a_section_line_with_the_next_free_reference() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", "", ""]);
        run(&mut doc, &["SectionLine", "0,1000", "5000,1000", "", ""]);
        let lines = &doc.state().section_lines;
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].reference, "S1");
        assert_eq!(lines[1].reference, "S2");
    }

    #[test]
    fn a_click_on_the_right_of_the_path_looks_right() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", "", "0,-2000"]);
        let line = &doc.state().section_lines[0];
        assert!(line.flip);
        assert!((line.depth - 2000.0).abs() < 1e-9);
    }

    #[test]
    fn a_click_on_the_left_of_the_path_keeps_the_default_side() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", "", "0,2000"]);
        assert!(!doc.state().section_lines[0].flip);
    }

    #[test]
    fn flip_turns_the_side_when_no_click_is_given() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "Flip", "0,0", "5000,0", "", ""]);
        assert!(doc.state().section_lines[0].flip);
    }

    #[test]
    fn a_typed_reference_is_used() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "SectionLine",
                "Reference",
                "Entrance",
                "0,0",
                "5000,0",
                "",
                "",
            ],
        );
        assert_eq!(doc.state().section_lines[0].reference, "Entrance");
    }

    #[test]
    fn a_typed_depth_is_remembered_for_the_next_line() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["SectionLine", "Depth", "4500", "0,0", "5000,0", "", ""],
        );
        run(&mut doc, &["SectionLine", "0,1000", "5000,1000", "", ""]);
        let lines = &doc.state().section_lines;
        assert!((lines[0].depth - 4500.0).abs() < 1e-9);
        assert!((lines[1].depth - 4500.0).abs() < 1e-9);
    }

    #[test]
    fn a_reference_already_in_use_is_refused() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", "", ""]);
        run(
            &mut doc,
            &[
                "SectionLine",
                "Reference",
                "S1",
                "0,1000",
                "5000,1000",
                "",
                "",
            ],
        );
        assert_eq!(doc.state().section_lines.len(), 1);
    }

    #[test]
    fn a_line_needs_two_points() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", ""]);
        assert!(doc.state().section_lines.is_empty());
    }

    #[test]
    fn the_line_is_undone_as_one_step() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", "", ""]);
        assert!(doc.undo());
        assert!(doc.state().section_lines.is_empty());
    }
}
