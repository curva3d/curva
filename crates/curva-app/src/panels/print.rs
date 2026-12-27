//! The Print panel (spec `drawing-output.md` §1; Rhino 8's Print dialog as a panel): which
//! layouts, colour or black, a PDF or the printer, and a preview of the page as it will print.

use crate::*;
use curva_commands::{JobColour, Margin, PrintJob, PrintOutput, PrintTo};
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
    /// The margin kept clear on each edge of the paper a page is fitted to.
    margin: Margin,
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
    /// Notes on saved choices this build does not know, shown until the person picks one again.
    notices: Vec<&'static str>,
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

/// Colour as displayed or everything black, and a PDF or the printer.
fn print_choices(
    ui: &mut egui::Ui,
    panel: &mut PrintPanel,
    say: &dyn Fn(&'static str) -> String,
    scale: Option<f64>,
) {
    let before = (panel.colour, panel.paper);
    for key in &panel.notices {
        ui.label(say(key));
    }
    output_choices(ui, panel, say, scale);
    ui.horizontal(|ui| {
        for (value, key) in [
            (JobColour::Colour, "ui.print.display"),
            (JobColour::Grey, "ui.print.grey"),
            (JobColour::Black, "ui.print.black"),
        ] {
            ui_kit::pick(ui, &mut panel.colour, value, say(key));
        }
    });
    // Once the person picks a colour or a paper, the note about the saved one is no longer true.
    if (panel.colour, panel.paper) != before {
        panel.notices.clear();
    }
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
    let key = super::print_preview::PreviewKey::of(
        doc,
        chosen[page_index],
        crate::printing::print_colour(panel.colour),
    );
    let fields = curva_document::fields::FieldContext::now(doc.path());
    let output = panel.output();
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
        // On a chosen paper the preview is that paper, with the margin and the sheet's place on
        // it, as the print job makes them; otherwise the sheet alone, in its own shape.
        let fixed = crate::printing::sheet_is_fixed(doc, chosen[page_index]);
        let place = output.paper.map(|paper| {
            curva_viewport::print::placement(
                page.size,
                crate::printing::paper_millimetres(paper),
                output.margin.millimetres(),
                fixed,
            )
        });
        let shape = place.map_or(page.size, |place| place.paper);
        let width = ui.available_width().max(120.0);
        let aspect = (shape[1] / shape[0].max(1e-9)) as f32;
        let height = (width * aspect).min(ui_kit::MOST_PREVIEW_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
        match place {
            Some(place) => super::print_preview::paint_placed(ui, page, rect, &place),
            None => super::print_preview::paint_page(ui, page, rect),
        }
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
        let panel = &mut self.print_panel;
        let chosen = panel
            .chosen
            .get_or_insert_with(|| layouts.iter().map(|(id, _)| *id).collect());
        chosen.retain(|id| layouts.iter().any(|(l, _)| l == id));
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
        let scale = first_scale(&self.doc, chosen, panel.paper);
        print_choices(ui, panel, &say, scale);
        let chosen = panel.chosen.clone().unwrap_or_default();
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
        let busy = panel.saving.is_some();
        let go = ui
            .add_enabled(
                !chosen.is_empty() && !busy,
                egui::Button::new(say("ui.print.go")),
            )
            .clicked();
        let export = ui
            .add_enabled(
                !chosen.is_empty() && !busy,
                egui::Button::new(say("ui.print.export_drawing")),
            )
            .clicked();
        let export_colour = panel.colour;
        if let Some(key) = print_notice(&self.doc, &chosen) {
            ui.label(say(key));
        }
        if !chosen.is_empty() {
            page_preview(ui, &self.doc, panel, &chosen, &say);
            let missing = panel.preview.unhatched().to_vec();
            self.notice_unhatched(&missing);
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

/// The scale the first ticked sheet is drawn at on the chosen paper, as a fraction (0.5 is half
/// size); `None` when the sheets keep their own size.
fn first_scale(doc: &Document, chosen: &[u64], paper: Option<usize>) -> Option<f64> {
    let paper = PAPER_SIZES.get(paper?)?;
    let sheet = doc
        .layouts()
        .iter()
        .find(|l| chosen.first() == Some(&l.id))?;
    let page = sheet.size.map(|side| side * sheet.unit.millimetres());
    let paper = paper.size.map(|side| side * paper.unit.millimetres());
    Some(curva_viewport::print::fit_scale(page, paper))
}

/// The output size: a paper to fit each page to, or the sheet's own, and whether line widths
/// scale with it. The scale is shown, so that a reduced print is not taken for a full one.
fn output_choices(
    ui: &mut egui::Ui,
    panel: &mut PrintPanel,
    say: &dyn Fn(&'static str) -> String,
    scale: Option<f64>,
) {
    ui.horizontal(|ui| {
        ui.label(say("ui.print.output_size"));
        let current = match panel.paper.and_then(|index| PAPER_SIZES.get(index)) {
            Some(paper) => paper.name.to_owned(),
            None => say("ui.print.as_sheet"),
        };
        ui_kit::dropdown(ui, "print_paper", current, |ui| {
            if ui_kit::choice(ui, panel.paper.is_none(), say("ui.print.as_sheet")).clicked() {
                panel.paper = None;
            }
            for (index, paper) in PAPER_SIZES.iter().enumerate() {
                if ui_kit::choice(ui, panel.paper == Some(index), paper.name).clicked() {
                    panel.paper = Some(index);
                }
            }
        });
        if let Some(scale) = scale {
            ui.label(format!("{} {:.0} %", say("ui.print.scale"), scale * 100.0));
        }
    });
    let mut scaled = !panel.keep_widths;
    if ui_kit::toggle(ui, &mut scaled, say("ui.print.scale_lines")).changed() {
        panel.keep_widths = !scaled;
    }
    margin_choices(ui, panel, say);
}

/// The margin kept clear on each edge of the paper: none, normal, the printer's minimum, or one
/// the user types in millimetres.
fn margin_choices(ui: &mut egui::Ui, panel: &mut PrintPanel, say: &dyn Fn(&'static str) -> String) {
    ui.horizontal(|ui| {
        ui.label(say("ui.print.margins"));
        let current = match panel.margin {
            Margin::None => say("ui.print.none"),
            Margin::Normal => say("ui.print.margin_normal"),
            Margin::PrinterMinimum => say("ui.print.margin_minimum"),
            Margin::Own(_) => say("ui.print.margin_own"),
        };
        ui_kit::dropdown(ui, "print_margin", current, |ui| {
            for (margin, key) in [
                (Margin::None, "ui.print.none"),
                (Margin::Normal, "ui.print.margin_normal"),
                (Margin::PrinterMinimum, "ui.print.margin_minimum"),
            ] {
                if ui_kit::choice(ui, panel.margin == margin, say(key)).clicked() {
                    panel.margin = margin;
                }
            }
            let own = matches!(panel.margin, Margin::Own(_));
            if ui_kit::choice(ui, own, say("ui.print.margin_own")).clicked() && !own {
                panel.margin = Margin::Own(10.0);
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
        // A saved colour or paper this build does not know is not guessed at: the colour prints in
        // colour and the paper falls back to the sheet's own size, and the panel says so.
        let mut notices = Vec::new();
        let known_colour = matches!(choices.colour.as_str(), "Colour" | "Grey" | "Black");
        if !known_colour {
            notices.push("ui.print.unknown_colour");
        }
        let paper = PAPER_SIZES.iter().position(|p| p.name == choices.paper);
        if paper.is_none() && !choices.paper.is_empty() {
            notices.push("ui.print.unknown_paper");
        }
        Self {
            colour: match choices.colour.as_str() {
                "Grey" => JobColour::Grey,
                "Black" => JobColour::Black,
                _ => JobColour::Colour,
            },
            paper,
            notices,
            keep_widths: choices.keep_widths,
            margin: match choices.margin.as_str() {
                "Normal" => Margin::Normal,
                "PrinterMinimum" => Margin::PrinterMinimum,
                "Own" => Margin::Own(choices.margin_mm),
                _ => Margin::None,
            },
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
            margin: match self.margin {
                Margin::None => "None",
                Margin::Normal => "Normal",
                Margin::PrinterMinimum => "PrinterMinimum",
                Margin::Own(_) => "Own",
            }
            .to_owned(),
            margin_mm: match self.margin {
                Margin::Own(mm) => mm,
                _ => 0.0,
            },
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
    fn a_typed_margin_survives_a_session() {
        let panel = PrintPanel {
            margin: Margin::Own(12.5),
            ..Default::default()
        };
        let again = PrintPanel::from_choices(&panel.remembered());
        assert_eq!(again.margin, Margin::Own(12.5));
        assert_eq!(again.output().margin, Margin::Own(12.5));
    }

    #[test]
    fn an_older_settings_file_with_no_print_choices_prints_as_before() {
        let panel = PrintPanel::from_choices(&crate::theme::PrintChoices::default());
        assert_eq!(panel.colour, JobColour::Colour);
        assert_eq!(panel.paper, None);
        assert!(!panel.keep_widths, "line widths scale by default");
    }
}

#[cfg(test)]
mod saved_choice_tests {
    use super::*;
    use crate::theme::PrintChoices;

    fn saved(colour: &str, paper: &str) -> PrintChoices {
        PrintChoices {
            colour: colour.to_owned(),
            paper: paper.to_owned(),
            keep_widths: false,
            printer: false,
            each_sheet: false,
            ..PrintChoices::default()
        }
    }

    /// A paper this build does not know falls back to the sheet's own size, and the panel says so.
    #[test]
    fn an_unknown_saved_paper_falls_back_to_the_sheet_and_says_so() {
        let panel = PrintPanel::from_choices(&saved("Grey", "A9 Imaginary"));
        assert_eq!(panel.paper, None, "the sheet's own size");
        assert_eq!(panel.notices, vec!["ui.print.unknown_paper"]);
        assert_eq!(panel.colour, JobColour::Grey, "the known colour is kept");
    }

    /// A colour this build does not know prints in colour, and the panel says so.
    #[test]
    fn an_unknown_saved_colour_prints_in_colour_and_says_so() {
        let panel = PrintPanel::from_choices(&saved("Sepia", "A3"));
        assert_eq!(panel.colour, JobColour::Colour);
        assert_eq!(panel.notices, vec!["ui.print.unknown_colour"]);
        assert_eq!(panel.paper, PAPER_SIZES.iter().position(|p| p.name == "A3"));
    }

    /// Known choices, and no paper chosen, say nothing.
    #[test]
    fn known_or_unset_choices_say_nothing() {
        assert!(
            PrintPanel::from_choices(&saved("Black", "A3"))
                .notices
                .is_empty()
        );
        assert!(
            PrintPanel::from_choices(&saved("Colour", ""))
                .notices
                .is_empty()
        );
    }
}
