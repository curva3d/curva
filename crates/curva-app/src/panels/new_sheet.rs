//! The New layout window: the paper, which way it lies, how many details it starts with and
//! whether it has a title block. It opens from the Layouts panel's toolbar and keeps its choices
//! for the next sheet; the `Layout` command asks the same at the prompt.

use crate::*;
use curva_commands::commands::{new_sheet, usual_paper};
use curva_document::layouts::{PAPER_SIZES, PaperSize};

/// Whether the window is open, and the choices kept for the next sheet.
pub(crate) struct NewSheet {
    pub(crate) open: bool,
    /// The paper chosen before; until then, the usual one for the model's unit.
    paper: Option<PaperSize>,
    landscape: bool,
    details: usize,
    title_block: bool,
}

impl Default for NewSheet {
    fn default() -> Self {
        Self {
            open: false,
            paper: None,
            landscape: true,
            details: 1,
            title_block: false,
        }
    }
}

/// How many details a new sheet can start with.
const DETAIL_COUNTS: [&str; 5] = ["0", "1", "2", "3", "4"];

impl Curva {
    /// The window, while it is open. Create, or Return, makes the sheet and opens it.
    pub(crate) fn new_sheet_window(&mut self, ctx: &egui::Context) {
        if !self.frames.layouts_ui.new_sheet.open {
            return;
        }
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let buttons = [
            ui_kit::main_choice(say("ui.layouts.create")),
            ui_kit::other_choice(say("ui.layouts.cancel")),
        ];
        let sheet = &mut self.frames.layouts_ui.new_sheet;
        let mut paper = sheet.paper.unwrap_or_else(|| usual_paper(&self.doc));
        let title = say("ui.layout.new");
        let answer = ui_kit::dialog(ctx, "new layout", &title, &buttons, |ui| {
            sheet_choices(ui, sheet, &mut paper, &say);
        });
        sheet.paper = Some(paper);
        let (landscape, details, block) = (sheet.landscape, sheet.details, sheet.title_block);
        if answer.is_some() {
            sheet.open = false;
        }
        if answer == Some(0) {
            self.undoable(|doc| {
                new_sheet(doc, paper, landscape, details, block);
            });
            let done = Message::with("done.layout", vec![paper.name.to_owned()]);
            let line = self.text.render(&done);
            self.processor.note(line);
        }
    }
}

/// The window's rows.
fn sheet_choices(
    ui: &mut egui::Ui,
    sheet: &mut NewSheet,
    paper: &mut PaperSize,
    say: &dyn Fn(&'static str) -> String,
) {
    ui_kit::form_row(ui, say("ui.layouts.paper"), |ui| {
        ui_kit::dropdown(ui, "new sheet paper", paper.name, |ui| {
            for size in PAPER_SIZES {
                ui_kit::pick(ui, paper, size, size.name);
            }
        })
    });
    ui_kit::form_row(ui, say("ui.layouts.orientation"), |ui| {
        let words = [say("ui.layouts.portrait"), say("ui.layouts.landscape")];
        ui_kit::either(ui, &mut sheet.landscape, words)
    });
    ui_kit::form_row(ui, say("ui.layouts.details"), |ui| {
        let counts = DETAIL_COUNTS.map(str::to_owned);
        if let Some(count) = ui_kit::segmented(ui, &counts, sheet.details) {
            sheet.details = count;
        }
    });
    ui_kit::form_row(ui, say("ui.layouts.title_block"), |ui| {
        let words = [say("ui.layouts.no_block"), say("ui.layouts.with_block")];
        ui_kit::either(ui, &mut sheet.title_block, words)
    });
}
