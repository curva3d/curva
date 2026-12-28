//! The Print panel (spec `drawing-output.md` §1; Rhino 8's Print dialog as a panel): which
//! layouts, colour or black, a PDF or the printer, and a preview of the page as it will print.

use crate::*;
use curva_commands::{JobColour, PrintJob, PrintOutput, PrintTo};
use curva_document::layouts::PAPER_SIZES;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

/// What the Print panel holds between frames.
#[derive(Default)]
pub(crate) struct PrintPanel {
    /// The layouts ticked to print; `None` until the panel first opens, when every one is ticked.
    chosen: Option<Vec<u64>>,
    /// The colours it prints in.
    colour: JobColour,
    /// The index in PAPER_SIZES of the paper each page is fitted to; `None` for the sheet's own size.
    paper: Option<usize>,
    /// Whether line widths stay as set when a page is drawn smaller.
    keep_widths: bool,
    /// The margin kept clear on each edge of the paper.
    margin: curva_commands::Margin,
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
fn print_choices(
    ui: &mut egui::Ui,
    panel: &mut PrintPanel,
    say: &dyn Fn(&'static str) -> String,
    scale: Option<f64>,
    too_big: Option<(String, Option<usize>)>,
) {
    output_choices(ui, panel, say, scale, too_big);
    ui_kit::setting(ui, &say("ui.print.colour"), None, |ui| {
        let words = [
            say("ui.print.display"),
            say("ui.print.grey"),
            say("ui.print.black"),
        ];
        let colours = [JobColour::Colour, JobColour::Grey, JobColour::Black];
        let chosen = colours.iter().position(|colour| *colour == panel.colour);
        if let Some(index) = ui_kit::segmented(ui, &words, chosen.unwrap_or(0)) {
            panel.colour = colours[index];
        }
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
    let key = super::print_preview::PreviewKey::of(
        doc,
        chosen[page_index],
        crate::printing::print_colour(panel.colour),
    );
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
    if let Some((page, strokes)) = page {
        let width = ui.available_width();
        let aspect = (page.size[1] / page.size[0].max(1e-9)) as f32;
        // Never taller than leaves room for the arrows: the page is drawn whole inside whatever is left.
        let room = ui.available_height() - ui_kit::ROW - ui_kit::ITEM_GAP;
        let height = (width * aspect).min(room.max(ui_kit::ROW));
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
        super::print_preview::paint_page(ui, page, strokes, rect);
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
            let chosen = panel.chosen.clone().unwrap_or_default();
            let margin = panel.margin.millimetres();
            let scale = first_scale(doc, &chosen, panel.paper, margin);
            let too_big = too_big_sheet(doc, &chosen, panel.paper, margin);
            ui_kit::setting_rows(ui, |ui| print_choices(ui, panel, say, scale, too_big));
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
            colour: panel.colour,
            output: panel.output(),
            to: if panel.printer {
                PrintTo::Printer
            } else if panel.each_sheet {
                PrintTo::PdfEachSheet(String::new())
            } else {
                PrintTo::Pdf(String::new())
            },
        };
        let export_colour = panel.colour;
        if !chosen.is_empty() {
            let missing = panel.preview.unhatched().to_vec();
            self.notice_unhatched(&missing);
        }
        if cancel {
            self.closing = self.layout.panel_of(layout::Piece::Print);
        }
        let remembered = self.print_panel.remembered();
        if self.settings.print != remembered {
            self.settings.print = remembered;
            self.save_settings();
        }
        self.act_on_buttons(go, export, job, export_colour, &chosen);
    }

    /// Prints or saves the job the Print button asked for, or exports the ticked layouts to one
    /// DXF or DWG file, one sheet each, as drawn on their sheets.
    fn act_on_buttons(
        &mut self,
        go: bool,
        export: bool,
        job: PrintJob,
        colour: JobColour,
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
                colour,
                output: Default::default(),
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

impl PrintPanel {
    /// The output size the panel's choices make.
    fn output(&self) -> PrintOutput {
        PrintOutput {
            paper: self.paper.and_then(|index| PAPER_SIZES.get(index).copied()),
            scale_widths: !self.keep_widths,
            margin: self.margin,
        }
    }
}

/// A paper's size in millimetres, as it lies.
fn paper_mm(paper: &curva_document::layouts::PaperSize) -> [f64; 2] {
    paper.size.map(|side| side * paper.unit.millimetres())
}

/// Whether a sheet has a fixed scale on any of its details, so that it keeps that scale on paper.
fn sheet_is_fixed(doc: &Document, id: u64) -> bool {
    doc.layouts()
        .iter()
        .any(|l| l.id == id && l.details.iter().any(|d| d.scale.is_some()))
}

/// Whether a sheet of `size` millimetres fits the printable area of `paper` with `margin`, in
/// either orientation.
fn fits_paper(size: [f64; 2], paper: [f64; 2], margin: f64) -> bool {
    let area = curva_viewport::print::margin::printable_area(paper, margin);
    let fits = |a: [f64; 2]| size[0] <= a[0] && size[1] <= a[1];
    fits(area) || fits([area[1], area[0]])
}

/// The first ticked sheet with a fixed scale that is too big for the chosen paper, with the index
/// of the smallest paper it fits (`None` when no paper in the list does).
fn too_big_sheet(
    doc: &Document,
    chosen: &[u64],
    paper: Option<usize>,
    margin: f64,
) -> Option<(String, Option<usize>)> {
    let chosen_paper = PAPER_SIZES.get(paper?)?;
    let sheet = doc.layouts().iter().find(|l| {
        chosen.contains(&l.id)
            && sheet_is_fixed(doc, l.id)
            && !fits_paper(
                l.size.map(|s| s * l.unit.millimetres()),
                paper_mm(chosen_paper),
                margin,
            )
    })?;
    let size = sheet.size.map(|s| s * sheet.unit.millimetres());
    let suggested = PAPER_SIZES
        .iter()
        .enumerate()
        .filter(|(_, p)| fits_paper(size, paper_mm(p), margin))
        .min_by(|(_, a), (_, b)| {
            let area = |p: &curva_document::layouts::PaperSize| {
                let [w, h] = paper_mm(p);
                w * h
            };
            area(a).total_cmp(&area(b))
        })
        .map(|(index, _)| index);
    Some((sheet.name.clone(), suggested))
}

/// The scale the first ticked sheet is drawn at on the chosen paper, as a fraction (0.5 is half
/// size); `None` when the sheets keep their own size. A sheet with a fixed scale keeps it.
fn first_scale(doc: &Document, chosen: &[u64], paper: Option<usize>, margin: f64) -> Option<f64> {
    let paper = PAPER_SIZES.get(paper?)?;
    let sheet = doc
        .layouts()
        .iter()
        .find(|l| chosen.first() == Some(&l.id))?;
    if sheet_is_fixed(doc, sheet.id) {
        return Some(1.0);
    }
    let page = sheet.size.map(|side| side * sheet.unit.millimetres());
    let area = curva_viewport::print::margin::printable_area(paper_mm(paper), margin);
    Some(curva_viewport::print::fit_scale(page, area))
}

/// The output size: a paper to fit each page to, or the sheet's own, and whether line widths
/// scale with it. The scale is shown, so that a reduced print is not taken for a full one.
fn output_choices(
    ui: &mut egui::Ui,
    panel: &mut PrintPanel,
    say: &dyn Fn(&'static str) -> String,
    scale: Option<f64>,
    too_big: Option<(String, Option<usize>)>,
) {
    ui_kit::setting(ui, &say("ui.print.output_size"), None, |ui| {
        // Before the list, so that the list stays where it is as the scale comes and goes.
        if let Some(scale) = scale {
            let percent = if (scale - 1.0).abs() < 1e-9 {
                format!("{} 100 %", say("ui.print.scale"))
            } else {
                format!(
                    "{} {:.0} %, {}",
                    say("ui.print.prints_at"),
                    scale * 100.0,
                    say("ui.print.not_to_scale")
                )
            };
            ui.label(ui_kit::quiet(percent));
        }
        if let Some((name, suggested)) = too_big {
            ui.label(ui_kit::quiet(format!(
                "{}: {name}",
                say("ui.print.too_big")
            )));
            if let Some(index) = suggested {
                let label = format!("{} {}", say("ui.print.use_paper"), PAPER_SIZES[index].name);
                if ui.button(label).clicked() {
                    panel.paper = Some(index);
                }
            }
        }
        let current = match panel.paper.and_then(|index| PAPER_SIZES.get(index)) {
            Some(paper) => paper.name.to_owned(),
            None => say("ui.print.as_sheet"),
        };
        ui_kit::dropdown(ui, "print_paper", current, |ui| {
            ui_kit::pick(ui, &mut panel.paper, None, say("ui.print.as_sheet"));
            for (index, paper) in PAPER_SIZES.iter().enumerate() {
                ui_kit::pick(ui, &mut panel.paper, Some(index), paper.name);
            }
        });
    });
    margin_choices(ui, panel, say);
    let mut scaled = !panel.keep_widths;
    if ui_kit::setting_switch(ui, &mut scaled, &say("ui.print.scale_lines"), None) {
        panel.keep_widths = !scaled;
    }
}

/// The margin kept clear on each edge of the paper: a preset, or one the user types in mm.
fn margin_choices(ui: &mut egui::Ui, panel: &mut PrintPanel, say: &dyn Fn(&'static str) -> String) {
    use curva_commands::Margin;
    ui_kit::setting(ui, &say("ui.print.margins"), None, |ui| {
        let current = match panel.margin {
            Margin::None => say("ui.print.none"),
            Margin::Normal => say("ui.print.margin_normal"),
            Margin::PrinterMinimum => say("ui.print.margin_minimum"),
            Margin::Own(_) => say("ui.print.margin_own"),
        };
        ui_kit::dropdown(ui, "print_margin", current, |ui| {
            ui_kit::pick(ui, &mut panel.margin, Margin::None, say("ui.print.none"));
            ui_kit::pick(
                ui,
                &mut panel.margin,
                Margin::Normal,
                say("ui.print.margin_normal"),
            );
            ui_kit::pick(
                ui,
                &mut panel.margin,
                Margin::PrinterMinimum,
                say("ui.print.margin_minimum"),
            );
            let own = matches!(panel.margin, Margin::Own(_));
            if !own {
                ui_kit::pick(
                    ui,
                    &mut panel.margin,
                    Margin::Own(10.0),
                    say("ui.print.margin_own"),
                );
            }
        });
        if let Margin::Own(mm) = panel.margin {
            let mut typed = mm;
            let unit = say("ui.print.margin_mm");
            let field = egui::DragValue::new(&mut typed)
                .range(0.0..=100.0)
                .suffix(format!(" {unit}"));
            if ui.add(field).changed() {
                panel.margin = Margin::Own(typed);
            }
        }
    });
}

impl PrintPanel {
    /// The panel as the last session left it: the colour, paper, line widths and destination, but
    /// no sheets ticked.
    pub(crate) fn from_choices(choices: &crate::theme::PrintChoices) -> Self {
        Self {
            colour: match choices.colour.as_str() {
                "Grey" => JobColour::Grey,
                "Black" => JobColour::Black,
                _ => JobColour::Colour,
            },
            paper: PAPER_SIZES.iter().position(|p| p.name == choices.paper),
            keep_widths: choices.keep_widths,
            printer: choices.printer,
            each_sheet: choices.each_sheet,
            ..Default::default()
        }
    }

    /// The choices to remember for the next session: all but which sheets are ticked.
    pub(crate) fn remembered(&self) -> crate::theme::PrintChoices {
        let colour = match self.colour {
            JobColour::Colour => "Colour",
            JobColour::Grey => "Grey",
            JobColour::Black => "Black",
        };
        crate::theme::PrintChoices {
            colour: colour.to_owned(),
            paper: self
                .paper
                .and_then(|index| PAPER_SIZES.get(index))
                .map_or_else(String::new, |paper| paper.name.to_owned()),
            keep_widths: self.keep_widths,
            printer: self.printer,
            each_sheet: self.each_sheet,
        }
    }
}

#[cfg(test)]
mod remembered_tests {
    use super::*;

    #[test]
    fn the_choices_survive_a_session_but_not_the_ticked_sheets() {
        let mut panel = PrintPanel {
            colour: JobColour::Grey,
            paper: PAPER_SIZES.iter().position(|p| p.name == "A3"),
            keep_widths: true,
            chosen: Some(vec![1, 2]),
            ..Default::default()
        };
        panel.printer = true;
        let kept = panel.remembered();
        let again = PrintPanel::from_choices(&kept);
        assert_eq!(again.colour, JobColour::Grey);
        assert_eq!(again.paper, panel.paper);
        assert!(again.keep_widths);
        assert!(again.printer);
        assert_eq!(again.chosen, None, "which sheets are ticked is not kept");
    }

    #[test]
    fn an_older_settings_file_with_no_print_choices_prints_as_before() {
        let panel = PrintPanel::from_choices(&crate::theme::PrintChoices::default());
        assert_eq!(panel.colour, JobColour::Colour);
        assert_eq!(panel.paper, None);
        assert!(!panel.keep_widths, "line widths scale by default");
    }
}
