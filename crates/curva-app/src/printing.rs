//! Carrying out `Print` (spec `drawing-output.md` §1): layouts made into pages by the viewport,
//! written by the model's printing format (a PDF, from `curva-pdf`), then saved, or handed to the
//! system's print command. Printing goes through a PDF so no `unsafe` code is needed (decision
//! 0020, point 7). SVG drawings from `Export` are written by the model's drawing format.

use crate::*;
use curva_commands::{PrintJob, PrintTo};
use curva_document::drawing::Page;
use curva_document::formats::{Done, PageInfo, PageWriter};
use std::path::Path;

impl Curva {
    /// Makes the job's pages and sends them where it asks, reporting on the command line.
    pub(crate) fn print(&mut self, job: &PrintJob) {
        let fields = curva_document::fields::FieldContext::now(self.doc.path());
        let colour = if job.black {
            curva_viewport::print::PrintColour::Black
        } else {
            curva_viewport::print::PrintColour::Display
        };
        let mut drawings = Vec::new();
        let mut printed_ids = Vec::new();
        let mut skipped = 0;
        for id in &job.layouts {
            let left_out = self.doc.details_left_out(*id);
            if left_out > 0 {
                let line = self.text.render(&Message::with(
                    "error.print_detail_skipped",
                    vec![left_out.to_string(), self.sheet_file_name(*id)],
                ));
                self.processor.note(line);
            }
            match curva_viewport::print::layout_drawing(&self.doc, *id, &fields, colour) {
                Some(drawing) => {
                    drawings.push((self.sheet_file_name(*id), drawing));
                    printed_ids.push(*id);
                }
                None => skipped += 1,
            }
        }
        if skipped > 0 {
            let line = self.text.render(&Message::with(
                "error.print_skipped",
                vec![skipped.to_string()],
            ));
            self.processor.note(line);
        }
        if drawings.is_empty() {
            let line = self.text.render(&Message::new("error.print_nothing"));
            self.processor.note(line);
            return;
        }
        let mut unhatched: Vec<String> = drawings
            .iter()
            .flat_map(|(_, drawing)| drawing.unhatched.iter().cloned())
            .collect();
        unhatched.sort();
        unhatched.dedup();
        self.notice_unhatched(&unhatched);
        let names: Vec<String> = drawings.iter().map(|(name, _)| name.clone()).collect();
        let pages: Vec<Page> = drawings
            .into_iter()
            .map(|(_, drawing)| drawing.page)
            .collect();
        let info = self.doc.page_info();
        let formats = std::sync::Arc::clone(self.doc.formats());
        let printer = formats.all().iter().find_map(|f| f.print);
        // Each arm gives its report, or None when the report comes later (a print command's outcome).
        let report: Option<Message> = match &job.to {
            PrintTo::Svg(path) => Some(match formats.all().iter().find_map(|f| f.drawing) {
                Some(write) => save(write, &pages, path, &info),
                None => Message::new("error.print_no_format"),
            }),
            PrintTo::Sheets(path) => {
                Some(match self.write_sheets_file(job, path, &fields, colour) {
                    Ok(message) => message,
                    Err(error) => failed(error),
                })
            }
            PrintTo::Pdf(path) => Some(match printer {
                Some(write) => save(write, &pages, path, &info),
                None => Message::new("error.print_no_format"),
            }),
            PrintTo::PdfEachSheet(folder) => Some(match printer {
                Some(write) => match write_each_sheet(write, &names, &pages, folder, &info) {
                    Ok(count) => {
                        Message::with("done.print_each", vec![count.to_string(), folder.clone()])
                    }
                    Err(error) => write_failure(&error, None),
                },
                None => Message::new("error.print_no_format"),
            }),
            PrintTo::Printer => match printer {
                Some(write) => self.print_to_printer(write, &pages, &info),
                None => Some(Message::new("error.print_no_format")),
            },
        };
        // The sheets sent to a PDF or the printer are recorded as printed, so a later print can take only the
        // sheets changed since, unless the write failed. (A print command's send that fails later is not seen here.)
        let written = report.as_ref().is_none_or(|m| !m.key.starts_with("error."));
        if written
            && matches!(
                job.to,
                PrintTo::Pdf(_) | PrintTo::PdfEachSheet(_) | PrintTo::Printer
            )
        {
            for id in printed_ids {
                self.doc.mark_sheet_printed(id);
            }
        }
        if let Some(report) = report {
            let line = self.text.render(&report);
            self.processor.note(line);
        }
        self.note_empty_fields(job, &fields);
    }

    /// Sends the pages to the system's printer: the PDF is written to a file of its own for this print, and the
    /// send runs on a thread of its own, so the command line reports how it ended. A write that fails is reported
    /// at once, and the send's report comes later (None here).
    fn print_to_printer(
        &mut self,
        write: PageWriter,
        pages: &[Page],
        info: &PageInfo,
    ) -> Option<Message> {
        clear_old_print_files();
        // A name of its own for each print, so a print still being sent is not overwritten by the next.
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        let file =
            std::env::temp_dir().join(format!("curva-print-{}-{stamp}.pdf", std::process::id()));
        let shown = file.display().to_string();
        if let Err(error) = write_beside(write, pages, &file, &shown, info) {
            return Some(write_failure(&error, Some(&file)));
        }
        self.prints.push(PendingPrint::start(shown, pages.len()));
        None
    }

    /// Said after the print, and never stops it: the fields on the sheets that show ####.
    fn note_empty_fields(&mut self, job: &PrintJob, fields: &curva_document::fields::FieldContext) {
        let empty = empty_fields(&self.doc, &job.layouts, fields, &self.text);
        if !empty.is_empty() {
            let shown = self
                .text
                .render(&Message::with("done.print_empty", vec![empty.join("; ")]));
            self.processor.note(shown);
        }
    }

    /// Puts on the command line the outcome of each print that has ended. Those still being sent are looked at
    /// again a few times a second, so each reports when it ends, whichever came first.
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
                Ok(()) => Message::with("done.print_handed", vec![pages.to_string()]),
                Err(error) => {
                    eprintln!("could not start printing: {error}");
                    Message::new("error.print_printer")
                }
            };
            let line = self.text.render(&report);
            self.processor.note(line);
        }
        if !self.prints.is_empty() {
            ctx.request_repaint_after(crate::ui_kit::PRINT_POLL);
        }
    }

    /// Writes the job's layouts to one DXF or DWG file, one sheet each, and says what it wrote.
    fn write_sheets_file(
        &self,
        job: &PrintJob,
        path: &str,
        fields: &curva_document::fields::FieldContext,
        colour: curva_viewport::print::PrintColour,
    ) -> Result<Message, String> {
        let sheets: Vec<_> = job
            .layouts
            .iter()
            .filter_map(|id| crate::sheet_export::sheet_of_layout(&self.doc, *id, fields, colour))
            .collect();
        // The DWG version the Export command remembered; the first version when none is.
        let version = self
            .doc
            .remembered(curva_formats::DWG_VERSION_KEY)
            .and_then(curva_formats::DwgVersion::from_index)
            .unwrap_or_default();
        crate::sheet_export::write_sheets(&sheets, std::path::Path::new(path), version)?;
        Ok(Message::with(
            "done.print_sheets",
            vec![sheets.len().to_string(), path.to_owned()],
        ))
    }

    /// The file name of a sheet's PDF: its number and its name, with the characters a file name
    /// cannot hold made into dashes.
    pub(crate) fn sheet_file_name(&self, id: u64) -> String {
        let Some(index) = self.doc.layouts().iter().position(|l| l.id == id) else {
            return String::from("sheet");
        };
        let sheet = &self.doc.layouts()[index];
        let fallback = crate::sheets::layout_title(&self.text, sheet, index);
        file_name_of(sheet.number().unwrap_or(""), &sheet.name, &fallback)
    }

    /// The file names the sheets print to, each as a print of them would name it.
    pub(crate) fn sheet_pdf_names(&self, ids: &[u64]) -> Vec<String> {
        let mut used: Vec<String> = Vec::new();
        for id in ids {
            let name = unused_name(&self.sheet_file_name(*id), &used);
            used.push(name);
        }
        used
    }
}

/// Writes a print's pages to `path`: first beside it, then over it, so a PDF that is already there stays
/// whole when the write fails.
fn save(write: PageWriter, pages: &[Page], path: &str, info: &PageInfo) -> Message {
    match write_beside(write, pages, Path::new(path), path, info) {
        Ok(done) => Message::with(done.key, done.args),
        Err(error) => write_failure(&error, Some(Path::new(path))),
    }
}

/// Writes `pages` to a temporary file beside `file`, then renames it over `file`. The temporary file is
/// removed when either step fails.
fn write_beside(
    write: PageWriter,
    pages: &[Page],
    file: &Path,
    shown: &str,
    info: &PageInfo,
) -> Result<Done, String> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let part = file.with_file_name(format!("{name}.part"));
    let done = write(pages, &part, shown, info).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })?;
    std::fs::rename(&part, file).map_err(|error| {
        let _ = std::fs::remove_file(&part);
        error.to_string()
    })?;
    Ok(done)
}

/// The message for a print that failed to write. The system's own words go to the log, and the
/// command line says what to do. When the file's folder is gone, the message names it in plain words.
fn write_failure(raw: &str, at: Option<&Path>) -> Message {
    eprintln!("print failed: {raw}");
    if let Some(file) = at {
        if let Some(key) = write_reason(file) {
            return Message::with(key, vec![file.display().to_string(), raw.to_owned()]);
        }
    }
    Message::new(failure_key(raw))
}

/// The reason a write cannot succeed that is known from the path alone: its folder does not exist.
fn write_reason(file: &Path) -> Option<&'static str> {
    let folder = file.parent()?;
    (!folder.as_os_str().is_empty() && !folder.exists()).then_some("error.print_folder_gone")
}

/// The message for a print that could not be made, with the reason.
fn failed(error: String) -> Message {
    Message::with("error.print_failed", vec![error])
}

/// The text key for a failed write, by its kind: a file open in another program, or any other write.
fn failure_key(raw: &str) -> &'static str {
    let lower = raw.to_lowercase();
    let open_elsewhere = lower.contains("os error 32")
        || lower.contains("os error 33")
        || lower.contains("being used by another process");
    if open_elsewhere {
        "error.print_file_open"
    } else {
        "error.print_file_write"
    }
}

/// A print sent on a thread of its own, and how many pages it prints. Its outcome is reported when it ends.
pub(crate) struct PendingPrint {
    done: std::sync::mpsc::Receiver<Result<(), String>>,
    pages: usize,
}

impl PendingPrint {
    /// Starts sending the PDF at `shown` to the printer, on a thread of its own. Closing the app does not wait for it.
    fn start(shown: String, pages: usize) -> Self {
        let (sender, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(send_to_printer(&shown));
        });
        Self { done, pages }
    }
}

/// Removes the PDFs that earlier prints left in the temporary folder. A file that is still in use is kept.
pub(crate) fn clear_old_print_files() {
    clear_old_print_files_in(&std::env::temp_dir());
}

/// As [`clear_old_print_files`], in `folder`.
fn clear_old_print_files_in(folder: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("curva-print-") && name.ends_with(".pdf") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Writes each page as its own PDF in `folder`, named as in `names`, a name repeated getting a
/// number after it, and titled as in `info` with that name after it. Returns how many were written, or the first error.
fn write_each_sheet(
    write: PageWriter,
    names: &[String],
    pages: &[Page],
    folder: &str,
    info: &PageInfo,
) -> Result<usize, String> {
    let folder = Path::new(folder);
    let mut used: Vec<String> = Vec::new();
    for (name, page) in names.iter().zip(pages) {
        let name = unused_name(name, &used);
        let file = folder.join(format!("{name}.pdf"));
        let shown = file.display().to_string();
        let title = [info.title.as_str(), name.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let info = PageInfo {
            title,
            ..info.clone()
        };
        write_beside(write, std::slice::from_ref(page), &file, &shown, &info)?;
        used.push(name);
    }
    Ok(used.len())
}

/// `name`, or `name 2`, `name 3` and so on when it is taken already.
/// Capitals make no difference, as in a Windows folder.
fn unused_name(name: &str, used: &[String]) -> String {
    let taken = |name: &str| used.iter().any(|u| u.to_lowercase() == name.to_lowercase());
    if !taken(name) {
        return name.to_owned();
    }
    (2..)
        .map(|n| format!("{name} {n}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_default()
}

/// A sheet's file name: its number and its name joined by a space, or `fallback` when both are empty. A character a file
/// name cannot hold, or a control character, becomes a dash; trailing dots and spaces are dropped, as Windows drops them.
fn file_name_of(number: &str, name: &str, fallback: &str) -> String {
    let parts: Vec<&str> = [number, name]
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let joined = if parts.is_empty() {
        fallback.to_owned()
    } else {
        parts.join(" ")
    };
    let clean: String = joined
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let trimmed = clean.trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        String::from("sheet")
    } else {
        trimmed.to_owned()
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
    // Waits for the command, as it runs on the print's own thread: whether the system took the PDF is its exit status.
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
mod name_tests {
    use super::{unused_name, write_each_sheet};
    use curva_document::{
        drawing::Page,
        formats::{Done, PageInfo},
    };

    /// Reports what it was told about the file instead of writing it.
    fn told(_: &[Page], _: &std::path::Path, _: &str, info: &PageInfo) -> Result<Done, String> {
        Err(format!("{}|{}|{}", info.title, info.author, info.subject))
    }

    #[test]
    fn a_file_for_each_sheet_says_the_project_and_the_sheet() {
        let info = PageInfo {
            title: "Harbour Library".to_owned(),
            author: "Studio".to_owned(),
            subject: "Tender".to_owned(),
        };
        let pages = [Page {
            name: "A-101 Plan".to_owned(),
            size: [420.0, 297.0],
            marks: Vec::new(),
        }];
        let name = ["A-101 Plan".to_owned()];
        let said = |info: &PageInfo| write_each_sheet(told, &name, &pages, ".", info).unwrap_err();
        assert_eq!(said(&info), "Harbour Library, A-101 Plan|Studio|Tender");
        assert_eq!(said(&PageInfo::default()), "A-101 Plan||");
    }

    #[test]
    fn a_repeated_sheet_name_gets_a_number_after_it() {
        assert_eq!(unused_name("A-101 Plan", &[]), "A-101 Plan");
        let used = vec!["A-101 Plan".to_owned()];
        assert_eq!(unused_name("A-101 Plan", &used), "A-101 Plan 2");
        assert_eq!(unused_name("a-101 plan", &used), "a-101 plan 2");
    }
}

#[cfg(test)]
mod message_tests {
    /// The messages a print can give without writing anything are in the English text: a sheet left out,
    /// nothing to print, and no format to print with.
    #[test]
    fn a_print_that_writes_nothing_says_why_in_the_text() {
        let text = include_str!("../../curva-commands/locales/en.txt");
        for key in [
            "error.print_skipped",
            "error.print_nothing",
            "error.print_no_format",
        ] {
            assert!(
                text.lines()
                    .any(|line| line.starts_with(&format!("{key} = "))),
                "{key} is not in en.txt"
            );
        }
    }
}

#[cfg(test)]
mod failure_tests {
    use super::failure_key;

    #[test]
    fn a_pdf_open_in_another_program_is_named_as_such() {
        let sharing = "The process cannot access the file because it is being used by another process. (os error 32)";
        assert_eq!(failure_key(sharing), "error.print_file_open");
        assert_eq!(failure_key("os error 33"), "error.print_file_open");
    }

    #[test]
    fn any_other_failure_says_the_file_could_not_be_written() {
        assert_eq!(
            failure_key("Access is denied. (os error 5)"),
            "error.print_file_write"
        );
        assert_eq!(failure_key("no space left"), "error.print_file_write");
    }
}

#[cfg(test)]
mod write_tests {
    use super::*;
    use curva_document::drawing::Page;
    use curva_document::formats::{Done, PageInfo};

    fn folder(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("curva-print-test-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A writer that writes `text`, then fails when `fail` is set.
    fn writer_of(text: &'static str, fail: bool) -> PageWriter {
        // The writer is a plain function, so the cases are told apart by the text it writes.
        match (text, fail) {
            ("new", false) => |_, path, _, _| {
                std::fs::write(path, "new").map_err(|e| e.to_string())?;
                Ok(Done {
                    key: "done.print",
                    args: Vec::new(),
                })
            },
            _ => |_, path, _, _| {
                std::fs::write(path, "half").map_err(|e| e.to_string())?;
                Err("No space left on device (os error 28)".to_owned())
            },
        }
    }

    #[test]
    fn a_failed_print_leaves_the_pdf_that_was_there() {
        let dir = folder("keep");
        let file = dir.join("plan.pdf");
        std::fs::write(&file, "old").unwrap();
        let result = write_beside(
            writer_of("half", true),
            &[] as &[Page],
            &file,
            "plan.pdf",
            &PageInfo::default(),
        );
        assert!(result.is_err());
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "old",
            "the old PDF is whole"
        );
        assert!(
            !dir.join("plan.pdf.part").exists(),
            "no half-written copy is left"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_good_print_replaces_the_pdf_and_leaves_no_part() {
        let dir = folder("replace");
        let file = dir.join("plan.pdf");
        std::fs::write(&file, "old").unwrap();
        write_beside(
            writer_of("new", false),
            &[] as &[Page],
            &file,
            "plan.pdf",
            &PageInfo::default(),
        )
        .unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        assert!(!dir.join("plan.pdf.part").exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_pdf_open_in_another_program_says_so() {
        assert_eq!(
            failure_key("The process cannot access the file (os error 32)"),
            "error.print_file_open"
        );
        assert_eq!(
            failure_key("No space left on device (os error 28)"),
            "error.print_file_write"
        );
    }

    #[test]
    fn a_print_into_a_folder_that_is_not_there_says_the_file_cannot_be_written() {
        let dir = folder("missing");
        let file = dir.join("no-such-folder").join("plan.pdf");
        let result = write_beside(
            writer_of("new", false),
            &[] as &[Page],
            &file,
            "plan.pdf",
            &PageInfo::default(),
        );
        let error = result.expect_err("the folder is not there");
        assert_eq!(failure_key(&error), "error.print_file_write");
        assert!(!file.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn old_print_files_are_cleared_and_other_files_are_kept() {
        let dir = std::env::temp_dir().join(format!("curva-clear-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = dir.join("curva-print-1.pdf");
        let keep = dir.join("plan.pdf");
        std::fs::write(&old, "x").unwrap();
        std::fs::write(&keep, "y").unwrap();
        clear_old_print_files_in(&dir);
        assert!(!old.exists());
        assert!(keep.exists());
        std::fs::remove_dir_all(&dir).ok();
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

#[cfg(test)]
mod set_tests {
    use super::{file_name_of, unused_name};
    use curva_document::{Document, fields::FieldContext, layouts::paper_size};
    use curva_viewport::print::{PrintColour, layout_drawing};

    #[test]
    fn a_sheet_file_is_named_by_its_number_and_name() {
        assert_eq!(
            file_name_of("A-101", "Plan Level 0", "Sheet 1"),
            "A-101 Plan Level 0"
        );
        assert_eq!(file_name_of("", "Plan Level 0", "Sheet 1"), "Plan Level 0");
        assert_eq!(file_name_of("", "", "Sheet 1"), "Sheet 1");
        assert_eq!(file_name_of("  A-101 ", " Plan ", "x"), "A-101 Plan");
    }

    #[test]
    fn characters_a_file_name_cannot_hold_become_dashes() {
        assert_eq!(
            file_name_of("A/101", "Plan: Level 0?", "x"),
            "A-101 Plan- Level 0-"
        );
        assert_eq!(file_name_of("", "a|b\"c<d>e*f\\g", "x"), "a-b-c-d-e-f-g");
        assert_eq!(file_name_of("", "Plan\tLevel", "x"), "Plan-Level");
        assert_eq!(file_name_of("", "Notes...", "x"), "Notes");
        assert_eq!(file_name_of("", "...", "x"), "sheet");
    }

    #[test]
    fn a_clashing_sheet_name_takes_a_numeric_suffix() {
        let first = file_name_of("A-101", "Plan", "x");
        let used = vec![first.clone()];
        assert_eq!(
            unused_name(&file_name_of("A-101", "plan", "x"), &used),
            "A-101 plan 2"
        );
        let used = vec![first, "A-101 Plan 2".to_owned()];
        assert_eq!(unused_name("A-101 Plan", &used), "A-101 Plan 3");
    }

    #[test]
    fn each_page_of_a_set_takes_its_own_sheets_size() {
        let mut doc = Document::default();
        let first = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        let second = doc.add_layout("Section".to_owned(), paper_size("A3").unwrap(), true);
        let third = doc.add_layout("Schedule".to_owned(), paper_size("A4").unwrap(), true);
        let fields = FieldContext::now(None);
        let sizes: Vec<[f64; 2]> = [first, second, third]
            .into_iter()
            .map(|id| {
                layout_drawing(&doc, id, &fields, PrintColour::Display)
                    .unwrap()
                    .page
                    .size
            })
            .collect();
        assert_eq!(sizes, vec![[420.0, 297.0], [420.0, 297.0], [297.0, 210.0]]);
    }
}
