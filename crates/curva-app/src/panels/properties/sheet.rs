//! What Properties shows with nothing selected on an open sheet: its number, name, paper and folder
//! (plan `ui-frame.md` §7e).

use crate::panels::layouts::{lying, paper_words};
use crate::*;
use curva_document::layout_folders::NUMBER;
use curva_document::layouts::PAPER_SIZES;

impl Curva {
    /// The open sheet `id`, each value to change in place.
    pub(super) fn sheet_properties(&mut self, ui: &mut egui::Ui, id: u64) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let Some(index) = self.doc.layouts().iter().position(|l| l.id == id) else {
            return;
        };
        let layout = self.doc.layouts()[index].clone();
        let title = sheets::layout_title(&self.text, &layout, index);
        ui_kit::panel_title(ui, &title, &say("ui.properties.this_sheet"));
        let key = ui.scope_id().with(("sheet", id));
        let typed = |ui: &mut egui::Ui, name: String, shown: &str, part: &str| {
            ui_kit::field_row(ui, &name, |ui| {
                ui_kit::typed_value(ui, key.with(part), shown)
            })
        };
        let name = typed(ui, say("ui.layer.name"), &title, "name");
        let number = layout.number().unwrap_or_default();
        let number = typed(ui, say("ui.properties.sheet_number"), number, "number");

        let [w, h] = layout.size;
        let mut landscape = w > h;
        let mut resized = None;
        let mut paper = layout.paper_name();
        ui_kit::field_row(ui, &say("ui.layouts.paper"), |ui| {
            ui_kit::dropdown(ui, "sheet paper", paper_words(&layout), |ui| {
                for option in PAPER_SIZES {
                    if ui_kit::pick(ui, &mut paper, Some(option.name), option.name).changed() {
                        resized = Some((lying(option.size, landscape), option.unit));
                    }
                }
            });
        });
        let ways = ["ui.properties.sheet_upright", "ui.properties.sheet_across"].map(say);
        ui_kit::field_row(ui, &say("ui.properties.sheet_lies"), |ui| {
            let shown = ways[usize::from(landscape)].clone();
            ui_kit::dropdown(ui, "sheet lies", shown, |ui| {
                for (across, word) in [false, true].into_iter().zip(&ways) {
                    if ui_kit::pick(ui, &mut landscape, across, word.as_str()).changed() {
                        resized = Some((lying(layout.size, across), layout.unit));
                    }
                }
            });
        });
        let folder = layout.folder().map(str::to_owned);
        let mut into = folder.clone();
        let none = say("ui.layouts.no_folder");
        ui_kit::field_row(ui, &say("ui.layouts.folder"), |ui| {
            let shown = folder.clone().unwrap_or_else(|| none.clone());
            ui_kit::dropdown(ui, "sheet folder", shown, |ui| {
                ui_kit::pick(ui, &mut into, None, none);
                for option in self.doc.layout_folders() {
                    ui_kit::pick(ui, &mut into, Some(option.clone()), option);
                }
            });
        });

        if let Some(name) = name {
            self.undoable(|doc| doc.rename_layout(id, name));
        }
        if let Some(number) = number {
            self.undoable(|doc| {
                doc.set_layout_text(id, NUMBER, number.trim());
            });
        }
        if let Some((size, unit)) = resized {
            self.resize_sheet(id, size, unit);
        }
        if into != folder {
            self.undoable(|doc| doc.place_layout(id, into.as_deref(), None));
        }
    }
}
