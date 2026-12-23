//! The Print panel (spec `drawing-output.md` §1; Rhino 8's Print dialog as a panel): which
//! layouts, colour or black, a PDF or the printer, and a preview of the page as it will print.

use crate::*;
use curva_commands::{PrintJob, PrintTo};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

/// What the Print panel holds between frames.
#[derive(Default)]
pub(crate) struct PrintPanel {
    /// The layouts ticked to print; `None` until the panel first opens, when the one being
    /// worked on (or every one) is ticked.
    chosen: Option<Vec<u64>>,
    /// Whether everything prints black.
    black: bool,
    /// Whether it goes to the printer rather than a PDF.
    printer: bool,
    /// Which ticked layout the preview shows.
    page: usize,
    /// The save dialog open for the PDF, and the job waiting for its answer.
    saving: Option<(Receiver<Option<PathBuf>>, PrintJob)>,
    /// The page preview, built once on another thread and kept while nothing changes.
    preview: super::print_preview::Preview,
}

impl PrintPanel {
    /// Which ticked layout the preview shows, for the checks.
    pub(crate) fn shown_page(&self) -> usize {
        self.page
    }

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
        if ui_kit::tick_row(ui, &mut ticked, name).changed() {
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
    ui_kit::setting(ui, &say("ui.print.colour"), None, |ui| {
        let words = [say("ui.print.display"), say("ui.print.black")];
        ui_kit::either(ui, &mut panel.black, words);
    });
    ui_kit::setting(ui, &say("ui.print.send"), None, |ui| {
        let words = [say("ui.print.pdf"), say("ui.print.printer")];
        ui_kit::either(ui, &mut panel.printer, words);
    });
}

/// The preview, one ticked layout at a time, drawn in the paper's own shape, no taller than the
/// room there is, with arrows to step through them under it.
fn page_preview(
    ui: &mut egui::Ui,
    doc: &Document,
    panel: &mut PrintPanel,
    chosen: &[u64],
    say: &dyn Fn(&'static str) -> String,
) {
    let count = chosen.len();
    let page_index = panel.page.min(count - 1);
    let key = super::print_preview::PreviewKey::of(doc, chosen[page_index], panel.black);
    let fields = curva_document::fields::FieldContext::now(doc.path());
    let (page, waiting) = panel.preview.page(doc, &key, fields);
    if waiting {
        // Never looks frozen: the page being drawn says so, and the panel checks back.
        ui.horizontal(|ui| {
            ui.spinner();
            ui.weak(say("ui.print.preparing"));
        });
        ui.ctx().request_repaint_after(ui_kit::PROGRESS_EVERY);
    }
    if let Some(page) = page {
        let width = ui.available_width().max(120.0);
        let aspect = (page.size[1] / page.size[0].max(1e-9)) as f32;
        let room = ui.available_height() - ui_kit::ROW - ui_kit::ITEM_GAP;
        let height = (width * aspect).min(room.max(ui_kit::MOST_PREVIEW_HEIGHT));
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
        super::print_preview::paint_page(ui, page, rect);
    }
    if let Some(page) = ui_kit::step_through(ui, page_index, count) {
        panel.page = page;
    }
}

/// What the button does: "Save 2 sheets as PDF…", or "Print 1 sheet…".
fn go_words(text: &Translations, printer: bool, count: usize) -> String {
    let key = match (printer, count) {
        (false, 1) => "ui.print.save_one",
        (false, _) => "ui.print.save_many",
        (true, 1) => "ui.print.print_one",
        (true, _) => "ui.print.print_many",
    };
    text.render(&Message::with(key, vec![count.to_string()]))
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
        let space = self.open_layout();
        let panel = &mut self.print_panel;
        let chosen = panel.chosen.get_or_insert_with(|| match space {
            Some(id) => vec![id],
            None => layouts.iter().map(|(id, _)| *id).collect(),
        });
        chosen.retain(|id| layouts.iter().any(|(l, _)| l == id));
        let mut go = false;
        let doc = &self.doc;
        // The sheets and the choices at the left; at the right the page, and under it the button.
        ui_kit::two_sides(
            ui,
            panel,
            |ui, panel| {
                let chosen = panel.chosen.get_or_insert_default();
                ui_kit::setting_group(ui, say("ui.print.layouts"), |ui| {
                    layout_ticks(ui, chosen, &layouts);
                });
                ui_kit::setting_group(ui, say("ui.print.how"), |ui| print_choices(ui, panel, &say));
                let chosen = panel.chosen.clone().unwrap_or_default();
                if let Some(key) = print_notice(doc, &chosen) {
                    ui_kit::setting_note(ui, say(key));
                }
                let ready = !chosen.is_empty() && panel.saving.is_none();
                let words = go_words(&self.text, panel.printer, chosen.len());
                ui.add_space(ui_kit::ITEM_GAP);
                go = ui_kit::main_button(ui, ready, &words).clicked();
            },
            |ui, panel| {
                let chosen = panel.chosen.clone().unwrap_or_default();
                if chosen.is_empty() {
                    ui.label(ui_kit::quiet(say("ui.print.none")));
                } else {
                    page_preview(ui, doc, panel, &chosen, &say);
                }
            },
        );
        let panel = &self.print_panel;
        let chosen = panel.chosen.clone().unwrap_or_default();
        let job = PrintJob {
            layouts: chosen.clone(),
            black: panel.black,
            to: if panel.printer {
                PrintTo::Printer
            } else {
                PrintTo::Pdf(String::new())
            },
        };
        if !chosen.is_empty() {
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
        let dialog = rfd::AsyncFileDialog::new()
            .add_filter(filter, &["pdf"])
            .set_file_name(format!("{name}.pdf"));
        let (send, picked) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let chosen = pollster::block_on(dialog.save_file());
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
            let mut path = path.display().to_string();
            if !path.to_ascii_lowercase().ends_with(".pdf") {
                path.push_str(".pdf");
            }
            job.to = PrintTo::Pdf(path);
            self.print(&job);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{go_words, prints_differently_from_screen};
    use crate::*;

    #[test]
    fn the_button_says_what_it_will_do() {
        let text = Translations::english();
        assert_eq!(go_words(&text, false, 1), "Save PDF…");
        assert_eq!(go_words(&text, false, 2), "Save 2 sheets as PDF…");
        assert_eq!(go_words(&text, true, 1), "Print 1 sheet…");
        assert_eq!(go_words(&text, true, 3), "Print 3 sheets…");
    }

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
