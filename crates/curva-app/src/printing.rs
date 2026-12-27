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
            .filter_map(|id| {
                let drawing =
                    curva_viewport::print::layout_drawing(&self.doc, *id, &fields, colour)?;
                Some((self.sheet_file_name(*id), drawing))
            })
            .collect();
        let mut unhatched: Vec<String> = drawings
            .iter()
            .flat_map(|(_, drawing)| drawing.unhatched.iter().cloned())
            .collect();
        unhatched.sort();
        unhatched.dedup();
        self.notice_unhatched(&unhatched);
        let names: Vec<String> = drawings.iter().map(|(name, _)| name.clone()).collect();
        let pages: Vec<_> = drawings
            .into_iter()
            .map(|(_, drawing)| drawing.page)
            .collect();
        let info = self.doc.page_info();
        let formats = std::sync::Arc::clone(self.doc.formats());
        let printer = formats.all().iter().find_map(|f| f.print);
        let failed = |error: String| Message::with("error.print_failed", vec![error]);
        let report = match &job.to {
            PrintTo::Svg(path) => match formats.all().iter().find_map(|f| f.drawing) {
                Some(write) => written(
                    write(&pages, std::path::Path::new(path), path, &info),
                    failed,
                ),
                None => failed("no drawing format".to_owned()),
            },
            PrintTo::Sheets(path) => match self.write_sheets_file(job, path, &fields, colour) {
                Ok(message) => message,
                Err(error) => failed(error),
            },
            PrintTo::Pdf(path) => match printer {
                Some(write) => written(
                    write(&pages, std::path::Path::new(path), path, &info),
                    failed,
                ),
                None => failed("no printing format".to_owned()),
            },
            PrintTo::PdfEachSheet(folder) => match printer {
                Some(write) => match write_each_sheet(write, &names, &pages, folder, &info) {
                    Ok(count) => {
                        Message::with("done.print_each", vec![count.to_string(), folder.clone()])
                    }
                    Err(e) => failed(e),
                },
                None => failed("no printing format".to_owned()),
            },
            PrintTo::Printer => match printer {
                Some(write) => {
                    let file = std::env::temp_dir()
                        .join(format!("curva-print-{}.pdf", std::process::id()));
                    let shown = file.display().to_string();
                    match write(&pages, &file, &shown, &info).and_then(|_| send_to_printer(&shown))
                    {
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
        self.note_dots_left_out();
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

/// Writes each page as its own PDF in `folder`, named as in `names`, a name repeated getting a
/// number after it, and titled as in `info` with that name after it. Returns how many were written, or the first error.
fn write_each_sheet(
    write: curva_document::formats::PageWriter,
    names: &[String],
    pages: &[curva_document::drawing::Page],
    folder: &str,
    info: &curva_document::formats::PageInfo,
) -> Result<usize, String> {
    let folder = std::path::Path::new(folder);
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
        let info = curva_document::formats::PageInfo {
            title,
            ..info.clone()
        };
        write(std::slice::from_ref(page), &file, &shown, &info)?;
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
