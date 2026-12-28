//! `SectionLine`: draws a section line through picked points, Enter to end the path. Then
//! "Click the side to look at, or type a depth": the click sets the side (left of the path is the
//! default, Flip turns it) and its distance from the nearest piece sets the depth. A typed depth
//! sets the depth and keeps the side; Enter takes the last depth. Options, typed on the command
//! line: `Depth` (in the model's unit; remembered in the document in millimetres, 10000 mm at
//! first), `Reference` (the name on the drawing; when left out, the next free letter) and `Flip`
//! (the side it looks to).

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_document::section_line::{DEFAULT_DEPTH_MM, LAYER};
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

/// The depth as the model shows it: the remembered millimetres in the model's unit.
fn shown_depth(doc: &Document) -> f64 {
    doc.remembered(DEPTH_KEY).unwrap_or(DEFAULT_DEPTH_MM) / unit_mm(doc)
}

/// A number for the option label, to four decimals with the zeros after the point left out.
fn number_text(value: f64) -> String {
    let text = format!("{value:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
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
        let depth = shown_depth(doc);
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
            format!("{DEPTH}={}", number_text(depth)),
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
        let depth = shown_depth(doc);
        match doc.add_section_line(self.points.clone(), depth, &reference) {
            Some(object) => {
                if self.flip {
                    doc.flip_section_line(object);
                }
                // The line goes on the Sections layer. Its arrows and marks are drawn from its record.
                let layer = doc.layer_at_path(LAYER);
                doc.move_to_layer(&[object], layer);
                // A view is made only when every piece runs parallel or square to the first; a line at
                // another angle is kept as a line, with no view, and the person is told so.
                if curva_document::section_view::SectionCut::of(
                    &self.points,
                    self.flip,
                    depth,
                    object,
                )
                .is_none()
                {
                    return Step::Done(Some(Message::with(
                        "done.sectionline.angled",
                        vec![reference],
                    )));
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
            // A typed depth is in the model's unit; it is kept in millimetres.
            Some(Answer::Number(typed)) if self.asking == Asking::Depth => {
                if typed > 0.0 {
                    doc.remember(DEPTH_KEY, typed * unit_mm(doc));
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
            None => (shown_depth(doc), self.flip),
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
        assert_eq!(lines[0].reference, "A");
    }

    #[test]
    fn a_picked_path_becomes_a_section_line_with_the_next_free_reference() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", "", ""]);
        run(&mut doc, &["SectionLine", "0,1000", "5000,1000", "", ""]);
        let lines = &doc.state().section_lines;
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].reference, "A");
        assert_eq!(lines[1].reference, "B");
    }

    #[test]
    fn a_section_line_is_a_polyline_on_the_sections_layer_with_two_arrows() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", "", ""]);
        let line = doc.state().section_lines[0].clone();
        let layer = doc.layer_of(line.object).expect("on a layer");
        let name = doc
            .layers()
            .iter()
            .find(|l| l.id == layer)
            .map(|l| l.name.clone());
        assert_eq!(name.as_deref(), Some(curva_document::section_line::LAYER));
        // New lines draw their arrows from their record, so none are stored as objects.
        assert!(!line.arrows_stored);
    }

    #[test]
    fn the_viewing_side_follows_the_click() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", "", "0,-2000"]);
        assert!(doc.state().section_lines[0].flip);
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", "", "0,2000"]);
        assert!(!doc.state().section_lines[0].flip);
    }

    #[test]
    fn the_reference_is_suggested_and_the_depth_is_kept() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", "", "0,2000"]);
        let first = doc.state().section_lines[0].clone();
        assert_eq!(first.reference, "A");
        assert!((first.depth - 2000.0).abs() < 1e-9);
        run(&mut doc, &["SectionLine", "0,1000", "5000,1000", "", ""]);
        assert_eq!(doc.state().section_lines[1].reference, "B");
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
                "A",
                "0,1000",
                "5000,1000",
                "",
                "",
            ],
        );
        assert_eq!(doc.state().section_lines.len(), 1);
    }

    #[test]
    fn a_depth_typed_in_a_metre_model_is_kept_in_millimetres_and_shown_in_metres() {
        // By hand: a typed 10 m is 10 * 1000 = 10000 mm, the remembered value. The line's depth
        // is 10000 mm / 1000 mm per m = 10 model units, and the label shows 10.
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        run(
            &mut doc,
            &["SectionLine", "Depth", "10", "0,0", "5,0", "", ""],
        );
        assert_eq!(doc.remembered(super::DEPTH_KEY), Some(10000.0));
        let line = &doc.state().section_lines[0];
        assert!((line.depth - 10.0).abs() < 1e-9);
        assert_eq!(super::number_text(super::shown_depth(&doc)), "10");
    }

    #[test]
    fn a_section_line_needs_two_points() {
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

    #[test]
    fn the_line_and_its_view_are_undone_and_redone_together() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", "", ""]);
        assert_eq!(doc.views().len(), 1, "the line makes its view");
        assert!(doc.undo());
        assert!(doc.state().section_lines.is_empty());
        assert!(
            doc.views().is_empty(),
            "undo takes the view back with the line"
        );
        assert!(doc.redo());
        assert_eq!(doc.state().section_lines.len(), 1);
        assert_eq!(
            doc.views().len(),
            1,
            "redo brings the view back with the line"
        );
    }

    #[test]
    fn escape_halfway_leaves_neither_the_line_nor_its_view() {
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["SectionLine", "0,0", "5000,0"]);
        processor.escape(&mut doc);
        assert!(doc.state().section_lines.is_empty());
        assert!(doc.views().is_empty());
        assert!(!doc.undo(), "an abandoned line makes no undo step");
    }

    #[test]
    fn a_line_at_an_angle_makes_no_view() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["SectionLine", "0,0", "5000,0", "7000,3000", "", ""],
        );
        assert_eq!(doc.state().section_lines.len(), 1, "the line is kept");
        assert!(doc.views().is_empty(), "a line at an angle makes no view");
    }
}
