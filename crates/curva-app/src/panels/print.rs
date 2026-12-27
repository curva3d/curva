//! The Print panel (spec `drawing-output.md` §1; Rhino 8's Print dialog as a panel): which
//! layouts, colour or black, a PDF or the printer, and a preview of the page as it will print.

use crate::*;
use curva_commands::{PrintJob, PrintTo};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

/// What the Print panel holds between frames.
#[derive(Default)]
pub(crate) struct PrintPanel {
    /// The layouts ticked to print; `None` until the panel first opens, when every one is ticked.
    chosen: Option<Vec<u64>>,
    /// Whether everything prints black.
    black: bool,
    /// Whether it goes to the printer rather than a PDF.
    printer: bool,
    /// Which ticked layout the preview shows.
    page: usize,
    /// The save dialog open for the PDF, and the job waiting for its answer.
    saving: Option<(Receiver<Option<PathBuf>>, PrintJob)>,
    /// The PDF last saved from each open model, by the model's path: the next save starts in its
    /// folder with its name, so printing again asks only the dialog's overwrite question.
    last_pdf: std::collections::HashMap<String, PathBuf>,
    /// Whether a PDF is one file per sheet, rather than one file of every sheet.
    each_sheet: bool,
    /// How many files the job waiting for an answer would replace in its folder, and the job.
    confirming: Option<(usize, PrintJob)>,
    /// The page preview, built once on another thread and kept while nothing changes.
    preview: super::print_preview::Preview,
}

impl PrintPanel {
    /// Which ticked layout the preview shows, for the checks.
    pub(crate) fn shown_page(&self) -> usize {
        self.page
    }

    /// How many layouts are ticked, for the window checks.
    pub(crate) fn ticked(&self) -> usize {
        self.chosen.as_ref().map_or(0, Vec::len)
    }

    /// Whether it is asking to replace files, for the window checks.
    pub(crate) fn asks_to_replace(&self) -> bool {
        self.confirming.is_some()
    }

    /// Ticks these layouts and no others, and previews the first: the Layouts panel's Print.
    pub(crate) fn choose(&mut self, layouts: Vec<u64>) {
        self.chosen = Some(layouts);
        self.page = 0;
    }
}

/// The key a model's last PDF is kept under: its file's path, or nothing for an unsaved model.
fn model_key(doc: &curva_document::Document) -> String {
    doc.path()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
}

/// All ticks every layout and None clears them.
fn all_or_none(
    ui: &mut egui::Ui,
    chosen: &mut Vec<u64>,
    layouts: &[(u64, String)],
    say: &dyn Fn(&'static str) -> String,
) {
    ui.horizontal(|ui| {
        let all = ui.button(say("ui.print.all"));
        ui_checks::note_spot(ui.ctx(), ("print", "all"), all.rect);
        if all.clicked() {
            *chosen = layouts.iter().map(|(id, _)| *id).collect();
        }
        let none = ui.button(say("ui.print.none"));
        ui_checks::note_spot(ui.ctx(), ("print", "none"), none.rect);
        if none.clicked() {
            chosen.clear();
        }
    });
}

/// A box to tick for each layout; the ticked ones keep the Layouts panel's order.
fn layout_ticks(
    ui: &mut egui::Ui,
    doc: &Document,
    chosen: &mut Vec<u64>,
    layouts: &[(u64, String)],
) {
    ui_kit::rows_together(ui);
    for (id, name) in layouts {
        let mut ticked = chosen.contains(id);
        let number = doc.layout(*id).and_then(|layout| layout.number());
        if ui_kit::numbered_tick_row(ui, &mut ticked, number, name).changed() {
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
    // One control of three, so that nothing under it moves when it is pressed.
    ui_kit::setting(ui, &say("ui.print.send"), None, |ui| {
        let words = [
            say("ui.print.one_pdf"),
            say("ui.print.each_sheet"),
            say("ui.print.printer"),
        ];
        let chosen = match (panel.printer, panel.each_sheet) {
            (true, _) => 2,
            (false, each) => usize::from(each),
        };
        if let Some(index) = ui_kit::segmented(ui, &words, chosen) {
            panel.printer = index == 2;
            panel.each_sheet = index == 1;
        }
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

/// Everything over the buttons at the foot.
fn sheets_and_page(
    ui: &mut egui::Ui,
    doc: &Document,
    panel: &mut PrintPanel,
    layouts: &[(u64, String)],
    say: &dyn Fn(&'static str) -> String,
) {
    // The sheets and the choices at the left; at the right the page, and under it the button.
    let foot = ui_kit::DIALOG_BUTTON + ui_kit::DIALOG_FOOT_GAP;
    ui_kit::two_sides(
        ui,
        panel,
        foot,
        |ui, panel| {
            let chosen = panel.chosen.get_or_insert_default();
            ui.scope(|ui| layout_ticks(ui, doc, chosen, layouts));
            all_or_none(ui, chosen, layouts, say);
            ui.add_space(ui_kit::ITEM_GAP);
            ui_kit::setting_rows(ui, |ui| print_choices(ui, panel, say));
            let chosen = panel.chosen.clone().unwrap_or_default();
            if let Some(key) = print_notice(doc, &chosen) {
                ui_kit::setting_note(ui, say(key));
            }
        },
        |ui, panel| {
            let chosen = panel.chosen.clone().unwrap_or_default();
            if chosen.is_empty() {
                ui.label(ui_kit::quiet(say("ui.print.tick_one")));
            } else {
                page_preview(ui, doc, panel, &chosen, say);
            }
        },
    );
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
        self.overwrite_question(ui.ctx());
        // Named as their tabs name them.
        let layouts: Vec<(u64, String)> = self
            .doc
            .layouts()
            .iter()
            .enumerate()
            .map(|(index, l)| (l.id, crate::sheets::layout_title(&self.text, l, index)))
            .collect();
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let panel = self.layout.panel_of(layout::Piece::Print);
        let place = panel.and_then(|panel| self.layout.place(panel));
        if place.is_some_and(layout::Place::is_dialog) {
            ui_kit::dialog_title(ui, &say("ui.piece.print"));
        }
        if layouts.is_empty() {
            ui.label(ui_kit::quiet(say("error.print_no_layouts")));
            let words = go_words(&self.text, self.print_panel.printer, 0);
            if ui_kit::dialog_foot(ui, false, &words, &[say("ui.print.cancel")]) == Some(1) {
                self.closing = self.layout.panel_of(layout::Piece::Print);
            }
            return;
        }
        let panel = &mut self.print_panel;
        let chosen = panel
            .chosen
            .get_or_insert_with(|| layouts.iter().map(|(id, _)| *id).collect());
        chosen.retain(|id| layouts.iter().any(|(l, _)| l == id));
        let doc = &self.doc;
        sheets_and_page(ui, doc, panel, &layouts, &say);
        let panel = &self.print_panel;
        let chosen = panel.chosen.clone().unwrap_or_default();
        let ready = !chosen.is_empty() && panel.saving.is_none();
        let words = go_words(&self.text, panel.printer, chosen.len());
        // The ticked sheets as one drawing file, beside the paper ones.
        let others = [say("ui.print.cancel"), say("ui.print.export_drawing")];
        let (mut go, mut export, mut cancel) = (false, false, false);
        match ui_kit::dialog_foot(ui, ready, &words, &others) {
            Some(0) => go = true,
            Some(1) => cancel = true,
            Some(_) => export = true,
            None => {}
        }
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
        let black = panel.black;
        if !chosen.is_empty() {
            let missing = panel.preview.unhatched().to_vec();
            self.notice_unhatched(&missing);
        }
        if cancel {
            self.closing = self.layout.panel_of(layout::Piece::Print);
        }
        self.act_on_buttons(go, export, job, black, &chosen);
    }

    /// Prints or saves the job the Print button asked for, or exports the ticked layouts to one
    /// DXF or DWG file, one sheet each, as drawn on their sheets.
    fn act_on_buttons(
        &mut self,
        go: bool,
        export: bool,
        job: PrintJob,
        black: bool,
        chosen: &[u64],
    ) {
        if go {
            if job.to == PrintTo::Printer {
                self.print(&job);
            } else {
                self.ask_where_to_save(job, chosen);
            }
        }
        if export {
            let drawing = PrintJob {
                layouts: chosen.to_vec(),
                black,
                to: PrintTo::Sheets(String::new()),
            };
            self.ask_where_to_save(drawing, chosen);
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
        if matches!(job.to, PrintTo::Sheets(_)) {
            let filter = self.text.render(&Message::new("files.dxf"));
            let dialog = rfd::AsyncFileDialog::new()
                .add_filter(filter, &["dxf", "dwg"])
                .set_file_name(format!("{name}.dxf"));
            let (send, picked) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let chosen = pollster::block_on(dialog.save_file());
                let _ = send.send(chosen.map(|file| file.path().to_path_buf()));
            });
            self.print_panel.saving = Some((picked, job));
            return;
        }
        if matches!(job.to, PrintTo::PdfEachSheet(_)) {
            let dialog = rfd::AsyncFileDialog::new()
                .set_title(self.text.render(&Message::new("ui.print.each_sheet")));
            let (send, picked) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let chosen = pollster::block_on(dialog.pick_folder());
                let _ = send.send(chosen.map(|folder| folder.path().to_path_buf()));
            });
            self.print_panel.saving = Some((picked, job));
            return;
        }
        let filter = self.text.render(&Message::new("files.pdf"));
        let mut dialog = rfd::AsyncFileDialog::new().add_filter(filter, &["pdf"]);
        match self.print_panel.last_pdf.get(&model_key(&self.doc)) {
            Some(last) => {
                if let Some(folder) = last.parent() {
                    dialog = dialog.set_directory(folder);
                }
                if let Some(file) = last.file_name() {
                    dialog = dialog.set_file_name(file.to_string_lossy().into_owned());
                }
            }
            None => dialog = dialog.set_file_name(format!("{name}.pdf")),
        }
        let (send, picked) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let chosen = pollster::block_on(dialog.save_file());
            let _ = send.send(chosen.map(|file| file.path().to_path_buf()));
        });
        self.print_panel.saving = Some((picked, job));
    }

    /// Prints each sheet as its own file in the folder, after one question if any file would be
    /// replaced.
    pub(crate) fn each_sheet_folder(&mut self, mut job: PrintJob, folder: PathBuf) {
        let names = self.sheet_pdf_names(&job.layouts);
        let clashes = names
            .iter()
            .filter(|name| folder.join(format!("{name}.pdf")).exists())
            .count();
        job.to = PrintTo::PdfEachSheet(folder.display().to_string());
        if clashes == 0 {
            self.print(&job);
            return;
        }
        self.print_panel.confirming = Some((clashes, job));
    }

    /// Asks whether to replace the files the waiting job would write over. Replace prints it;
    /// Cancel, which Return and Escape answer too, prints nothing.
    fn overwrite_question(&mut self, ctx: &egui::Context) {
        let Some((clashes, _)) = &self.print_panel.confirming else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let question = Message::with("ui.print.overwrite", vec![clashes.to_string()]);
        let question = self.text.render(&question);
        let buttons = [
            ui_kit::other_choice(say("ui.print.replace")),
            ui_kit::main_choice(say("ui.print.cancel")),
        ];
        let title = say("ui.print.overwrite_title");
        let answer = ui_kit::dialog(ctx, "replace files", &title, &buttons, |ui| {
            ui.label(question);
        });
        let Some(answer) = answer else { return };
        if let Some((_, job)) = self.print_panel.confirming.take()
            && answer == 0
        {
            self.print(&job);
        }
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
                self.each_sheet_folder(job, path);
                return;
            }
            let mut path = path.display().to_string();
            job.to = match job.to {
                PrintTo::Sheets(_) => {
                    let lower = path.to_ascii_lowercase();
                    if !lower.ends_with(".dxf") && !lower.ends_with(".dwg") {
                        path.push_str(".dxf");
                    }
                    PrintTo::Sheets(path)
                }
                _ => {
                    if !path.to_ascii_lowercase().ends_with(".pdf") {
                        path.push_str(".pdf");
                    }
                    let key = model_key(&self.doc);
                    self.print_panel.last_pdf.insert(key, PathBuf::from(&path));
                    PrintTo::Pdf(path)
                }
            };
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
