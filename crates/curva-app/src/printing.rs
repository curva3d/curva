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
                curva_viewport::print::layout_drawing(&self.doc, *id, &fields, colour)
                    .map(|drawing| (*id, drawing))
            })
            .collect();
        let mut unhatched: Vec<String> = drawings
            .iter()
            .flat_map(|(_, drawing)| drawing.unhatched.iter().cloned())
            .collect();
        unhatched.sort();
        unhatched.dedup();
        self.notice_unhatched(&unhatched);
        // Each layout's title, in the same order as its page, names its own file when printed so.
        let titles: Vec<String> = drawings
            .iter()
            .map(
                |(id, _)| match self.doc.layouts().iter().position(|l| l.id == *id) {
                    Some(index) => {
                        crate::sheets::layout_title(&self.text, &self.doc.layouts()[index], index)
                    }
                    None => String::new(),
                },
            )
            .collect();
        let pages: Vec<_> = drawings
            .into_iter()
            .map(|(_, drawing)| drawing.page)
            .collect();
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
            PrintTo::PdfEach(base) => match printer {
                Some(write) => match each_pdf(write, pages, &titles, base) {
                    Ok(count) => Message::with("done.print_each", vec![count.to_string()]),
                    Err(error) => failed(error),
                },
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
    }
}

/// Writes each page to a PDF of its own, named after `base` and the layout's title, in the
/// layouts' order. Stops at the first file that fails, and says how many were written.
fn each_pdf(
    write: curva_document::formats::PageWriter,
    pages: Vec<curva_document::drawing::Page>,
    titles: &[String],
    base: &str,
) -> Result<usize, String> {
    let mut count = 0;
    for (page, title) in pages.into_iter().zip(titles) {
        let name = each_file_name(base, title);
        write(&[page], std::path::Path::new(&name), &name)?;
        count += 1;
    }
    Ok(count)
}

/// The name of one layout's PDF: the base, then its title, with the characters a file name cannot
/// hold turned into dashes.
fn each_file_name(base: &str, title: &str) -> String {
    let title: String = title
        .chars()
        .map(|c| if "/\\:*?\"<>|".contains(c) { '-' } else { c })
        .collect();
    format!("{base} {title}.pdf")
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
mod tests {
    use super::each_file_name;

    #[test]
    fn each_pdf_is_named_after_its_base_and_its_layouts_title() {
        assert_eq!(
            each_file_name("drawings/set", "A-101"),
            "drawings/set A-101.pdf"
        );
        // The characters a file name cannot hold are dashes.
        assert_eq!(each_file_name("set", "A-1/2: plan"), "set A-1-2- plan.pdf");
    }
}
