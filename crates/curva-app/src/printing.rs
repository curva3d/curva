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
                    let fixed = self
                        .doc
                        .layouts()
                        .iter()
                        .any(|l| l.id == *id && l.details.iter().any(|d| d.scale.is_some()));
                    drawings.push((self.sheet_file_name(*id), drawing, fixed));
                }
                None => skipped += 1,
            }
        }
        self.note_skipped(skipped);
        if drawings.is_empty() {
            let line = self.text.render(&Message::new("error.print_nothing"));
            self.processor.note(line);
            return;
        }
        let mut unhatched: Vec<String> = drawings
            .iter()
            .flat_map(|(_, drawing, _)| drawing.unhatched.iter().cloned())
            .collect();
        unhatched.sort();
        unhatched.dedup();
        self.notice_unhatched(&unhatched);
        let names: Vec<String> = drawings.iter().map(|(name, _, _)| name.clone()).collect();
        let pages = self.fitted_pages(drawings, job.output);
        let info = self.doc.page_info();
        let formats = std::sync::Arc::clone(self.doc.formats());
        let printer = formats.all().iter().find_map(|f| f.print);
        let report = match &job.to {
            PrintTo::Svg(path) => match formats.all().iter().find_map(|f| f.drawing) {
                Some(write) => save(write, &pages, path, &info),
                None => Message::new("error.print_no_format"),
            },
            PrintTo::Sheets(path) => match self.write_sheets_file(job, path, &fields, colour) {
                Ok(message) => message,
                Err(error) => failed(error),
            },
            PrintTo::Pdf(path) => match printer {
                Some(write) => save(write, &pages, path, &info),
                None => Message::new("error.print_no_format"),
            },
            PrintTo::PdfEachSheet(folder) => match printer {
                Some(write) => match write_each_sheet(write, &names, &pages, folder, &info) {
                    Ok(count) => {
                        Message::with("done.print_each", vec![count.to_string(), folder.clone()])
                    }
                    Err(error) => write_failure(&error),
                },
                None => Message::new("error.print_no_format"),
            },
            PrintTo::Printer => match printer {
                Some(write) => print_to_printer(write, &pages, &info),
                None => Message::new("error.print_no_format"),
            },
        };
        let line = self.text.render(&report);
        self.processor.note(line);
        self.note_dots_left_out();
        self.note_empty_fields(job, &fields);
    }

    /// Says which fields print empty on which sheets, so a print does not show #### without a word about it.
    fn note_empty_fields(&mut self, job: &PrintJob, fields: &curva_document::fields::FieldContext) {
        let empty = empty_fields(&self.doc, &job.layouts, fields, &self.text);
        if !empty.is_empty() {
            let shown = self
                .text
                .render(&Message::with("done.print_empty", vec![empty.join("; ")]));
            self.processor.note(shown);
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
fn save(write: PageWriter, pages: &[Page], path: &str, info: &PageInfo) -> Message {
    match write_beside(write, pages, Path::new(path), path, info) {
        Ok(done) => Message::with(done.key, done.args),
        Err(error) => write_failure(&error),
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
fn print_to_printer(write: PageWriter, pages: &[Page], info: &PageInfo) -> Message {
    clear_old_print_files();
    let file = std::env::temp_dir().join(format!("curva-print-{}.pdf", std::process::id()));
    let shown = file.display().to_string();
    if let Err(error) = write_beside(write, pages, &file, &shown, info) {
        return write_failure(&error);
    }
    match send_to_printer(&shown) {
        Ok(()) => Message::with("done.print_handed", vec![pages.len().to_string()]),
        Err(error) => {
            eprintln!("could not start printing: {error}");
            Message::new("error.print_printer")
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

/// The pages of a job, each made to the output size. A sheet drawn at a fixed scale keeps it, so
/// it is placed at its own size; when it is too big for the printable area of the paper the job
/// says so, and it prints at that scale all the same.
impl Curva {
    fn fitted_pages(
        &mut self,
        drawings: Vec<(String, curva_viewport::print::LayoutDrawing, bool)>,
        output: curva_commands::PrintOutput,
    ) -> Vec<Page> {
        let mut pages = Vec::new();
        for (name, drawing, fixed) in drawings {
            let page = drawing.page;
            if too_big(page.size, output, fixed) {
                let paper = output.paper.map(|p| p.name.to_owned()).unwrap_or_default();
                let line = self.text.render(&Message::with(
                    "error.print_sheet_too_big",
                    vec![name, paper],
                ));
                self.processor.note(line);
            }
            pages.push(fit_output(page, output, fixed));
        }
        pages
    }
}

/// The page as the job's output size makes it: placed at its own size on the chosen paper when it
/// has a fixed scale, fitted to the paper otherwise, or as it is.
fn fit_output(page: Page, output: curva_commands::PrintOutput, fixed: bool) -> Page {
    match output.paper {
        Some(paper) if fixed => {
            let mm = paper.size.map(|side| side * paper.unit.millimetres());
            curva_viewport::print::place_at_size(&page, mm)
        }
        Some(paper) => {
            let mm = paper.size.map(|side| side * paper.unit.millimetres());
            curva_viewport::print::fit_page(
                &page,
                mm,
                output.scale_widths,
                output.margin.millimetres(),
            )
        }
        None => page,
    }
}

/// Whether a sheet of `size` millimetres at a fixed scale is too big for the printable area of the
/// job's paper, in either orientation.
fn too_big(size: [f64; 2], output: curva_commands::PrintOutput, fixed: bool) -> bool {
    fixed
        && output.paper.is_some_and(|paper| {
            let mm = paper.size.map(|side| side * paper.unit.millimetres());
            let area =
                curva_viewport::print::margin::printable_area(mm, output.margin.millimetres());
            let fits = |a: [f64; 2]| size[0] <= a[0] && size[1] <= a[1];
            !(fits(area) || fits([area[1], area[0]]))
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

#[cfg(test)]
mod true_size_output_tests {
    use super::{fit_output, too_big};
    use curva_commands::{Margin, PrintOutput};
    use curva_document::drawing::{Mark, Page};

    fn sheet(width: f64) -> Page {
        Page {
            name: "Plan".to_owned(),
            size: [297.0, 210.0],
            marks: vec![Mark::Line {
                points: vec![[0.0, 0.0], [width, 0.0]],
                closed: false,
                colour: [0.0; 3],
                width: 0.25,
                dashes: Vec::new(),
                source: None,
                arc: None,
            }],
        }
    }

    fn length(page: &Page) -> f64 {
        match &page.marks[0] {
            Mark::Line { points, .. } => points[1][0] - points[0][0],
            _ => unreachable!(),
        }
    }

    #[test]
    fn by_default_a_page_prints_at_true_size_and_a_100_mm_line_stays_100_mm() {
        let page = sheet(100.0);
        let out = fit_output(page.clone(), PrintOutput::default(), false);
        assert_eq!(out.size, page.size);
        assert!((length(&out) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn a_fixed_scale_sheet_keeps_its_scale_on_a_chosen_paper() {
        let a4 = curva_document::layouts::paper_size("A4");
        let out = PrintOutput {
            paper: a4,
            scale_widths: true,
            margin: Margin::None,
        };
        let placed = fit_output(sheet(100.0), out, true);
        assert!((length(&placed) - 100.0).abs() < 1e-9, "fixed scale kept");
    }

    #[test]
    fn a_fixed_scale_sheet_too_big_for_the_paper_is_flagged() {
        let a4 = curva_document::layouts::paper_size("A4");
        let out = PrintOutput {
            paper: a4,
            scale_widths: true,
            margin: Margin::Normal,
        };
        // 297 by 210 fits A4 landscape at a 10 mm margin only up to 277 by 190.
        assert!(!too_big([277.0, 190.0], out, true));
        assert!(too_big([290.0, 200.0], out, true));
        assert!(
            !too_big([290.0, 200.0], out, false),
            "not fixed: it is fitted instead"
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
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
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
mod replaced_file_tests {
    use super::failure_key;

    #[test]
    fn a_pdf_open_in_a_viewer_that_cannot_be_replaced_says_it_is_open() {
        assert_eq!(
            failure_key("being used by another process (os error 5)"),
            "error.print_file_open"
        );
    }
}
