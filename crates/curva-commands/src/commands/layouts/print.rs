//! `Print` (Serpentine's PrintSheets and Plot) opens the Print panel, as Rhino's Print opens its
//! dialog; `ExportPDF` (spec `drawing-output.md` §1) prints from the command line, for scripts
//! and the assistant: options first (which layouts, colour or black, a PDF or the printer), then
//! Enter asks for the file or sends the pages to the printer. The interface makes the pages.

use crate::{Answer, Command, Kind, Message, PrintJob, PrintTo, Request, Step, ViewRequest};
use curva_document::Document;

const LAYOUTS: &str = "Layouts";
const COLOUR: &str = "Colour";
const OUTPUT: &str = "Output";
const CHANGED: &str = "Changed";

/// The word the Colour option shows for a colour choice.
fn colour_word(colour: crate::JobColour) -> &'static str {
    match colour {
        crate::JobColour::Colour => "Display",
        crate::JobColour::Grey => "Grey",
        crate::JobColour::Black => "Black",
    }
}

/// The colour choice the Colour option moves to next: Display, then Grey, then Black, then Display.
fn next_colour(colour: crate::JobColour) -> crate::JobColour {
    match colour {
        crate::JobColour::Colour => crate::JobColour::Grey,
        crate::JobColour::Grey => crate::JobColour::Black,
        crate::JobColour::Black => crate::JobColour::Colour,
    }
}

#[cfg(test)]
mod colour_option_tests {
    use super::*;

    #[test]
    fn the_colour_option_cycles_display_grey_black() {
        let first = crate::JobColour::default();
        assert_eq!(colour_word(first), "Display");
        let second = next_colour(first);
        assert_eq!(colour_word(second), "Grey");
        let third = next_colour(second);
        assert_eq!(colour_word(third), "Black");
        assert_eq!(next_colour(third), first);
    }
}

/// The running `ExportPDF`.
#[derive(Default)]
pub struct ExportPdf {
    all: bool,
    colour: crate::JobColour,
    printer: bool,
    changed_only: bool,
    asking_file: bool,
}

impl ExportPdf {
    /// The layouts chosen: all of them in the Layouts panel's order, or the one being worked on
    /// (all when working in the model). With Changed on, only those changed since they were last
    /// printed.
    fn layouts(&self, doc: &Document) -> Vec<u64> {
        let chosen: Vec<u64> = match doc.space() {
            Some(current) if !self.all => vec![current],
            _ => doc.layouts().iter().map(|l| l.id).collect(),
        };
        if self.changed_only {
            chosen
                .into_iter()
                .filter(|id| doc.sheet_changed_since_print(*id))
                .collect()
        } else {
            chosen
        }
    }

    fn ask(&self, doc: &Document) -> Step {
        let options = vec![LAYOUTS, CHANGED, COLOUR, OUTPUT];
        let labels = vec![
            format!("{LAYOUTS}={}", if self.all { "All" } else { "Current" }),
            format!(
                "{CHANGED}={}",
                if self.changed_only {
                    "Changed only"
                } else {
                    "All"
                }
            ),
            format!("{COLOUR}={}", colour_word(self.colour)),
            format!("{OUTPUT}={}", if self.printer { "Printer" } else { "PDF" }),
        ];
        let request = if self.asking_file {
            let name = self
                .layouts(doc)
                .first()
                .and_then(|id| doc.layout(*id))
                .map(|l| l.name.clone());
            Request::file_to_save("prompt.print.file", doc.formats().printing(), name)
        } else {
            Request {
                allow_empty: true,
                ..Request::new("prompt.print.ready", Kind::Choice)
            }
        };
        Step::Ask(Request {
            options,
            option_labels: labels,
            ..request
        })
    }

    fn job(&self, doc: &Document, to: PrintTo) -> Step {
        let layouts = self.layouts(doc);
        if layouts.is_empty() {
            return Step::Failed(Message::new("error.print_no_layouts"));
        }
        Step::View(ViewRequest::Print(PrintJob {
            layouts,
            colour: self.colour,
            output: Default::default(),
            to,
        }))
    }

    /// The job, and each sheet in it recorded as printed, so Changed only leaves it out next time.
    fn print(&self, doc: &mut Document, to: PrintTo) -> Step {
        let step = self.job(doc, to);
        if let Step::View(ViewRequest::Print(job)) = &step {
            for id in &job.layouts {
                doc.mark_sheet_printed(*id);
            }
        }
        step
    }
}

impl Command for ExportPdf {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None if doc.layouts().is_empty() => {
                Step::Failed(Message::new("error.print_no_layouts"))
            }
            None => self.ask(doc),
            Some(Answer::Option(LAYOUTS)) => {
                self.all = !self.all;
                self.ask(doc)
            }
            Some(Answer::Option(CHANGED)) => {
                self.changed_only = !self.changed_only;
                self.ask(doc)
            }
            Some(Answer::Option(COLOUR)) => {
                self.colour = next_colour(self.colour);
                self.ask(doc)
            }
            Some(Answer::Option(OUTPUT)) => {
                self.printer = !self.printer;
                self.asking_file = false;
                self.ask(doc)
            }
            Some(Answer::Empty) if !self.asking_file => {
                if self.printer {
                    self.print(doc, PrintTo::Printer)
                } else {
                    self.asking_file = true;
                    self.ask(doc)
                }
            }
            Some(Answer::Path(path)) if self.asking_file => {
                let path = path.trim();
                if path.is_empty() {
                    return self.ask(doc);
                }
                let path = if std::path::Path::new(path)
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
                {
                    path.to_owned()
                } else {
                    format!("{path}.pdf")
                };
                self.print(doc, PrintTo::Pdf(path))
            }
            Some(_) => crate::commands::unexpected_step(),
        }
    }
}

/// `Print`: opens the Print panel.
#[derive(Default)]
pub struct Print;

impl Command for Print {
    fn step(&mut self, _doc: &mut Document, _answer: Option<Answer>) -> Step {
        Step::View(ViewRequest::ShowPrint)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use crate::{PrintJob, PrintTo, ViewRequest};
    use curva_document::Document;

    fn sheets(doc: &mut Document) -> (u64, u64) {
        let paper = curva_document::layouts::paper_size("A3").unwrap();
        let a = doc.add_layout("Plans".to_owned(), paper, true);
        let b = doc.add_layout("Sections".to_owned(), paper, true);
        (a, b)
    }

    #[test]
    fn print_opens_the_print_panel() {
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["Print"]);
        assert_eq!(processor.take_view_request(), Some(ViewRequest::ShowPrint));
    }

    #[test]
    fn export_pdf_asks_for_a_file_and_hands_the_layouts_over() {
        let mut doc = Document::default();
        let (a, b) = sheets(&mut doc);
        doc.set_space(Some(b));
        let mut processor = run(&mut doc, &["ExportPDF", "", "drawings/set"]);
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::Print(PrintJob {
                layouts: vec![b],
                colour: crate::JobColour::Colour,
                output: Default::default(),
                to: PrintTo::Pdf("drawings/set.pdf".to_owned()),
            }))
        );
        let mut processor = run(&mut doc, &["ExportPDF", "Layouts", "Colour", "Output", ""]);
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::Print(PrintJob {
                layouts: vec![a, b],
                colour: crate::JobColour::Grey,
                output: Default::default(),
                to: PrintTo::Printer,
            }))
        );
    }

    #[test]
    fn changed_only_prints_what_changed_since_the_last_print() {
        let mut doc = Document::default();
        let (a, b) = sheets(&mut doc);
        // Never printed: both sheets are changed, and printing records them.
        let mut processor = run(&mut doc, &["ExportPDF", "Changed", "", "drawings/first"]);
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::Print(PrintJob {
                layouts: vec![a, b],
                colour: crate::JobColour::Colour,
                output: Default::default(),
                to: PrintTo::Pdf("drawings/first.pdf".to_owned()),
            }))
        );
        // Nothing has changed since, so there is nothing to print.
        let mut processor = run(&mut doc, &["ExportPDF", "Changed", "", "drawings/again"]);
        assert_eq!(processor.take_view_request(), None);
        assert!(!processor.is_running());
        // An edit to one sheet changes the stamp of every sheet, since the sheet index lists them
        // all and any part of the model may show on any sheet; so both are printed again.
        assert!(doc.set_layout_text(b, "Drawn", "AN"));
        let mut processor = run(&mut doc, &["ExportPDF", "Changed", "", "drawings/second"]);
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::Print(PrintJob {
                layouts: vec![a, b],
                colour: crate::JobColour::Colour,
                output: Default::default(),
                to: PrintTo::Pdf("drawings/second.pdf".to_owned()),
            }))
        );
    }

    #[test]
    fn with_no_layouts_there_is_nothing_to_print() {
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["ExportPDF"]);
        assert_eq!(processor.take_view_request(), None);
        assert!(!processor.is_running());
    }
}
