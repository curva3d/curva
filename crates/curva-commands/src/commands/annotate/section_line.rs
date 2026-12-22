//! `SectionLine`: draws a section line through picked points, Enter to end, and keeps it as a
//! section line in the model (`curva-document`'s `section_line`). Options, typed on the command
//! line: `Depth` (how far the section sees, in millimetres; the last depth used is remembered for
//! the document), `Reference` (the name on the drawing; when left out, the next free letter) and
//! `Flip` (the side it looks to). Grips and the Properties rows come with their own branches.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_kernel::{Curve, Point};

const DEPTH: &str = "Depth";
const REFERENCE: &str = "Reference";
const FLIP: &str = "Flip";

/// The depth a section line sees when none has been used yet, in millimetres.
const DEFAULT_DEPTH_MM: f64 = 3000.0;

/// The key the last depth is remembered under, in the document.
const DEPTH_KEY: &str = "sectionline.depth_mm";

/// Millimetres in one model unit (the model is in metres).
const MM_PER_UNIT: f64 = 1000.0;

/// Which typed value the command is waiting for.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Asking {
    #[default]
    Nothing,
    Depth,
    Reference,
}

/// The running command.
#[derive(Default)]
pub struct SectionLine {
    /// The points picked so far, in order.
    points: Vec<Point>,
    /// Whether the section will look to the other side of the line.
    flip: bool,
    /// The reference typed; `None` takes the next free letter when the line is made.
    reference: Option<String>,
    /// The value being typed, if any.
    asking: Asking,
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
        let request = match self.asking {
            Asking::Depth => Request::new("prompt.sectionline.depth", Kind::Number),
            Asking::Reference => Request::new("prompt.sectionline.reference", Kind::Path),
            Asking::Nothing => Request {
                allow_empty: self.points.len() >= 2,
                from: self.points.last().copied(),
                preview: self.points.clone(),
                ..Request::new(self.key(), Kind::Point)
            },
        };
        Step::Ask(Request {
            options: vec![DEPTH, REFERENCE, FLIP],
            option_labels: vec![
                format!("{DEPTH}={depth:.0}"),
                format!("{REFERENCE}={reference}"),
                format!("{FLIP}={}", if self.flip { "Yes" } else { "No" }),
            ],
            ..request
        })
    }

    fn finish(&self, doc: &mut Document) -> Step {
        let reference = self
            .reference
            .clone()
            .unwrap_or_else(|| doc.next_section_reference());
        if doc
            .state()
            .section_lines
            .iter()
            .any(|line| line.reference.eq_ignore_ascii_case(&reference))
        {
            return Step::Failed(Message::with("error.sectionline.taken", vec![reference]));
        }
        let depth_mm = doc.remembered(DEPTH_KEY).unwrap_or(DEFAULT_DEPTH_MM);
        let depth = depth_mm / MM_PER_UNIT;
        match doc.add_section_line(self.points.clone(), depth, &reference) {
            Some(object) => {
                if self.flip {
                    doc.flip_section_line(object);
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
            Some(Answer::Point(p)) if self.asking == Asking::Nothing => {
                self.points.push(p);
                self.ask(doc)
            }
            Some(Answer::Empty) if self.asking == Asking::Nothing && self.points.len() >= 2 => {
                self.finish(doc)
            }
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
    fn a_picked_path_becomes_a_section_line_with_the_next_free_reference() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", ""]);
        run(&mut doc, &["SectionLine", "0,1000", "5000,1000", ""]);
        let lines = &doc.state().section_lines;
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].reference, "A");
        assert_eq!(lines[1].reference, "B");
        assert!(!lines[0].flip);
    }

    #[test]
    fn flip_turns_the_side_the_line_looks_to() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "Flip", "0,0", "5000,0", ""]);
        assert!(doc.state().section_lines[0].flip);
    }

    #[test]
    fn a_typed_reference_is_used() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["SectionLine", "Reference", "Entrance", "0,0", "5000,0", ""],
        );
        assert_eq!(doc.state().section_lines[0].reference, "Entrance");
    }

    #[test]
    fn a_typed_depth_is_remembered_for_the_next_line() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["SectionLine", "Depth", "4500", "0,0", "5000,0", ""],
        );
        run(&mut doc, &["SectionLine", "0,1000", "5000,1000", ""]);
        let lines = &doc.state().section_lines;
        assert!((lines[0].depth - 4.5).abs() < 1e-9);
        assert!((lines[1].depth - 4.5).abs() < 1e-9);
    }

    #[test]
    fn a_reference_already_in_use_is_refused() {
        let mut doc = Document::default();
        run(&mut doc, &["SectionLine", "0,0", "5000,0", ""]);
        run(
            &mut doc,
            &["SectionLine", "Reference", "A", "0,1000", "5000,1000", ""],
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
        run(&mut doc, &["SectionLine", "0,0", "5000,0", ""]);
        assert!(doc.undo());
        assert!(doc.state().section_lines.is_empty());
    }
}
