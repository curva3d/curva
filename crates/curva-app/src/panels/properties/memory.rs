//! What the one selected object remembers: how it was made, what it is made from, and what is made
//! from it (plan step 7b, spec `object-memory.md`). A click on one of them selects it.

use crate::*;
use curva_architecture::links::{self, MadeFrom};
use curva_document::units::prompt_number;
use curva_document::{LoftInput, Recipe, history};

/// Where a click on a row goes.
#[derive(Clone)]
enum Goes {
    /// To objects still in the model, which it selects.
    Objects(Vec<u64>),
    /// To the Levels panel.
    Levels,
    /// Nowhere: it only tells.
    Nowhere,
    /// Nowhere: it is a copy the record keeps of what is gone.
    Kept,
}

/// A row of the lists.
struct Linked {
    goes: Goes,
    name: String,
    icon: &'static str,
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
        let mut made_from = recipe
            .as_ref()
            .map_or_else(Vec::new, |recipe| self.inputs_listed(recipe));
        made_from.extend(self.building_parts(id));
        let mut used_by = self.followers(id);
        used_by.extend(self.doc.made_with(id).into_iter().map(|user| {
            let nothing = String::new();
            self.linked_object(user, nothing)
        }));
        let mut chosen = None;
        if let Some(recipe) = &recipe {
            let by = self.text.render(&Message::new("ui.properties.made_by"));
            ui_kit::fact_row(ui, &by, &self.maker_name(recipe));
        }
        if !made_from.is_empty() {
            let heading = ["ui.properties.made_from", "ui.properties.made_from_hint"];
            chosen = self.linked_rows(ui, heading, &made_from);
        }
        if !used_by.is_empty() {
            let heading = ["ui.properties.used_by", "ui.properties.used_by_hint"];
            chosen = self.linked_rows(ui, heading, &used_by).or(chosen);
        }
        self.live_boolean(ui, id);
        self.out_of_date_note(ui, id);
        match chosen {
            Some(Goes::Objects(ids)) => self.doc.select(&ids),
            Some(Goes::Levels) => self.open_piece(layout::Piece::Levels),
            Some(Goes::Nowhere | Goes::Kept) | None => {}
        }
    }

    /// The row of one object in the model, which is `role` to the one selected.
    fn linked_object(&self, id: u64, role: String) -> Linked {
        Linked {
            goes: Goes::Objects(vec![id]),
            name: self.object_title(id),
            icon: self.object_icon(id),
            role,
        }
    }

    /// What a wall, a door, a window or a slab is made from, and what a dimension measures.
    fn building_parts(&self, id: u64) -> Vec<Linked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let count = |key, count: usize| {
            let message = Message::with(key, vec![count.to_string()]);
            self.text.render(&message)
        };
        let drawn = |key, points| Linked {
            goes: Goes::Nowhere,
            name: say(key),
            icon: "curve",
            role: count("ui.properties.link_points", points),
        };
        let level = |level: u64, role| {
            let held = self.doc.state().levels.get(level);
            Linked {
                goes: Goes::Levels,
                name: held.map_or_else(String::new, |level| level.name.clone()),
                icon: "levels",
                role: say(role),
            }
        };
        let row = |from: MadeFrom| match from {
            MadeFrom::Path(points) => drawn("ui.properties.link_path", points),
            MadeFrom::Outline(points) => drawn("ui.properties.link_outline", points),
            MadeFrom::Base(id) => level(id, "ui.properties.link_base"),
            MadeFrom::Top(id) => level(id, "ui.properties.link_top"),
            MadeFrom::Host(wall) => self.linked_object(wall, say("ui.properties.link_host")),
            MadeFrom::Joined(walls) => {
                let role = say("ui.properties.link_joined");
                self.together(walls, "ui.properties.link_walls", role)
            }
        };
        let measured = links::measured_by(&self.doc, id).into_iter();
        let measured =
            measured.map(|object| self.linked_object(object, say("ui.properties.link_measured")));
        let parts = links::made_from(&self.doc, id).into_iter().map(row);
        parts.chain(measured).collect()
    }

    /// The doors and windows in a wall, each with its size, and the dimensions tied to an object.
    fn followers(&self, id: u64) -> Vec<Linked> {
        let unit = self.doc.state().unit.millimetres();
        let sized = |opening: u64| {
            let size = self.doc.opo_object(opening).and_then(links::opening_size);
            let size = size.map(|size| size.map(|mm| prompt_number(mm / unit)).join(" × "));
            self.linked_object(opening, size.unwrap_or_default())
        };
        let mut rows: Vec<Linked> = self.doc.hosted_by(id).into_iter().map(sized).collect();
        let dimensions = links::dimensions_of(&self.doc, id);
        if !dimensions.is_empty() {
            let key = "ui.properties.link_dimensions";
            rows.push(self.together(dimensions, key, String::new()));
        }
        rows
    }

    /// One row for objects of a kind, counted under `key` when there are several.
    fn together(&self, ids: Vec<u64>, key: &'static str, role: String) -> Linked {
        let mut row = self.linked_object(ids[0], role);
        if ids.len() > 1 {
            let count = Message::with(key, vec![ids.len().to_string()]);
            row.name = self.text.render(&count);
            row.goes = Goes::Objects(ids);
        }
        row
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

    /// Says, once for each live result that could not be remade from its inputs, what it is and
    /// that its last good shape is kept, and selects those objects so the person can find them.
    pub(crate) fn report_remake_failures(&mut self) {
        let failed = self.doc.take_remake_failures();
        for &id in &failed {
            if let Some(line) = self.remake_failure_line(id) {
                self.processor.note(line);
            }
        }
        if !failed.is_empty() {
            self.doc.select(&failed);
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

    /// The line for object `id`, which could not be remade: the kind of object (the command that
    /// made it) and its name when it has one. `None` when the object is gone.
    fn remake_failure_line(&self, id: u64) -> Option<String> {
        let state = self.doc.state();
        let object = state.objects.iter().find(|o| o.id == id)?;
        let kind = self
            .doc
            .recipe_of(id)
            .map(|recipe| self.maker_name(&recipe))
            .unwrap_or_default();
        let name = object.name.trim();
        let line = if name.is_empty() {
            Message::with("error.remake_failed", vec![kind])
        } else {
            Message::with("error.remake_failed.named", vec![kind, name.to_owned()])
        };
        Some(self.text.render(&line))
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
                LoftInput::Linked(object) => self.linked_object(*object, role),
                LoftInput::Copied(curve) => Linked {
                    goes: Goes::Kept,
                    icon: "curve",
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
    ) -> Option<Goes> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::linked_group(ui, &say(heading), &say(hint));
        let mut chosen = None;
        for (at, row) in rows.iter().enumerate() {
            let faint = matches!(row.goes, Goes::Kept);
            let goes = matches!(row.goes, Goes::Objects(_) | Goes::Levels);
            let response = ui_kit::linked_row(ui, row.icon, &row.name, &row.role, (goes, faint));
            if let Some(name) = ["0", "1", "2", "3"].get(at) {
                ui_checks::note_spot(ui.ctx(), (heading, name), response.rect);
            }
            if response.clicked() {
                chosen = Some(row.goes.clone());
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
