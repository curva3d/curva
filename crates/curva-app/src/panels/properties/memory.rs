//! What the one selected object remembers: how it was made, what it is made from, and what is made
//! from it (plan step 7b, spec `object-memory.md`). A click on one of them selects it.

use crate::*;
use curva_document::{LoftInput, Recipe, history};

/// A row of the lists: an object still in the model, or a copy the record keeps.
struct Linked {
    object: Option<u64>,
    name: String,
    /// What it is to the object, such as the curve a loft starts at.
    role: String,
}

impl Curva {
    /// "Made by", "Made from" and "Used by", each only when there is something to say.
    pub(super) fn memory_properties(&mut self, ui: &mut egui::Ui, id: u64) {
        let recipe = self.doc.recipe_of(id);
        let made_from = recipe.as_ref().map(|recipe| self.inputs_listed(recipe));
        let used_by = self.doc.made_with(id).into_iter().map(|user| Linked {
            object: Some(user),
            name: self.object_title(user),
            role: String::new(),
        });
        let used_by: Vec<Linked> = used_by.collect();
        let mut chosen = None;
        if let Some(recipe) = &recipe {
            let by = self.text.render(&Message::new("ui.properties.made_by"));
            ui_kit::fact_row(ui, &by, &self.maker_name(recipe));
        }
        if let Some(rows) = made_from {
            let heading = ["ui.properties.made_from", "ui.properties.made_from_hint"];
            chosen = self.linked_rows(ui, heading, &rows);
        }
        if !used_by.is_empty() {
            let heading = ["ui.properties.used_by", "ui.properties.used_by_hint"];
            chosen = self.linked_rows(ui, heading, &used_by).or(chosen);
        }
        if let Some(chosen) = chosen {
            self.doc.select(&[chosen]);
        }
    }

    /// The command that made it. A maker from a newer Curva keeps the name in the file.
    fn maker_name(&self, recipe: &Recipe) -> String {
        let key = match recipe.maker() {
            history::LOFT => "ui.maker.loft",
            history::MIRROR => "ui.maker.mirror",
            history::OFFSET => "ui.maker.offset",
            history::MESH_OF => "ui.maker.mesh",
            other => return other.to_owned(),
        };
        self.text.render(&Message::new(key))
    }

    fn inputs_listed(&self, recipe: &Recipe) -> Vec<Linked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let inputs = recipe.inputs();
        let last = inputs.len().saturating_sub(1);
        let row = |(at, input): (usize, &LoftInput)| {
            // Which end of the loft a curve is at, as they are often all called the same.
            let role = match at {
                _ if !recipe.is_loft() => String::new(),
                0 => say("ui.properties.input_start"),
                at if at == last => say("ui.properties.input_end"),
                at => (at + 1).to_string(),
            };
            match input {
                LoftInput::Linked(object) => Linked {
                    object: Some(*object),
                    name: self.object_title(*object),
                    role,
                },
                LoftInput::Copied(curve) => Linked {
                    object: None,
                    name: self.text.render(&Message::new(curve_kind(curve))),
                    role: say("ui.properties.input_kept"),
                },
            }
        };
        inputs.iter().enumerate().map(row).collect()
    }

    /// A heading with a quiet word on what the list is for, then a row for each object. Returns
    /// the one clicked.
    fn linked_rows(
        &self,
        ui: &mut egui::Ui,
        [heading, hint]: [&'static str; 2],
        rows: &[Linked],
    ) -> Option<u64> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::panel_title(ui, &say(heading), &say(hint));
        let mut chosen = None;
        for (at, row) in rows.iter().enumerate() {
            let response = ui_kit::list_row(ui, false, false, |ui| {
                ui.add_space(ui_kit::CONTROL_PAD);
                let role = |ui: &mut egui::Ui| {
                    if !row.role.is_empty() {
                        ui_kit::row_words(ui, ui_kit::quiet(row.role.as_str()));
                    }
                };
                ui_kit::row_marks(ui, role, |ui| {
                    if row.object.is_some() {
                        ui_kit::row_words(ui, row.name.as_str());
                    } else {
                        ui_kit::row_words(ui, ui_kit::quiet(row.name.as_str()));
                    }
                });
            });
            if let Some(name) = ["0", "1", "2", "3"].get(at) {
                ui_checks::note_spot(ui.ctx(), (heading, name), response.rect);
            }
            if response.clicked() {
                chosen = row.object.or(chosen);
            }
        }
        chosen
    }
}
