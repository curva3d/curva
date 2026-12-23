//! Carrying out `Print` (spec `drawing-output.md` §1): layouts made into pages by the viewport,
//! written by the model's printing format (a PDF, from `curva-pdf`), then saved, or handed to the
//! system's print command. Printing goes through a PDF so no `unsafe` code is needed (decision
//! 0020, point 7). SVG drawings from `Export` are written by the model's drawing format.

use crate::*;
use curva_commands::{PrintJob, PrintTo};

impl Curva {
    /// Makes the job's pages and sends them where it asks, reporting on the command line.
    pub(crate) fn print(&mut self, job: &PrintJob) {
        let fields = curva_document::fields::FieldContext::now(self.doc.path());
        let colour = if job.black {
            curva_viewport::print::PrintColour::Black
        } else {
            curva_viewport::print::PrintColour::Display
        };
        let drawings: Vec<_> = job
            .layouts
            .iter()
            .filter_map(|id| curva_viewport::print::layout_drawing(&self.doc, *id, &fields, colour))
            .collect();
        let mut unhatched: Vec<String> = drawings
            .iter()
            .flat_map(|drawing| drawing.unhatched.iter().cloned())
            .collect();
        unhatched.sort();
        unhatched.dedup();
        self.notice_unhatched(&unhatched);
        let pages: Vec<_> = drawings.into_iter().map(|drawing| drawing.page).collect();
        let formats = std::sync::Arc::clone(self.doc.formats());
        let printer = formats.all().iter().find_map(|f| f.print);
        let failed = |error: String| Message::with("error.print_failed", vec![error]);
        let report = match &job.to {
            PrintTo::Svg(path) => match formats.all().iter().find_map(|f| f.drawing) {
                Some(write) => written(write(&pages, std::path::Path::new(path), path), failed),
                None => failed("no drawing format".to_owned()),
            },
            PrintTo::Pdf(path) => match printer {
                Some(write) => written(write(&pages, std::path::Path::new(path), path), failed),
                None => failed("no printing format".to_owned()),
            },
            PrintTo::Printer => match printer {
                Some(write) => {
                    let file = std::env::temp_dir()
                        .join(format!("curva-print-{}.pdf", std::process::id()));
                    let shown = file.display().to_string();
                    match write(&pages, &file, &shown).and_then(|_| send_to_printer(&shown)) {
                        Ok(()) => {
                            Message::with("done.print_printer", vec![pages.len().to_string()])
                        }
                        Err(error) => failed(error),
                    }
                }
                None => failed("no printing format".to_owned()),
            },
        };
        let line = self.text.render(&report);
        self.processor.note(line);
        // Said after the print, and never stops it: the fields on the sheets that show ####.
        let empty = empty_fields(&self.doc, &job.layouts, &fields, &self.text);
        if !empty.is_empty() {
            let shown = self
                .text
                .render(&Message::with("done.print_empty", vec![empty.join("; ")]));
            self.processor.note(shown);
        }
    }
}

/// What a format reports, for the command line.
fn written(
    result: Result<curva_document::formats::Done, String>,
    failed: impl Fn(String) -> Message,
) -> Message {
    match result {
        Ok(done) => Message::with(done.key, done.args),
        Err(error) => failed(error),
    }
}

/// Asks the system to print the PDF written at `shown`: Windows' print verb for PDFs, `lp`
/// elsewhere. The printer and paper are chosen in the system's own dialog or defaults.
fn send_to_printer(shown: &str) -> Result<(), String> {
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        // No console window flashing up (spec `windows-no-console.md`).
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut command = std::process::Command::new("powershell");
        command
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Start-Process -FilePath '{}' -Verb Print",
                    shown.replace('\'', "''")
                ),
            ])
            .creation_flags(CREATE_NO_WINDOW);
        command
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut command = std::process::Command::new("lp");
        command.arg(shown);
        command
    };
    command.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// The fields that print empty on each of the sheets, as `Sheet: Field, Field`; sheets without any are left out. Each
/// sheet's text is worked out by the same field code that draws it.
pub(crate) fn empty_fields(
    doc: &curva_document::Document,
    layouts: &[u64],
    fields: &curva_document::fields::FieldContext,
    words: &curva_commands::Translations,
) -> Vec<String> {
    layouts
        .iter()
        .filter_map(|id| {
            let layout = doc.layout(*id)?;
            let mut labels: Vec<String> = doc
                .state()
                .objects
                .iter()
                .filter(|o| o.space == Some(*id))
                .filter_map(|o| match &o.shape {
                    curva_document::Shape::Annotation(
                        curva_document::annotation::Annotation::Text(t),
                    ) => Some(curva_document::fields::unset_fields(
                        &t.content,
                        doc.state(),
                        Some(*id),
                        fields,
                    )),
                    _ => None,
                })
                .flatten()
                .map(|expression| field_label(&expression, words))
                .collect();
            labels.sort();
            labels.dedup();
            if labels.is_empty() {
                return None;
            }
            let sheet = layout
                .number()
                .map_or_else(|| layout.name.clone(), str::to_owned);
            Some(format!("{sheet}: {}", labels.join(", ")))
        })
        .collect()
}

/// A field's name on the command line: its label from the locale file when it has one, else its key as written, so a
/// person's own field is named too. The key is the last quoted one, such as `DrawnBy`.
fn field_label(expression: &str, words: &curva_commands::Translations) -> String {
    let Some(key) = expression.rsplit('"').nth(1) else {
        return expression.to_owned();
    };
    let name = match key {
        "DrawnBy" => "field.drawn_by",
        "CheckedBy" => "field.checked_by",
        "Project" => "field.project",
        "ProjectNumber" => "field.project_number",
        "Number" => "field.sheet_number",
        "Title" => "field.title",
        other => return other.to_owned(),
    };
    words.render(&curva_commands::Message::new(name))
}

#[cfg(test)]
mod empty_tests {
    use super::empty_fields;
    use curva_document::Document;
    use curva_document::annotation::{Annotation, Text, TextAlign};
    use curva_document::fields::FieldContext;

    /// A sheet numbered `number`, made the open one.
    fn sheet(doc: &mut Document, number: &str) -> u64 {
        let name = format!("Page {}", doc.layouts().len() + 1);
        let id = doc.add_layout(name, curva_document::layouts::PAPER_SIZES[1], true);
        assert!(doc.set_layout_text(id, curva_document::layout_folders::NUMBER, number));
        doc.set_space(Some(id));
        id
    }

    /// A text on the open sheet, as a title block cell is.
    fn cell(doc: &mut Document, content: &str) {
        doc.add_annotation(Annotation::Text(Text {
            content: content.to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 2.5,
            font: None,
            align: TextAlign::Left,
            style: 0,
        }));
    }

    #[test]
    fn one_empty_field_is_named_with_its_sheet() {
        let mut doc = Document::default();
        let id = sheet(&mut doc, "A-101");
        cell(&mut doc, "%<DocumentText(\"DrawnBy\")>%");
        assert_eq!(
            empty_fields(
                &doc,
                &[id],
                &FieldContext::default(),
                &curva_commands::Translations::english()
            ),
            vec!["A-101: Drawn by".to_owned()]
        );
    }

    #[test]
    fn two_empty_fields_are_both_named() {
        let mut doc = Document::default();
        let id = sheet(&mut doc, "A-101");
        cell(&mut doc, "%<DocumentText(\"DrawnBy\")>%");
        cell(&mut doc, "%<DocumentText(\"CheckedBy\")>%");
        assert_eq!(
            empty_fields(
                &doc,
                &[id],
                &FieldContext::default(),
                &curva_commands::Translations::english()
            ),
            vec!["A-101: Checked by, Drawn by".to_owned()]
        );
    }

    #[test]
    fn none_when_every_field_is_set() {
        let mut doc = Document::default();
        doc.set_document_text("DrawnBy", "LV");
        let id = sheet(&mut doc, "A-101");
        cell(&mut doc, "%<DocumentText(\"DrawnBy\")>%");
        assert!(
            empty_fields(
                &doc,
                &[id],
                &FieldContext::default(),
                &curva_commands::Translations::english()
            )
            .is_empty()
        );
    }

    #[test]
    fn two_sheets_are_each_named() {
        let mut doc = Document::default();
        let first = sheet(&mut doc, "A-101");
        cell(&mut doc, "%<DocumentText(\"DrawnBy\")>%");
        let second = sheet(&mut doc, "A-102");
        cell(&mut doc, "%<LayoutUserText(\"Title\")>%");
        assert_eq!(
            empty_fields(
                &doc,
                &[first, second],
                &FieldContext::default(),
                &curva_commands::Translations::english()
            ),
            vec![
                "A-101: Drawn by".to_owned(),
                "A-102: Drawing title".to_owned()
            ]
        );
    }

    #[test]
    fn a_cell_typed_over_by_hand_does_not_count() {
        let mut doc = Document::default();
        let id = sheet(&mut doc, "A-101");
        cell(&mut doc, "LV");
        assert!(
            empty_fields(
                &doc,
                &[id],
                &FieldContext::default(),
                &curva_commands::Translations::english()
            )
            .is_empty()
        );
    }
}
