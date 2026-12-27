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

/// What an input is to the object, as the curves are often all called the same.
#[derive(Debug, PartialEq)]
enum Role {
    /// Nothing to tell apart.
    None,
    /// A word from the catalogue: a loft's ends, a sweep's rails.
    Word(&'static str),
    /// Its place in a loft, counted from one.
    Place(usize),
}

/// The role of input `at` of `recipe`.
fn role_of(recipe: &Recipe, at: usize) -> Role {
    let rails = match recipe.maker() {
        history::LOFT => {
            return match at {
                0 => Role::Word("ui.properties.input_start"),
                at if at + 1 == recipe.inputs().len() => Role::Word("ui.properties.input_end"),
                at => Role::Place(at + 1),
            };
        }
        history::SWEEP1 => 1,
        history::SWEEP2 => 2,
        _ => 0,
    };
    if at < rails {
        Role::Word("ui.properties.input_rail")
    } else {
        Role::None
    }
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
        self.live_boolean(ui, id);
        self.out_of_date_note(ui, id);
        if let Some(chosen) = chosen {
            self.doc.select(&[chosen]);
        }
    }

    /// For a boolean that follows its solids: whether they no longer combine, and the buttons that
    /// show them to edit and that leave a plain solid.
    fn live_boolean(&mut self, ui: &mut egui::Ui, id: u64) {
        let mut objects = self.doc.state().objects.iter();
        let object = objects.find(|object| object.id == id);
        let Some(stale) = object.and_then(|o| o.live.as_ref()).map(|live| live.stale) else {
            return;
        };
        if stale {
            let note = Message::new("ui.properties.made_from_stale");
            ui.label(self.text.render(&note));
        }
        let commands = [
            ("ui.properties.edit_inputs", "EditBoolean"),
            ("ui.properties.break_link", "BreakBoolean"),
        ];
        // A row of its own, apart from the buttons at the panel's foot.
        ui.push_id("live boolean", |ui| self.command_buttons(ui, commands));
    }

    /// Says, once for each live result that could not be remade from its inputs, that its last
    /// good shape is kept.
    pub(crate) fn report_remake_failures(&mut self) {
        for id in self.doc.take_remake_failures() {
            let line = Message::with("error.remake_failed", vec![id.to_string()]);
            self.processor.note(self.text.render(&line));
        }

        // An object whose recipe cannot be followed says so once, when it happens (#913).
        for (id, reason) in self.doc.take_out_of_date() {
            let key = match reason {
                curva_document::OutOfDate::InputMissing => "error.out_of_date_input_missing",
                curva_document::OutOfDate::CannotRemake => "error.out_of_date_cannot_remake",
            };
            let line = self.text.render(&Message::with(key, vec![id.to_string()]));
            self.processor.note(line);
        }
    }

    /// Says that object `id` is out of date, when its recipe cannot be followed (#913).
    fn out_of_date_note(&self, ui: &mut egui::Ui, id: u64) {
        let out_of_date = self
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.out_of_date);
        if let Some(reason) = out_of_date {
            let key = match reason {
                curva_document::OutOfDate::InputMissing => {
                    "ui.properties.out_of_date_input_missing"
                }
                curva_document::OutOfDate::CannotRemake => {
                    "ui.properties.out_of_date_cannot_remake"
                }
            };
            ui.label(ui_kit::strong(self.text.render(&Message::new(key))));
        }
    }

    /// The command that made it. A maker from a newer Curva keeps the name in the file.
    fn maker_name(&self, recipe: &Recipe) -> String {
        let key = match recipe.maker() {
            history::LOFT => "ui.maker.loft",
            history::MIRROR => "ui.maker.mirror",
            history::OFFSET => "ui.maker.offset",
            history::MESH_OF => "ui.maker.mesh",
            history::REVOLVE => "ui.maker.revolve",
            history::EXTRUDE => "ui.maker.extrude",
            history::SWEEP1 => "ui.maker.sweep1",
            history::SWEEP2 => "ui.maker.sweep2",
            history::PLANAR => "ui.maker.planar",
            history::NETWORK => "ui.maker.network",
            history::PATCH => "ui.maker.patch",
            other => return other.to_owned(),
        };
        self.text.render(&Message::new(key))
    }

    fn inputs_listed(&self, recipe: &Recipe) -> Vec<Linked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let inputs = recipe.inputs();
        let row = |(at, input): (usize, &LoftInput)| {
            let role = match role_of(recipe, at) {
                Role::None => String::new(),
                Role::Word(key) => say(key),
                Role::Place(place) => place.to_string(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loft_names_its_ends_and_a_sweep_its_rails() {
        let start = Role::Word("ui.properties.input_start");
        let end = Role::Word("ui.properties.input_end");
        let rail = || Role::Word("ui.properties.input_rail");
        let roles = |recipe: Recipe| -> Vec<Role> {
            let count = recipe.inputs().len();
            (0..count).map(|at| role_of(&recipe, at)).collect()
        };
        let curves = [1, 2, 3].map(LoftInput::Linked).to_vec();
        assert_eq!(roles(Recipe::loft(curves)), [start, Role::Place(2), end]);
        let sweep = Recipe::sweep2(&[1, 2, 3]);
        assert_eq!(roles(sweep), [rail(), rail(), Role::None]);
        assert_eq!(roles(Recipe::planar(&[1])), [Role::None]);
    }
}
