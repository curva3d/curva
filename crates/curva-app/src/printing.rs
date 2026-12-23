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
        let report = match &job.to {
            PrintTo::Svg(path) => match formats.all().iter().find_map(|f| f.drawing) {
                Some(write) => {
                    let file = std::path::Path::new(path);
                    Some(written(write(&pages, file, path), file))
                }
                None => Some(Message::with(
                    "error.print_failed",
                    vec!["no drawing format".to_owned()],
                )),
            },
            PrintTo::Pdf(path) => match printer {
                Some(write) => {
                    let file = std::path::Path::new(path);
                    Some(written(write(&pages, file, path), file))
                }
                None => Some(Message::with(
                    "error.print_failed",
                    vec!["no printing format".to_owned()],
                )),
            },
            PrintTo::Printer => match printer {
                Some(write) => {
                    let file = std::env::temp_dir()
                        .join(format!("curva-print-{}.pdf", std::process::id()));
                    let shown = file.display().to_string();
                    match write(&pages, &file, &shown) {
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

    fn a_silent_failure_reports_its_exit_code() {
        assert_eq!(
            queued(false, b"", Some(3)),
            Err("the print command stopped with code 3".to_owned())
        );
    }
}
