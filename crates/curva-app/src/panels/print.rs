//! The Print panel (spec `drawing-output.md` §1; Rhino 8's Print dialog as a panel): which
//! layouts, colour or black, a PDF or the printer, and a preview of the page as it will print.

use crate::*;
use curva_commands::{PrintJob, PrintTo};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

/// The tallest the page preview is drawn, in points.
const MOST_PREVIEW_HEIGHT: f32 = 260.0;

/// What the Print panel holds between frames.
#[derive(Default)]
pub(crate) struct PrintPanel {
    /// The layouts ticked to print; `None` until the panel first opens, when every one is ticked.
    chosen: Option<Vec<u64>>,
    /// Whether everything prints black.
    black: bool,
    /// Whether it goes to the printer rather than a PDF.
    printer: bool,
    /// Whether the PDF is one file per sheet, rather than all its pages in one.
    each_sheet: bool,
    /// Which ticked layout the preview shows.
    page: usize,
    /// The save dialog open for the PDF, and the job waiting for its answer.
    saving: Option<(Receiver<Option<PathBuf>>, PrintJob)>,
    /// The PDF last saved, and the folder of the last one-file-per-sheet save: the next save starts
    /// there, with the same name, so printing again asks only the dialog's overwrite question.
    last_pdf: Option<PathBuf>,
    last_folder: Option<PathBuf>,
    /// The page preview, built once on another thread and kept while nothing changes.
    preview: super::print_preview::Preview,
}

impl PrintPanel {
    /// Ticks these layouts and no others, and previews the first: the Layouts panel's Print.
    pub(crate) fn choose(&mut self, layouts: Vec<u64>) {
        self.chosen = Some(layouts);
        self.page = 0;
    }
}

/// A box to tick for each layout; the ticked ones keep the Layouts panel's order.
fn layout_ticks(ui: &mut egui::Ui, chosen: &mut Vec<u64>, layouts: &[(u64, String)]) {
    for (id, name) in layouts {
        let mut ticked = chosen.contains(id);
        if ui_kit::toggle(ui, &mut ticked, name).changed() {
            if ticked {
                chosen.push(*id);
                let order: Vec<u64> = layouts.iter().map(|(l, _)| *l).collect();
                chosen.sort_by_key(|c| order.iter().position(|o| o == c));
            } else {
                chosen.retain(|c| c != id);
            }
        }
    }
}

/// Colour as displayed or everything black, and a PDF or the printer.
fn print_choices(ui: &mut egui::Ui, panel: &mut PrintPanel, say: &dyn Fn(&'static str) -> String) {
    ui.horizontal(|ui| {
        ui_kit::either(
            ui,
            &mut panel.black,
            [say("ui.print.display"), say("ui.print.black")],
        );
    });
    ui.horizontal(|ui| {
        ui_kit::either(
            ui,
            &mut panel.printer,
            [say("ui.print.pdf"), say("ui.print.printer")],
        );
    });
    if !panel.printer {
        ui.horizontal(|ui| {
            ui_kit::either(
                ui,
                &mut panel.each_sheet,
                [say("ui.print.one_pdf"), say("ui.print.each_sheet")],
            );
        });
    }
}

/// The preview, one ticked layout at a time, with buttons to step through them; drawn in the
/// paper's own shape, no taller than the preview may be.
fn page_preview(
    ui: &mut egui::Ui,
    doc: &Document,
    panel: &mut PrintPanel,
    chosen: &[u64],
    say: &dyn Fn(&'static str) -> String,
) {
    let count = chosen.len();
    let page_index = panel.page.min(count - 1);
    ui.horizontal(|ui| {
        if ui.small_button("◀").clicked() {
            panel.page = page_index.saturating_sub(1);
        }
        ui.label(format!("{} / {count}", page_index + 1));
        if ui.small_button("▶").clicked() {
            panel.page = (page_index + 1).min(count - 1);
        }
    });
    let key = super::print_preview::PreviewKey::of(doc, chosen[page_index], panel.black);
    let fields = curva_document::fields::FieldContext::now(doc.path());
    let (page, waiting) = panel.preview.page(doc, &key, fields);
    if waiting {
        // Never looks frozen: the page being drawn says so, and the panel checks back.
        ui.horizontal(|ui| {
            ui.spinner();
            ui.weak(say("ui.print.preparing"));
        });
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
    if let Some(page) = page {
        let width = ui.available_width().max(120.0);
        let aspect = (page.size[1] / page.size[0].max(1e-9)) as f32;
        let height = (width * aspect).min(MOST_PREVIEW_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
        super::print_preview::paint_page(ui, page, rect);
    }
}

/// Whether a detail prints differently from how it shows on screen: drawn as anything but
/// wireframe. The print draws its visible edges, without shading. Clipping planes cut the print
/// as they cut the screen (#1245, #1290), so they no longer differ (#1186).
fn prints_differently_from_screen(display: &str) -> bool {
    display != "Wireframe"
}

/// Whether any of the chosen layouts holds a detail that prints differently from the screen.
fn any_detail_prints_differently(doc: &Document, layouts: &[u64]) -> bool {
    layouts
        .iter()
        .filter_map(|id| doc.layout(*id))
        .flat_map(|layout| layout.details.iter())
        .any(|detail| prints_differently_from_screen(&detail.display))
}

/// The Print panel's notice for a chosen set of layouts: the wording's key when any chosen
/// detail prints differently from the screen, `None` when each prints as it shows.
pub(crate) fn print_notice(doc: &Document, layouts: &[u64]) -> Option<&'static str> {
    any_detail_prints_differently(doc, layouts).then_some("ui.print.differs")
}

impl Curva {
    /// The Print panel's contents.
    pub(crate) fn print_panel(&mut self, ui: &mut egui::Ui) {
        self.serve_print_dialog();
        // Named as their tabs name them.
        let layouts: Vec<(u64, String)> = self
            .doc
            .layouts()
            .iter()
            .enumerate()
            .map(|(index, l)| (l.id, crate::sheets::layout_title(&self.text, l, index)))
            .collect();
        let say = |key: &'static str| self.text.render(&Message::new(key));
        if layouts.is_empty() {
            ui.label(say("error.print_no_layouts"));
            return;
        }
        let panel = &mut self.print_panel;
        let chosen = panel
            .chosen
            .get_or_insert_with(|| layouts.iter().map(|(id, _)| *id).collect());
        chosen.retain(|id| layouts.iter().any(|(l, _)| l == id));
        ui_kit::section(ui, say("ui.print.layouts"));
        ui.horizontal(|ui| {
            if ui.button(say("ui.print.all")).clicked() {
                *chosen = layouts.iter().map(|(id, _)| *id).collect();
            }
            if ui.button(say("ui.print.none")).clicked() {
                chosen.clear();
            }
        });
        layout_ticks(ui, chosen, &layouts);
        ui.separator();
        print_choices(ui, panel, &say);
        let chosen = panel.chosen.clone().unwrap_or_default();
        let job = PrintJob {
            layouts: chosen.clone(),
            black: panel.black,
            to: if panel.printer {
                PrintTo::Printer
            } else if panel.each_sheet {
                PrintTo::PdfEachSheet(String::new())
            } else {
                PrintTo::Pdf(String::new())
            },
        };
        let busy = panel.saving.is_some();
        let go = ui
            .add_enabled(
                !chosen.is_empty() && !busy,
                egui::Button::new(say("ui.print.go")),
            )
            .clicked();
        if let Some(key) = print_notice(&self.doc, &chosen) {
            ui.label(say(key));
        }
        if !chosen.is_empty() {
            page_preview(ui, &self.doc, panel, &chosen, &say);
            let missing = panel.preview.unhatched().to_vec();
            self.notice_unhatched(&missing);
        }
        if go {
            if job.to == PrintTo::Printer {
                self.print(&job);
            } else {
                self.ask_where_to_save(job, &chosen);
            }
        }
    }

    /// Opens the system's save dialog for the PDF; the job waits for its answer.
    fn ask_where_to_save(&mut self, job: PrintJob, chosen: &[u64]) {
        let name = chosen
            .first()
            .and_then(|id| {
                let index = self.doc.layouts().iter().position(|l| l.id == *id)?;
                Some(crate::sheets::layout_title(
                    &self.text,
                    &self.doc.layouts()[index],
                    index,
                ))
            })
            .unwrap_or_else(|| self.text.render(&Message::new("ui.untitled")));
        let filter = self.text.render(&Message::new("files.pdf"));
        let each = matches!(job.to, PrintTo::PdfEachSheet(_));
        let mut dialog = rfd::AsyncFileDialog::new().add_filter(filter, &["pdf"]);
        if each {
            if let Some(folder) = &self.print_panel.last_folder {
                dialog = dialog.set_directory(folder);
            }
        } else if let Some(last) = &self.print_panel.last_pdf {
            if let Some(folder) = last.parent() {
                dialog = dialog.set_directory(folder);
            }
            if let Some(file) = last.file_name() {
                dialog = dialog.set_file_name(file.to_string_lossy().into_owned());
            }
        } else {
            dialog = dialog.set_file_name(format!("{name}.pdf"));
        }
        let (send, picked) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let chosen = if each {
                pollster::block_on(dialog.pick_folder())
            } else {
                pollster::block_on(dialog.save_file())
            };
            let _ = send.send(chosen.map(|file| file.path().to_path_buf()));
        });
        self.print_panel.saving = Some((picked, job));
    }

    /// Prints the waiting job once the save dialog answers; Cancel drops it.
    fn serve_print_dialog(&mut self) {
        let Some((picked, _)) = &self.print_panel.saving else {
            return;
        };
        let answer = match picked.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        let Some((_, mut job)) = self.print_panel.saving.take() else {
            return;
        };
        if let Some(path) = answer {
            if matches!(job.to, PrintTo::PdfEachSheet(_)) {
                self.print_panel.last_folder = Some(path.clone());
            } else {
                self.print_panel.last_pdf = Some(path.clone());
            }
            let path = path.display().to_string();
            job.to = match job.to {
                PrintTo::PdfEachSheet(_) => PrintTo::PdfEachSheet(path),
                _ if path.to_ascii_lowercase().ends_with(".pdf") => PrintTo::Pdf(path),
                _ => PrintTo::Pdf(format!("{path}.pdf")),
            };
            self.print(&job);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::prints_differently_from_screen;

    #[test]
    fn a_wireframe_detail_prints_as_it_shows() {
        assert!(!prints_differently_from_screen("Wireframe"));
    }

    #[test]
    fn a_shaded_or_ghosted_detail_warns_it_prints_differently() {
        assert!(prints_differently_from_screen("Shaded"));
        assert!(prints_differently_from_screen("Ghosted"));
    }

    #[test]
    fn a_clipped_wireframe_detail_prints_as_it_shows() {
        // Cut by its planes in print as on screen (#1245), so it carries no warning.
        assert!(!prints_differently_from_screen("Wireframe"));
    }
}
