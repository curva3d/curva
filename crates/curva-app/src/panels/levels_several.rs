//! The "Several levels" form of the Levels panel: a number of levels, their name pattern, first
//! number, storey height, direction and start elevation, with the names and heights they would get
//! listed before Create makes them, as one undo step.

use crate::*;

/// The form's values, kept between frames while it is open. Heights are in the model's unit.
#[derive(Clone, Debug)]
pub(crate) struct SeveralForm {
    open: bool,
    count: usize,
    pattern: String,
    first: u32,
    storey: f64,
    up: bool,
    start: f64,
}

impl SeveralForm {
    /// The form as it opens: five levels above the current building's top, a storey apart.
    fn opened(unit: curva_document::Unit, start: f64) -> Self {
        Self {
            open: true,
            count: 5,
            pattern: "Level %<startNumber>%".to_owned(),
            first: 1,
            storey: 3000.0 / unit.millimetres(),
            up: true,
            start,
        }
    }
}

impl Default for SeveralForm {
    fn default() -> Self {
        Self {
            open: false,
            count: 5,
            pattern: String::new(),
            first: 1,
            storey: 3.0,
            up: true,
            start: 0.0,
        }
    }
}

fn form_id() -> egui::Id {
    egui::Id::new("several levels form")
}

impl Curva {
    /// The button that opens the form, beside New level.
    pub(crate) fn several_levels_button(&mut self, ui: &mut egui::Ui) {
        if ui
            .button(self.text.render(&Message::new("ui.levels.several")))
            .clicked()
        {
            let state = self.doc.state();
            let building = state.levels.current().and_then(|l| l.building);
            let start = state.levels.offered_elevation_in(building, state.unit);
            let form = SeveralForm::opened(state.unit, start);
            ui.ctx().data_mut(|d| d.insert_temp(form_id(), form));
        }
    }

    /// The form, when it is open: one frame's dialog. Create makes the levels; Cancel or Escape
    /// closes it.
    pub(crate) fn several_levels_dialog(&mut self, ctx: &egui::Context) {
        let mut form: SeveralForm = ctx.data(|d| d.get_temp(form_id())).unwrap_or_default();
        if !form.open {
            return;
        }
        let unit = self.doc.state().unit;
        let symbol = unit.symbol().to_owned();
        let building = self.doc.state().levels.current().and_then(|l| l.building);
        let preview: Vec<(String, f64)> = self.doc.state().levels.plan_several(
            form.count,
            &form.pattern,
            form.first,
            form.storey,
            form.up,
            form.start,
        );
        let title = self.text.render(&Message::new("ui.levels.several.title"));
        let create = self.text.render(&Message::new("ui.levels.several.create"));
        let cancel = self.text.render(&Message::new("ui.levels.several.cancel"));
        let choices = [ui_kit::main_choice(create), ui_kit::other_choice(cancel)];
        let answer = ui_kit::dialog(ctx, "several levels", &title, &choices, |ui| {
            ui_kit::form_row(
                ui,
                self.text.render(&Message::new("ui.levels.several.number")),
                |ui| {
                    ui.add(egui::DragValue::new(&mut form.count).range(1..=50));
                },
            );
            ui_kit::form_row(
                ui,
                self.text.render(&Message::new("ui.levels.several.name")),
                |ui| {
                    ui.text_edit_singleline(&mut form.pattern);
                },
            );
            ui_kit::form_row(
                ui,
                self.text.render(&Message::new("ui.levels.several.first")),
                |ui| {
                    ui.add(egui::DragValue::new(&mut form.first).range(0..=999));
                },
            );
            ui_kit::form_row(
                ui,
                self.text.render(&Message::new("ui.levels.several.storey")),
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut form.storey)
                            .speed(0.01)
                            .suffix(format!(" {symbol}")),
                    );
                },
            );
            ui_kit::form_row(
                ui,
                self.text.render(&Message::new("ui.levels.several.start")),
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut form.start)
                            .speed(0.01)
                            .suffix(format!(" {symbol}")),
                    );
                },
            );
            ui_kit::form_row(
                ui,
                self.text
                    .render(&Message::new("ui.levels.several.direction")),
                |ui| {
                    ui.radio_value(
                        &mut form.up,
                        true,
                        self.text.render(&Message::new("ui.levels.several.up")),
                    );
                    ui.radio_value(
                        &mut form.up,
                        false,
                        self.text.render(&Message::new("ui.levels.several.down")),
                    );
                },
            );
            ui.separator();
            for (name, height) in &preview {
                ui.label(format!("{name}    {height:.2} {symbol}"));
            }
        });
        ctx.data_mut(|d| d.insert_temp(form_id(), form.clone()));
        match answer {
            Some(0) => {
                let SeveralForm {
                    count,
                    pattern,
                    first,
                    storey,
                    up,
                    start,
                    ..
                } = form.clone();
                self.undoable(|doc| {
                    doc.add_levels(count, &pattern, first, storey, up, start, building);
                    doc.refresh_history();
                });
                form.open = false;
            }
            Some(_) => form.open = false,
            None => {}
        }
        ctx.data_mut(|d| d.insert_temp(form_id(), form));
    }
}
