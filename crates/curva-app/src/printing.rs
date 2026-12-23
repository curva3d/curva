//! Carrying out `Print` (spec `drawing-output.md` §1): layouts made into pages by the viewport,
//! written by the model's printing format (a PDF, from `curva-pdf`), then saved, or handed to the
//! system's print command. Printing goes through a PDF so no `unsafe` code is needed (decision
//! 0020, point 7). SVG drawings from `Export` are written by the model's drawing format.

use crate::*;
use curva_commands::{PrintJob, PrintTo};

impl Curva {
    /// The file name of a sheet's PDF: its number and its name, with the characters a file name
    /// cannot hold made into dashes.
    fn sheet_file_name(&self, id: u64) -> String {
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
        let names: Vec<String> = drawings.iter().map(|drawing| drawing.page.name.clone()).collect();
        let pages: Vec<_> = drawings.into_iter().map(|drawing| drawing.page).collect();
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
            PrintTo::Pdf(path) => match printer {
                Some(write) => written(
                    write(&pages, std::path::Path::new(path), path, &info),
                    failed,
                ),
                None => failed("no printing format".to_owned()),
            },
            PrintTo::PdfEachSheet(folder) => match printer {
                Some(write) => {
                    let folder = std::path::Path::new(folder);
                    let mut used: Vec<String> = Vec::new();
                    let mut count = 0;
                    let mut error = None;
                    for (name, page) in names.iter().zip(&pages) {
                        let name = unused_name(name, &used);
                        let file = folder.join(format!("{name}.pdf"));
                        let shown = file.display().to_string();
                        match write(std::slice::from_ref(page), &file, &shown) {
                            Ok(_) => count += 1,
                            Err(e) => {
                                error = Some(e);
                                break;
                            }
                        }
                        used.push(name);
                    }
                    match error {
                        None => Message::with(
                            "done.print_each",
                            vec![count.to_string(), folder.display().to_string()],
                        ),
                        Some(e) => failed(e),
                    }
                }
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
    }
}

/// `name`, or `name 2`, `name 3` and so on when it is taken already.
fn unused_name(name: &str, used: &[String]) -> String {
    if !used.iter().any(|u| u == name) {
        return name.to_owned();
    }
    (2..)
        .map(|n| format!("{name} {n}"))
        .find(|candidate| !used.iter().any(|u| u == candidate))
        .unwrap_or_default()
}

#[cfg(test)]
mod name_tests {
    use super::unused_name;

    #[test]
    fn a_repeated_sheet_name_gets_a_number_after_it() {
        assert_eq!(unused_name("A-101 Plan", &[]), "A-101 Plan");
        let used = vec!["A-101 Plan".to_owned()];
        assert_eq!(unused_name("A-101 Plan", &used), "A-101 Plan 2");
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
