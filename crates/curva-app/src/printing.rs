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
                    let fixed = sheet_is_fixed(&self.doc, *id);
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
        // A sheet or a paper with no size cannot be drawn to: the print is refused with the reason
        // rather than fitting every page to nothing.
        let sizeless = sizeless_reason(&drawings, &job.output);
        if let Some(what) = sizeless {
            let line = self
                .text
                .render(&Message::with("error.print_no_size", vec![what]));
            self.processor.note(line);
            return;
        }
        self.notice_unhatched(&unhatched_of(&drawings));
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
    }

    /// The job's pages, each made to the output size. A sheet with a fixed scale keeps it; when it
    /// is too big for the printable area it says so, and it prints at that scale all the same.
    fn fitted_pages(
        &mut self,
        drawings: Vec<(String, curva_viewport::print::LayoutDrawing, bool)>,
        output: curva_commands::PrintOutput,
    ) -> Vec<Page> {
        let mut pages = Vec::new();
        for (name, drawing, fixed) in drawings {
            let page = drawing.page;
            if let Some(paper) = output.paper.filter(|_| too_big(page.size, output, fixed)) {
                let line = self.text.render(&Message::with(
                    "error.print_sheet_too_big",
                    vec![name, paper.name.to_owned()],
                ));
                self.processor.note(line);
            }
            pages.push(fit_output(page, output, fixed));
        }
        pages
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

/// The hatches the sheets could not draw, each named once, in order.
fn unhatched_of(drawings: &[(String, curva_viewport::print::LayoutDrawing, bool)]) -> Vec<String> {
    let mut unhatched: Vec<String> = drawings
        .iter()
        .flat_map(|(_, drawing, _)| drawing.unhatched.iter().cloned())
        .collect();
    unhatched.sort();
    unhatched.dedup();
    unhatched
}

/// The sheet or paper with no size, if one is, named as the message says it.
fn sizeless_reason(
    drawings: &[(String, curva_viewport::print::LayoutDrawing, bool)],
    output: &curva_commands::PrintOutput,
) -> Option<String> {
    drawings
        .iter()
        .find(|(_, drawing, _)| !has_size(drawing.page.size))
        .map(|(name, _, _)| format!("the sheet {name}"))
        .or_else(|| {
            output
                .paper
                .as_ref()
                .filter(|paper| !has_size(paper.size))
                .map(|paper| format!("the paper {}", paper.name))
        })
}

/// Whether a sheet or paper has a size to draw to: both sides above zero and finite.
pub(crate) fn has_size(size: [f64; 2]) -> bool {
    size.iter().all(|side| side.is_finite() && *side > 0.0)
}

/// A paper's size in millimetres, as it lies.
pub(crate) fn paper_millimetres(paper: curva_document::layouts::PaperSize) -> [f64; 2] {
    paper.size.map(|side| side * paper.unit.millimetres())
}

/// Whether a sheet has a fixed scale: one of its details is drawn at a scale, so the sheet keeps
/// it on paper. The print job and the print preview both ask this.
pub(crate) fn sheet_is_fixed(doc: &curva_document::Document, layout: u64) -> bool {
    doc.layouts()
        .iter()
        .any(|l| l.id == layout && l.details.iter().any(|d| d.scale.is_some()))
}

/// Whether a sheet of `size` millimetres at a fixed scale is too big for the printable area of the
/// job's paper: it then prints at that scale and runs past the margin, and the print says so.
fn too_big(size: [f64; 2], output: curva_commands::PrintOutput, fixed: bool) -> bool {
    fixed
        && output.paper.is_some_and(|paper| {
            !curva_viewport::print::fits_within(
                size,
                paper_millimetres(paper),
                output.margin.millimetres(),
            )
        })
}

#[cfg(test)]
mod fit_output_tests {
    use super::{fit_output, too_big};
    use curva_commands::{Margin, PrintOutput};
    use curva_document::drawing::Page;

    fn a4(margin: Margin) -> PrintOutput {
        PrintOutput {
            paper: curva_document::layouts::paper_size("A4"),
            scale_widths: true,
            margin,
        }
    }

    #[test]
    fn a_fixed_scale_sheet_too_big_for_the_printable_area_is_said_so() {
        // 1:50 of a 9 by 6 m sheet is 900 by 600 mm: too big for A4 at a 10 mm margin.
        assert!(too_big([900.0, 600.0], a4(Margin::Normal), true));
        // A sheet of 150 by 100 mm fits, and a sheet that is not at a fixed scale is fitted.
        assert!(!too_big([150.0, 100.0], a4(Margin::Normal), true));
        assert!(!too_big([900.0, 600.0], a4(Margin::Normal), false));
    }

    #[test]
    fn a_fixed_scale_sheet_keeps_its_scale_and_as_large_as_fits_uses_the_printable_area() {
        let page = Page {
            name: "Plan".to_owned(),
            size: [420.0, 297.0],
            marks: Vec::new(),
        };
        // Fixed: the sheet stays 420 by 297 mm, centred on the A4 paper turned to the sheet.
        let fixed = fit_output(page.clone(), a4(Margin::Normal), true);
        assert_eq!(fixed.size, [297.0, 210.0]);
        // As large as fits: the 277 by 190 mm printable area of A4 at 10 mm, as the sheet's height
        // and width allow: the page is drawn at 190 / 297.
        let fitted = fit_output(page, a4(Margin::Normal), false);
        assert_eq!(fitted.size, [297.0, 210.0]);
    }
}

/// The page as the job's output size makes it: as large as fits the chosen paper's printable
/// area, or at its own scale when the sheet has a fixed one (`fixed`), centred on the paper; or
/// as it is when no paper is chosen.
fn fit_output(page: Page, output: curva_commands::PrintOutput, fixed: bool) -> Page {
    match output.paper {
        Some(paper) if fixed => {
            curva_viewport::print::place_at_size(&page, paper_millimetres(paper))
        }
        Some(paper) => curva_viewport::print::fit_within(
            &page,
            paper_millimetres(paper),
            output.margin.millimetres(),
            output.scale_widths,
        ),
        None => page,
    }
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
    use super::has_size;

    /// A sheet or a paper with no size, or a size that is not a number, is refused, and the English
    /// text names what cannot be drawn to.
    #[test]
    fn a_page_without_a_size_is_refused_with_the_reason_in_the_text() {
        assert!(has_size([210.0, 297.0]));
        assert!(!has_size([0.0, 297.0]));
        assert!(!has_size([210.0, -1.0]));
        assert!(!has_size([210.0, f64::NAN]));
        let text = include_str!("../../curva-commands/locales/en.txt");
        assert!(
            text.lines()
                .any(|line| line.starts_with("error.print_no_size = ") && line.contains("{0}")),
            "error.print_no_size names what has no size"
        );
    }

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
