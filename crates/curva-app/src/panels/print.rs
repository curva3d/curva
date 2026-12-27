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
    /// Whether only the ticked sheets changed since their last print are printed. Kept here, not in the
    /// document, so it is not part of undo and not saved.
    changed_only: bool,
    /// The sheets changed since their last print, kept while the document does not change.
    changed: ChangedSheets,
    /// How many files the job waiting for an answer would replace in its folder, and the job.
    confirming: Option<(usize, PrintJob)>,
    /// The page preview, built once on another thread and kept while nothing changes.
    preview: super::print_preview::Preview,
}

impl PrintPanel {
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

    /// Forgets the ticks, so the next open ticks every sheet again. Called whenever the panel opens.
    pub(crate) fn reopen(&mut self) {
        self.chosen = None;
        self.page = 0;
    }

    /// The ticked layouts, starting from every sheet in `sheets` until the user changes them, and
    /// dropping any that no longer exist.
    pub(crate) fn selection(&mut self, sheets: &[u64]) -> &mut Vec<u64> {
        let chosen = self.chosen.get_or_insert_with(|| sheets.to_vec());
        chosen.retain(|id| sheets.contains(id));
        chosen
    }
}

/// The key a model's last PDF is kept under: its file's path, or nothing for an unsaved model.
fn model_key(doc: &curva_document::Document) -> String {
    doc.path()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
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

/// The sheets a print takes: the ticked ones in the sheets' own order, and with `only_changed`
/// only those listed in `changed`, the sheets changed since their last print.
fn sheets_to_print(
    sheets: &[u64],
    ticked: &[u64],
    only_changed: bool,
    changed: &[u64],
) -> Vec<u64> {
    sheets
        .iter()
        .copied()
        .filter(|id| ticked.contains(id) && (!only_changed || changed.contains(id)))
        .collect()
}

/// The sheets that have changed since their last print, kept between frames. Each stamp serialises
/// the whole state, so the stamps are taken again only when the document's revision differs from
/// the one they were taken at; a frame with no change takes none. Whether a sheet is changed is
/// still read from its print mark on every call, so marking a sheet printed takes effect at once.
#[derive(Default)]
pub(crate) struct ChangedSheets {
    /// The revision the stamps were taken at; `None` until the first look.
    revision: Option<u64>,
    /// Each sheet's id and stamp at that revision, in the sheets' order.
    stamps: Vec<(u64, u64)>,
    /// How many stamps have been computed in all, for the tests.
    computed: usize,
}

impl ChangedSheets {
    /// The sheets changed since their last print, in their order. Recomputes every sheet's stamp
    /// once, all at the same time, when the document's revision is not the one the stamps hold.
    pub(crate) fn changed(&mut self, doc: &Document) -> Vec<u64> {
        let revision = doc.revision();
        if self.revision != Some(revision) {
            let mut stamps = Vec::with_capacity(doc.layouts().len());
            for sheet in doc.layouts() {
                self.computed += 1;
                if let Some(stamp) = doc.sheet_stamp(sheet.id) {
                    stamps.push((sheet.id, stamp));
                }
            }
            self.stamps = stamps;
            self.revision = Some(revision);
        }
        self.stamps
            .iter()
            .filter(|(id, stamp)| {
                doc.layout(*id)
                    .is_some_and(|sheet| sheet.printed_stamp != Some(*stamp))
            })
            .map(|(id, _)| *id)
            .collect()
    }

    /// How many stamps have been computed in all.
    #[cfg(test)]
    pub(crate) fn computed(&self) -> usize {
        self.computed
    }
}

/// The Changed only toggle, with how many sheets changed since their last print in its label.
fn changed_only_row(ui: &mut egui::Ui, changed_only: &mut bool, count: String, help: String) {
    ui.horizontal(|ui| ui_kit::toggle(ui, changed_only, count).on_hover_text(help));
}

/// The job the Print button asks for: the sheets, colour or black, and a PDF, one PDF a sheet or the printer.
fn print_job(panel: &PrintPanel, printing: &[u64]) -> PrintJob {
    PrintJob {
        layouts: printing.to_vec(),
        black: panel.black,
        to: if panel.printer {
            PrintTo::Printer
        } else if panel.each_sheet {
            PrintTo::PdfEachSheet(String::new())
        } else {
            PrintTo::Pdf(String::new())
        },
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
    // One control of three, so that nothing under it moves when it is pressed.
    ui.horizontal(|ui| {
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
        ui.ctx().request_repaint_after(ui_kit::PROGRESS_EVERY);
    }
    if let Some(page) = page {
        let width = ui.available_width().max(120.0);
        let aspect = (page.size[1] / page.size[0].max(1e-9)) as f32;
        let height = (width * aspect).min(ui_kit::MOST_PREVIEW_HEIGHT);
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
        if layouts.is_empty() {
            ui.label(say("error.print_no_layouts"));
            return;
        }
        let ids: Vec<u64> = layouts.iter().map(|(id, _)| *id).collect();
        let panel = &mut self.print_panel;
        let chosen = panel.selection(&ids);
        ui_kit::section(ui, say("ui.print.layouts"));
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
        layout_ticks(ui, chosen, &layouts);
        ui.separator();
        print_choices(ui, panel, &say);
        let changed = panel.changed.changed(&self.doc);
        let count = self.text.render(&Message::with(
            "ui.print.changed_only",
            vec![changed.len().to_string(), ids.len().to_string()],
        ));
        changed_only_row(
            ui,
            &mut panel.changed_only,
            count,
            say("ui.print.changed_help"),
        );
        let chosen = panel.chosen.clone().unwrap_or_default();
        let printing = sheets_to_print(&ids, &chosen, panel.changed_only, &changed);
        let job = print_job(panel, &printing);
        let busy = panel.saving.is_some();
        let go = ui
            .add_enabled(
                !printing.is_empty() && !busy,
                egui::Button::new(say("ui.print.go")),
            )
            .clicked();
        let export = ui
            .add_enabled(
                !printing.is_empty() && !busy,
                egui::Button::new(say("ui.print.export_drawing")),
            )
            .clicked();
        let export_black = panel.black;
        if let Some(key) = print_notice(&self.doc, &printing) {
            ui.label(say(key));
        }
        if !printing.is_empty() {
            page_preview(ui, &self.doc, panel, &printing, &say);
            let missing = panel.preview.unhatched().to_vec();
            self.notice_unhatched(&missing);
        }
        self.act_on_buttons(go, export, job, export_black, &printing);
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
mod changed_tests {
    use super::{ChangedSheets, sheets_to_print};
    use curva_document::Document;
    use curva_document::layouts::paper_size;

    #[test]
    fn a_first_print_counts_every_sheet_as_changed_and_a_printed_one_does_not() {
        let mut doc = Document::default();
        let paper = paper_size("A3").unwrap();
        let plans = doc.add_layout("Plans".to_owned(), paper, true);
        let _sections = doc.add_layout("Sections".to_owned(), paper, true);
        let mut cache = ChangedSheets::default();
        assert_eq!(cache.changed(&doc).len(), 2);
        assert!(doc.mark_sheet_printed(plans));
        assert_eq!(
            cache.changed(&doc).len(),
            1,
            "marking a print changes no stamp"
        );
        let before = doc.state().clone();
        assert!(doc.set_layout_text(plans, curva_document::layout_folders::NUMBER, "A-101"));
        doc.record_change(before);
        assert_eq!(cache.changed(&doc).len(), 2);
    }

    #[test]
    fn stamps_are_taken_once_per_revision_not_once_a_frame() {
        let mut doc = Document::default();
        let paper = paper_size("A3").unwrap();
        let plans = doc.add_layout("Plans".to_owned(), paper, true);
        let _sections = doc.add_layout("Sections".to_owned(), paper, true);
        let _details = doc.add_layout("Details".to_owned(), paper, true);
        let mut cache = ChangedSheets::default();
        for _ in 0..100 {
            cache.changed(&doc);
        }
        assert_eq!(
            cache.computed(),
            3,
            "one stamp a sheet for the revision, not 300"
        );
        let before = doc.state().clone();
        assert!(doc.set_layout_text(plans, curva_document::layout_folders::NUMBER, "A-101"));
        doc.record_change(before);
        cache.changed(&doc);
        assert_eq!(
            cache.computed(),
            6,
            "a change takes the stamps again: every sheet at once, three more"
        );
    }

    #[test]
    fn only_the_ticked_changed_sheets_print_in_sheet_order() {
        let sheets = [1, 2, 3, 4];
        let ticked = [4, 2, 3];
        let changed = [1, 2, 4];
        assert_eq!(
            sheets_to_print(&sheets, &ticked, false, &changed),
            vec![2, 3, 4]
        );
        assert_eq!(
            sheets_to_print(&sheets, &ticked, true, &changed),
            vec![2, 4]
        );
        assert!(sheets_to_print(&sheets, &[], true, &changed).is_empty());
    }
}

#[cfg(test)]
mod selection_tests {
    use super::PrintPanel;

    #[test]
    fn a_freshly_opened_panel_ticks_every_sheet() {
        let mut panel = PrintPanel::default();
        assert_eq!(panel.selection(&[10, 20, 30]), &vec![10, 20, 30]);
    }

    #[test]
    fn reopening_after_a_single_sheet_was_printed_ticks_every_sheet_again() {
        let mut panel = PrintPanel::default();
        panel.choose(vec![20]);
        assert_eq!(panel.selection(&[10, 20, 30]), &vec![20]);
        panel.reopen();
        assert_eq!(panel.selection(&[10, 20, 30]), &vec![10, 20, 30]);
    }

    #[test]
    fn a_sheet_added_after_an_earlier_choice_is_ticked_on_the_next_open() {
        let mut panel = PrintPanel::default();
        panel.choose(vec![10, 20]);
        panel.reopen();
        assert_eq!(panel.selection(&[10, 20, 30]), &vec![10, 20, 30]);
    }

    #[test]
    fn a_deleted_sheet_is_dropped_from_the_ticks() {
        let mut panel = PrintPanel::default();
        panel.choose(vec![10, 20, 30]);
        assert_eq!(panel.selection(&[10, 30]), &vec![10, 30]);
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
