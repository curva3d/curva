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
        let colour = print_colour(job.colour);
        let mut drawings = Vec::new();
        // Each page drawn, with the fingerprint it prints under, in the same order.
        let mut stamps: Vec<(u64, u64)> = Vec::new();
        let mut skipped = 0;
        for id in &job.layouts {
            let Some(fingerprint) = sheet_fingerprint(&self.doc, *id, colour, job.output) else {
                skipped += 1;
                continue;
            };
            // Changed only leaves out a sheet whose page is as its last print recorded it.
            if job.changed_only && !self.doc.print_fingerprint_differs(*id, fingerprint) {
                continue;
            }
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
                    stamps.push((*id, fingerprint));
                }
                None => skipped += 1,
            }
        }
        self.note_skipped(skipped);
        if drawings.is_empty() {
            // Nothing is left out for a missing page, so every sheet was left out as unchanged.
            let key = if job.changed_only && skipped == 0 {
                "done.print_unchanged"
            } else {
                "error.print_nothing"
            };
            let line = self.text.render(&Message::new(key));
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
            .map(|(_, drawing)| fit_output(drawing.page, job.output))
            .collect();
        let report = self.send_pages(job, &fields, &pages, &names, &stamps);
        let line = self.text.render(&report);
        self.processor.note(line);
        self.note_dots_left_out();
    }

    /// Sends the pages where the job asks, and says what happened: to the printer, a PDF, a DXF or
    /// SVG file, or a sheets file.
    fn send_pages(
        &mut self,
        job: &PrintJob,
        fields: &curva_document::fields::FieldContext,
        pages: &[Page],
        names: &[String],
        stamps: &[(u64, u64)],
    ) -> Message {
        let colour = print_colour(job.colour);
        let info = self.doc.page_info();
        let formats = std::sync::Arc::clone(self.doc.formats());
        let printer = formats.all().iter().find_map(|f| f.print);
        match &job.to {
            PrintTo::Svg(path) => match formats.all().iter().find_map(|f| f.drawing) {
                Some(write) => done_message(save(write, pages, path, &info)),
                None => Message::new("error.print_no_format"),
            },
            PrintTo::Sheets(path) => match self.write_sheets_file(job, path, fields, colour) {
                Ok(message) => message,
                Err(error) => failed(error),
            },
            PrintTo::Pdf(path) => match printer {
                Some(write) => {
                    done_message(save_pdf(&mut self.doc, write, pages, path, &info, stamps))
                }
                None => Message::new("error.print_no_format"),
            },
            PrintTo::PdfEachSheet(folder) => match printer {
                Some(write) => {
                    let mut written = Vec::new();
                    let result = write_each_sheet(write, names, pages, folder, &info, &mut written);
                    // Only the sheets whose PDFs were written are recorded, even when a later one failed.
                    let picked: Vec<(u64, u64)> = written
                        .iter()
                        .filter_map(|index| stamps.get(*index).copied())
                        .collect();
                    record_printed(&mut self.doc, &picked);
                    match result {
                        Ok(count) => Message::with(
                            "done.print_each",
                            vec![count.to_string(), folder.clone()],
                        ),
                        Err(error) => write_failure(&error),
                    }
                }
                None => Message::new("error.print_no_format"),
            },
            PrintTo::Printer => match printer {
                Some(write) => match print_to_printer(write, pages, &info) {
                    Ok(message) => {
                        record_printed(&mut self.doc, stamps);
                        message
                    }
                    Err(message) => message,
                },
                None => Message::new("error.print_no_format"),
            },
        }
    }

    /// Says how many sheets a print left out, when any.
    fn note_skipped(&mut self, skipped: usize) {
        if skipped > 0 {
            let line = self.text.render(&Message::with(
                "error.print_skipped",
                vec![skipped.to_string()],
            ));
            self.processor.note(line);
        }
    }

    /// Dots are labels for the screen only: no page, PDF, SVG or sheet DXF or DWG carries them.
    /// Says so when the job leaves any out, rather than let the sheet differ from the screen.
    fn note_dots_left_out(&mut self) {
        let dots = dots_left_out(&self.doc);
        if dots > 0 {
            let line = self.text.render(&Message::with(
                "done.print_dots_left_out",
                vec![dots.to_string()],
            ));
            self.processor.note(line);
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
        let parts: Vec<&str> = [sheet.number().unwrap_or(""), sheet.name.as_str()]
            .into_iter()
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        let name = if parts.is_empty() {
            crate::sheets::layout_title(&self.text, sheet, index)
        } else {
            parts.join(" ")
        };
        name.chars()
            .map(|c| if "<>:\"/\\|?*".contains(c) { '-' } else { c })
            .collect()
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
fn save(write: PageWriter, pages: &[Page], path: &str, info: &PageInfo) -> Result<Done, String> {
    write_beside(write, pages, Path::new(path), path, info)
}

/// The message for a write that returned `result`: what it says it wrote, or why it failed.
fn done_message(result: Result<Done, String>) -> Message {
    match result {
        Ok(done) => Message::with(done.key, done.args),
        Err(error) => write_failure(&error),
    }
}

/// Writes a print's pages to the PDF at `path`. Only once the PDF is on disk is each sheet's
/// fingerprint recorded in the sheet, so a write that fails leaves every sheet changed.
fn save_pdf(
    doc: &mut curva_document::Document,
    write: PageWriter,
    pages: &[Page],
    path: &str,
    info: &PageInfo,
    stamps: &[(u64, u64)],
) -> Result<Done, String> {
    let done = save(write, pages, path, info)?;
    record_printed(doc, stamps);
    Ok(done)
}

/// Records each sheet's fingerprint as its print's. Called only once that sheet's PDF is written.
fn record_printed(doc: &mut curva_document::Document, stamps: &[(u64, u64)]) {
    for (id, fingerprint) in stamps {
        doc.record_print_fingerprint(*id, *fingerprint);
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
/// command line says what to do.
fn write_failure(raw: &str) -> Message {
    eprintln!("print failed: {raw}");
    Message::new(failure_key(raw))
}

/// The text key for a failed write, by its kind: a file open in another program, or any other write.
/// The message for a print that could not be made, with the reason.
fn failed(error: String) -> Message {
    Message::with("error.print_failed", vec![error])
}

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

/// Sends the pages to the system's printer: the PDF is written in the temporary folder, and the old
/// ones from earlier prints are removed first, since the viewer may still have needed them.
/// `Ok` with the message once the system has the PDF; `Err` with the message when it was not written or not sent.
fn print_to_printer(
    write: PageWriter,
    pages: &[Page],
    info: &PageInfo,
) -> Result<Message, Message> {
    clear_old_print_files();
    let file = std::env::temp_dir().join(format!("curva-print-{}.pdf", std::process::id()));
    let shown = file.display().to_string();
    if let Err(error) = write_beside(write, pages, &file, &shown, info) {
        return Err(write_failure(&error));
    }
    match send_to_printer(&shown) {
        Ok(()) => Ok(Message::with(
            "done.print_handed",
            vec![pages.len().to_string()],
        )),
        Err(error) => {
            eprintln!("could not start printing: {error}");
            Err(Message::new("error.print_printer"))
        }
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
/// The index of each page written is pushed to `written`, so a failure still says which PDFs are on disk.
fn write_each_sheet(
    write: PageWriter,
    names: &[String],
    pages: &[Page],
    folder: &str,
    info: &PageInfo,
    written: &mut Vec<usize>,
) -> Result<usize, String> {
    let folder = Path::new(folder);
    let mut used: Vec<String> = Vec::new();
    for (index, (name, page)) in names.iter().zip(pages).enumerate() {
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
        written.push(index);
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

/// The colours a job prints in, as the page drawing takes them.
pub(crate) fn print_colour(
    colour: curva_commands::JobColour,
) -> curva_viewport::print::PrintColour {
    use curva_commands::JobColour;
    use curva_viewport::print::PrintColour;
    match colour {
        JobColour::Colour => PrintColour::Display,
        JobColour::Grey => PrintColour::Grey,
        JobColour::Black => PrintColour::Black,
    }
}

/// The page as the job's output size makes it: fitted to the chosen paper, or as it is.
fn fit_output(
    page: curva_document::drawing::Page,
    output: curva_commands::PrintOutput,
) -> curva_document::drawing::Page {
    match output.paper {
        Some(paper) => {
            let mm = paper.size.map(|side| side * paper.unit.millimetres());
            curva_viewport::print::fit_page(&page, mm, output.scale_widths)
        }
        None => page,
    }
}

/// The fields a sheet's fingerprint is made with: the file's name, but no clock. A date on a sheet
/// shows as of the print, so it is left out of what makes a sheet changed.
fn fingerprint_fields(doc: &curva_document::Document) -> curva_document::fields::FieldContext {
    curva_document::fields::FieldContext {
        file: doc.path().map(Path::to_path_buf),
        saved: None,
        now: None,
    }
}

/// The page a sheet prints as with the job's output size, as the fingerprint sees it; `None` when
/// there is no such sheet.
pub(crate) fn sheet_page(
    doc: &curva_document::Document,
    layout: u64,
    colour: curva_viewport::print::PrintColour,
    output: curva_commands::PrintOutput,
) -> Option<Page> {
    let drawing =
        curva_viewport::print::layout_drawing(doc, layout, &fingerprint_fields(doc), colour)?;
    Some(fit_output(drawing.page, output))
}

/// The fingerprint of a sheet's page as a print would make it now; `None` when there is no such sheet.
pub(crate) fn sheet_fingerprint(
    doc: &curva_document::Document,
    layout: u64,
    colour: curva_viewport::print::PrintColour,
    output: curva_commands::PrintOutput,
) -> Option<u64> {
    sheet_page(doc, layout, colour, output)
        .map(|page| curva_document::print_fingerprint::page_fingerprint(&page))
}

/// The layouts whose page differs from the one their last print recorded, in the order given. A
/// sheet with no page cannot print, so it is not counted.
pub(crate) fn changed_sheets(
    doc: &curva_document::Document,
    layouts: &[u64],
    colour: curva_viewport::print::PrintColour,
    output: curva_commands::PrintOutput,
) -> Vec<u64> {
    layouts
        .iter()
        .copied()
        .filter(|id| {
            sheet_fingerprint(doc, *id, colour, output)
                .is_some_and(|fingerprint| doc.print_fingerprint_differs(*id, fingerprint))
        })
        .collect()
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
        let said = |info: &PageInfo| {
            write_each_sheet(told, &name, &pages, ".", info, &mut Vec::new()).unwrap_err()
        };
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

/// How many dots the drawing holds. Each one shows on every pane but prints on none.
pub(crate) fn dots_left_out(doc: &curva_document::Document) -> usize {
    doc.state()
        .objects
        .iter()
        .filter(|object| {
            matches!(
                object.shape,
                Shape::Annotation(curva_document::annotation::Annotation::Dot(_))
            )
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::dots_left_out;
    use curva_document::annotation::{Annotation, Dot, Text, TextAlign};
    use curva_document::{Document, Shape};

    #[test]
    fn a_drawing_says_how_many_dots_a_print_leaves_out() {
        let mut doc = Document::default();
        assert_eq!(dots_left_out(&doc), 0);
        doc.add_annotation(Annotation::Dot(Dot {
            at: [0.0, 0.0, 0.0],
            content: "P1".to_owned(),
            secondary: String::new(),
            height: Dot::usual_height(),
            font: None,
        }));
        doc.add_annotation(Annotation::Text(Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: "Kitchen".to_owned(),
            origin: [0.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 3.5,
            font: None,
            align: TextAlign::Left,
            style: 0,
        }));
        assert_eq!(
            dots_left_out(&doc),
            1,
            "only the dot is left out, not the text"
        );
        assert!(matches!(
            doc.state().objects[0].shape,
            Shape::Annotation(Annotation::Dot(_))
        ));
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

    /// A note on the sheet, as a line of text the page draws.
    fn note(content: &str) -> curva_document::annotation::Annotation {
        use curva_document::annotation::{Annotation, Text, TextAlign};
        Annotation::Text(Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: content.to_owned(),
            origin: [0.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 3.5,
            font: None,
            align: TextAlign::Left,
            style: 0,
        })
    }

    /// A model with a plan and a section sheet, both A3, and nothing on them yet.
    fn two_sheets() -> (curva_document::Document, u64, u64) {
        let mut doc = curva_document::Document::default();
        let paper = curva_document::layouts::paper_size("A3").unwrap();
        let plan = doc.add_layout("Plan".to_owned(), paper, true);
        let section = doc.add_layout("Section".to_owned(), paper, true);
        doc.set_space(Some(plan));
        doc.add_annotation(note("Kitchen"));
        doc.set_space(Some(section));
        doc.add_annotation(note("Section A"));
        (doc, plan, section)
    }

    fn colour() -> curva_viewport::print::PrintColour {
        curva_viewport::print::PrintColour::Display
    }

    #[test]
    fn a_sheet_never_printed_is_changed() {
        let (doc, plan, _) = two_sheets();
        let fingerprint =
            sheet_fingerprint(&doc, plan, colour(), Default::default()).expect("a page");
        assert!(doc.print_fingerprint_differs(plan, fingerprint));
    }

    #[test]
    fn a_printed_sheet_is_unchanged_until_an_edit_changes_it() {
        let (mut doc, plan, section) = two_sheets();
        let output = curva_commands::PrintOutput::default();
        let stamps = [plan, section].map(|id| {
            (
                id,
                sheet_fingerprint(&doc, id, colour(), output).expect("a page"),
            )
        });
        let pages: Vec<Page> = [plan, section]
            .iter()
            .map(|id| sheet_page(&doc, *id, colour(), output).expect("a page"))
            .collect();
        let dir = folder("printed");
        let file = dir.join("sheets.pdf");
        save_pdf(
            &mut doc,
            writer_of("new", false),
            &pages,
            &file.display().to_string(),
            &PageInfo::default(),
            &stamps,
        )
        .expect("the PDF is written");
        assert!(!doc.print_fingerprint_differs(plan, stamps[0].1));
        assert!(!doc.print_fingerprint_differs(section, stamps[1].1));
        // An edit to the plan changes the plan's page, and not the section's.
        doc.set_space(Some(plan));
        doc.add_annotation(note("Revised"));
        let now = sheet_fingerprint(&doc, plan, colour(), output).expect("a page");
        assert!(doc.print_fingerprint_differs(plan, now), "the plan changed");
        let beside = sheet_fingerprint(&doc, section, colour(), output).expect("a page");
        assert!(
            !doc.print_fingerprint_differs(section, beside),
            "the section did not"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_print_date_is_on_the_page_but_not_in_the_fingerprint() {
        let mut doc = curva_document::Document::default();
        let paper = curva_document::layouts::paper_size("A3").unwrap();
        let plan = doc.add_layout("Plan".to_owned(), paper, true);
        doc.set_space(Some(plan));
        doc.add_annotation(note("%<Date(\"yyyy\")>%"));
        let output = curva_commands::PrintOutput::default();
        let clocked = curva_document::fields::FieldContext::now(None);
        let printed =
            curva_viewport::print::layout_drawing(&doc, plan, &clocked, colour()).expect("a page");
        let quiet = curva_document::fields::FieldContext {
            file: None,
            saved: None,
            now: None,
        };
        let unclocked =
            curva_viewport::print::layout_drawing(&doc, plan, &quiet, colour()).expect("a page");
        assert_ne!(printed.page, unclocked.page, "the print shows the date");
        assert_eq!(
            sheet_fingerprint(&doc, plan, colour(), output),
            Some(curva_document::print_fingerprint::page_fingerprint(
                &unclocked.page
            )),
            "the fingerprint is made without the date"
        );
    }

    #[test]
    fn a_fingerprint_is_stored_only_once_the_pdf_is_written() {
        let (mut doc, plan, _) = two_sheets();
        let output = curva_commands::PrintOutput::default();
        let stamp = sheet_fingerprint(&doc, plan, colour(), output).expect("a page");
        let pages = [sheet_page(&doc, plan, colour(), output).expect("a page")];
        let dir = folder("unwritten");
        let file = dir.join("plan.pdf");
        let failed = save_pdf(
            &mut doc,
            writer_of("half", true),
            &pages,
            &file.display().to_string(),
            &PageInfo::default(),
            &[(plan, stamp)],
        );
        assert!(failed.is_err());
        assert!(
            doc.print_fingerprint_differs(plan, stamp),
            "a write that failed leaves the sheet changed"
        );
        let written = save_pdf(
            &mut doc,
            writer_of("new", false),
            &pages,
            &file.display().to_string(),
            &PageInfo::default(),
            &[(plan, stamp)],
        );
        assert!(written.is_ok());
        assert!(!doc.print_fingerprint_differs(plan, stamp));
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
