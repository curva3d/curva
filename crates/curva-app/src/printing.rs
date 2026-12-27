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
        let info = self.doc.page_info();
        let formats = std::sync::Arc::clone(self.doc.formats());
        let printer = formats.all().iter().find_map(|f| f.print);
        let report = match &job.to {
            PrintTo::Svg(path) => match formats.all().iter().find_map(|f| f.drawing) {
                Some(write) => {
                    let file = std::path::Path::new(path);
                    Some(written(write(&pages, file, path, &info), file))
                }
                None => Some(Message::with(
                    "error.print_failed",
                    vec!["no drawing format".to_owned()],
                )),
            },
            PrintTo::Pdf(path) => match printer {
                Some(write) => {
                    let file = std::path::Path::new(path);
                    Some(written(write(&pages, file, path, &info), file))
                }
                None => Some(Message::with(
                    "error.print_failed",
                    vec!["no printing format".to_owned()],
                )),
            },
            PrintTo::Printer => match printer {
                Some(write) => {
                    // A name of its own for each print, so a print still being sent is not overwritten by the next.
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |time| time.as_nanos());
                    let file = std::env::temp_dir()
                        .join(format!("curva-print-{}-{stamp}.pdf", std::process::id()));
                    let shown = file.display().to_string();
                    match write(&pages, &file, &shown, &info) {
                        // The print command runs on its own thread, and its outcome is reported when it ends.
                        Ok(_) => {
                            self.prints.push(PendingPrint::start(shown, pages.len()));
                            None
                        }
                        Err(error) => Some(write_failed(&file, &error)),
                    }
                }
                None => Some(Message::with(
                    "error.print_failed",
                    vec!["no printing format".to_owned()],
                )),
            },
        };
        if let Some(report) = report {
            let line = self.text.render(&report);
            self.processor.note(line);
        }
        self.note_empty_print_fields(job, &fields);
    }

    /// Said after the print, and never stops it: the fields on the sheets that show ####.
    fn note_empty_print_fields(
        &mut self,
        job: &PrintJob,
        fields: &curva_document::fields::FieldContext,
    ) {
        let empty = empty_fields(&self.doc, &job.layouts, fields, &self.text);
        if !empty.is_empty() {
            let shown = self
                .text
                .render(&Message::with("done.print_empty", vec![empty.join("; ")]));
            self.processor.note(shown);
        }
    }
}

impl Curva {
    /// Puts on the command line the outcome of each print command that has ended. Those still running are looked at again
    /// a few times a second, so each job reports when it ends, whichever came first.
    pub(crate) fn report_prints(&mut self, ctx: &egui::Context) {
        let mut ended = Vec::new();
        self.prints.retain(|pending| match pending.done.try_recv() {
            Ok(outcome) => {
                ended.push((pending.pages, outcome));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
        });
        for (pages, outcome) in ended {
            let report = match outcome {
                Ok(()) => Message::with("done.print_printer", vec![pages.to_string()]),
                Err(error) => Message::with("error.print_failed", vec![error]),
            };
            let line = self.text.render(&report);
            self.processor.note(line);
        }
        if !self.prints.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }
}

/// A print command running on its own thread, and how many pages it prints.
pub(crate) struct PendingPrint {
    done: std::sync::mpsc::Receiver<Result<(), String>>,
    pages: usize,
}

impl PendingPrint {
    /// Starts the system's print command for the PDF at `shown`, on a thread of its own. Closing the app does not wait for it.
    fn start(shown: String, pages: usize) -> Self {
        let (sender, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(send_to_printer(&shown));
        });
        Self { done, pages }
    }
}

/// The message for a file that was written or not: the format's own, or a plain reason first when the write failed for one.
fn written(
    result: Result<curva_document::formats::Done, String>,
    file: &std::path::Path,
) -> Message {
    match result {
        Ok(done) => Message::with(done.key, done.args),
        Err(error) => write_failed(file, &error),
    }
}

/// A PDF that could not be written: a plain sentence naming the file, then the system's own words.
fn write_failed(file: &std::path::Path, system: &str) -> Message {
    let name = file.file_name().map_or_else(
        || file.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    match write_reason(file) {
        Some(key) => Message::with(key, vec![name, system.to_owned()]),
        None => Message::with("error.print_failed", vec![system.to_owned()]),
    }
}

/// The plain reason a file could not be written, with the same reasons as a failed save: a folder that is gone, a file
/// open in another program, a read-only folder, a full disk, a network folder that has gone away. `None` for any other.
fn write_reason(file: &std::path::Path) -> Option<&'static str> {
    if file
        .parent()
        .is_some_and(|dir| !dir.as_os_str().is_empty() && !dir.exists())
    {
        return Some("error.print_folder_gone");
    }
    let error = std::fs::OpenOptions::new().write(true).open(file).err()?;
    curva_document::save_problem_key(&error).map(|key| match key {
        curva_document::SAVE_IN_USE => "error.print_in_use",
        curva_document::SAVE_READ_ONLY => "error.print_read_only",
        curva_document::SAVE_DISK_FULL => "error.print_disk_full",
        _ => "error.print_network_lost",
    })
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
    let output = command.output().map_err(|e| e.to_string())?;
    queued(
        output.status.success(),
        &output.stderr,
        output.status.code(),
    )
}

/// Whether the system took the PDF for printing: its print command succeeded. Otherwise the error it wrote, or its exit
/// code when it wrote none.
fn queued(succeeded: bool, stderr: &[u8], code: Option<i32>) -> Result<(), String> {
    if succeeded {
        return Ok(());
    }
    let text = String::from_utf8_lossy(stderr).trim().to_owned();
    Err(if text.is_empty() {
        let code = code.map_or_else(|| "none".to_owned(), |code| code.to_string());
        format!("the print command stopped with code {code}")
    } else {
        text
    })
}

#[cfg(test)]
mod queued_tests {
    use super::queued;

    #[test]
    fn a_print_command_that_succeeds_has_queued_the_pdf() {
        assert_eq!(queued(true, b"", Some(0)), Ok(()));
    }

    #[test]
    fn a_failure_reports_what_the_command_wrote() {
        assert_eq!(
            queued(false, b"  No printer  \r\n", Some(1)),
            Err("No printer".to_owned())
        );
    }

    #[test]
    fn a_folder_that_is_gone_is_named_in_plain_words() {
        let file = std::env::temp_dir()
            .join("curva-no-such-folder-for-a-test")
            .join("A-101.pdf");
        assert_eq!(super::write_reason(&file), Some("error.print_folder_gone"));
    }

    #[test]
    fn a_silent_failure_reports_its_exit_code() {
        assert_eq!(
            queued(false, b"", Some(3)),
            Err("the print command stopped with code 3".to_owned())
        );
    }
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
