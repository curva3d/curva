//! `SectionLine`: draws a section line through picked points, Enter to end, and keeps it as a
//! section line in the model, with its depth and reference (`curva-document`'s `section_line`).
//! The Flip option turns the side it looks to, before the line is made. Grips and the Properties
//! rows come with their own branches.

use crate::commands::unexpected;
use crate::recipe::OptionDef;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_kernel::{Curve, Point};

const FLIP: &str = "Flip";

/// The depth a new section line sees, in millimetres.
const DEPTH_MM: f64 = 3000.0;

/// The reference a new section line is given until its own reference is chosen.
const REFERENCE: &str = "A";

/// The command's options.
pub(super) static OPTIONS: &[OptionDef] = &[OptionDef::act(FLIP)];

/// The running command.
#[derive(Default)]
pub struct SectionLine {
    /// The points picked so far, in order.
    points: Vec<Point>,
    /// Whether the section will look to the other side of the line.
    flip: bool,
}

impl SectionLine {
    fn key(&self) -> &'static str {
        match self.points.len() {
            0 => "prompt.sectionline.start",
            1 => "prompt.sectionline.next",
            _ => "prompt.sectionline.next_or_end",
        }
    }

    fn ask(&self) -> Step {
        Step::Ask(Request {
            allow_empty: self.points.len() >= 2,
            from: self.points.last().copied(),
            preview: self.points.clone(),
            options: vec![FLIP],
            option_labels: vec![format!("{FLIP}={}", if self.flip { "Yes" } else { "No" })],
            ..Request::new(self.key(), Kind::Point)
        })
    }

    fn finish(&self, doc: &mut Document) -> Step {
        // The depth in the model's own unit.
        let depth = DEPTH_MM / doc.state().unit.millimetres();
        match doc.add_section_line(self.points.clone(), depth, REFERENCE) {
            Some(object) => {
                if self.flip {
                    doc.flip_section_line(object);
                }
                Step::Done(Some(Message::new("done.sectionline")))
            }
            None => Step::Failed(Message::new("error.sectionline")),
        }
    }
}

impl Command for SectionLine {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => self.ask(),
            Some(Answer::Option(FLIP)) => {
                self.flip = !self.flip;
                self.ask()
            }
            Some(Answer::Point(p)) => {
                self.points.push(p);
                self.ask()
            }
            Some(Answer::Empty) if self.points.len() >= 2 => self.finish(doc),
            Some(_) => unexpected(),
        }
    }

    /// The line so far, out to the pointer.
    fn preview(&self, _doc: &Document, live: &Live) -> Vec<Curve> {
        let mut points = self.points.clone();
        points.extend(live.cursor);
        if points.len() < 2 {
            return Vec::new();
        }
        Curve::polyline(points, false).ok().into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn a_picked_path_becomes_a_section_line() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", ""]);
        let lines = &doc.state().section_lines;
        assert_eq!(lines.len(), 1);
        assert!(!lines[0].flip);
        assert_eq!(lines[0].reference, "A");
    }

    #[test]
    fn flip_turns_the_side_the_line_looks_to() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "flip", "0,0", "5000,0", ""]);
        assert!(doc.state().section_lines[0].flip);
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
        run(&mut doc, &["SectionLine", "0,0", "5000,0", ""]);
        assert!(doc.undo());
        assert!(doc.state().section_lines.is_empty());
    }
}
