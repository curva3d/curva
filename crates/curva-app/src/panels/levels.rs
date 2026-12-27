//! The Levels panel (spec `docs/specs/levels.md`): the building's floors, highest first, grouped by
//! building. Add one, rename it, type its height, delete it, add a sub-level under it, lock or hide
//! it, move it to a building, and click one to make it the level new walls are drawn on. Saved level
//! states are listed below. Each change is one undo step.

use crate::panels::opo_properties::committed_number;
use crate::*;

/// What a row asked for.
enum Change {
    Current(u64),
    Rename(u64, String),
    Height(u64, f64),
    Delete(u64),
    Shown(u64, bool),
    Locked(u64, bool),
    Linked(u64, bool),
    Isolate(u64),
    ShowAll,
    Building(u64, Option<u64>),
    Boundary(u64, Option<u64>),
    DuplicateLevel(u64),
    SelectLevel(u64),
    DuplicateBuilding(u64),
    /// Shows every level of a building, as the building menu's Show building does.
    ShowBuilding(u64),
    /// Adds a level to a building, a storey above its highest.
    AddLevelIn(u64, String),
    AddBuilding(String),
    AddSub(u64, String),
    SaveState(String),
    RestoreState(String),
    DeleteState(String),
}

/// One row of the panel: a level, its depth (1 for a sub-level) and the building it belongs to.
struct Row {
    id: u64,
    name: String,
    elevation: f64,
    walls: usize,
    shown: bool,
    locked: bool,
    linked: bool,
    depth: usize,
    building: Option<u64>,
    is_current: bool,
}

/// The first of `Level 2`, `Level 3`… (as `numbered` words it) that no level has.
fn free_name(
    levels: &curva_document::levels::Levels,
    numbered: impl Fn(usize) -> String,
) -> String {
    let mut n = levels.highest_first().len() + 1;
    while levels.named(&numbered(n)).is_some() {
        n += 1;
    }
    numbered(n)
}

/// The first of `Building 1`, `Building 2`… that no building has.
fn free_building_name(
    levels: &curva_document::levels::Levels,
    numbered: impl Fn(usize) -> String,
) -> String {
    let mut n = levels.buildings().len() + 1;
    while levels.buildings().iter().any(|b| b.name == numbered(n)) {
        n += 1;
    }
    numbered(n)
}

/// The levels in the order the panel shows them: each level, then its sub-levels, highest first.
fn display_order(levels: &curva_document::levels::Levels) -> Vec<(u64, usize)> {
    let mut out = Vec::new();
    for root in levels
        .highest_first()
        .into_iter()
        .filter(|l| l.parent.is_none())
    {
        out.push((root.id, 0));
        for child in levels
            .highest_first()
            .into_iter()
            .filter(|l| l.parent == Some(root.id))
        {
            out.push((child.id, 1));
        }
    }
    out
}

impl Curva {
    pub(crate) fn levels_panel(&mut self, ui: &mut egui::Ui) {
        self.several_levels_dialog(ui.ctx());
        let state = self.doc.state();
        let unit = state.unit;
        let symbol = unit.symbol().to_owned();
        let speed = unit.tolerance() * 100.0;
        let current = state.levels.current().map(|l| l.id);
        let buildings: Vec<(u64, String)> = state
            .levels
            .buildings()
            .iter()
            .map(|b| (b.id, b.name.clone()))
            .collect();
        let mut rows: Vec<Row> = Vec::new();
        for (id, depth) in display_order(&state.levels) {
            let Some(level) = state.levels.get(id) else {
                continue;
            };
            // A sub-level belongs to the building of its parent.
            let building = match level.parent.and_then(|p| state.levels.get(p)) {
                Some(parent) => parent.building,
                None => level.building,
            };
            rows.push(Row {
                id,
                name: level.name.clone(),
                elevation: level.elevation,
                walls: self.doc.walls_on_level(id).len() + self.doc.plain_on_level(id).len(),
                shown: !level.hidden,
                locked: level.locked,
                linked: self.doc.state().levels.linked(level.id),
                depth,
                building,
                is_current: current == Some(id),
            });
        }
        let model = self.text.render(&Message::new("ui.levels.model"));
        let mut change = None;
        if buildings.is_empty() {
            for row in &rows {
                self.level_row(ui, row, &symbol, speed, &buildings, &model, &mut change);
            }
        } else {
            for (building_id, building_name) in &buildings {
                self.building_heading(ui, *building_id, building_name, &mut change);
                for row in rows.iter().filter(|r| r.building == Some(*building_id)) {
                    self.level_row(ui, row, &symbol, speed, &buildings, &model, &mut change);
                }
            }
            if rows.iter().any(|r| r.building.is_none()) {
                ui.label(ui_kit::strong(&model));
                for row in rows.iter().filter(|r| r.building.is_none()) {
                    self.level_row(ui, row, &symbol, speed, &buildings, &model, &mut change);
                }
            }
        }
        self.level_toolbar(ui, rows.is_empty(), &mut change);
        self.states_section(ui, &mut change);
        if let Some(change) = change {
            self.apply_change(change);
        }
    }

    /// A building's heading: its name, boundary and duplicate buttons, and a menu to show it, add a level
    /// in it or duplicate it.
    fn building_heading(
        &mut self,
        ui: &mut egui::Ui,
        building_id: u64,
        building_name: &str,
        change: &mut Option<Change>,
    ) {
        ui.horizontal(|ui| {
            ui.label(ui_kit::strong(building_name));
            if ui
                .small_button(self.text.render(&Message::new("ui.levels.set_boundary")))
                .clicked()
            {
                let miss = ui.make_persistent_id(("boundary-miss", building_id));
                match self.selected_closed_curve() {
                    Some(curve) => {
                        ui.data_mut(|d| d.remove::<bool>(miss));
                        *change = Some(Change::Boundary(building_id, Some(curve)));
                    }
                    None => {
                        ui.data_mut(|d| d.insert_temp(miss, true));
                    }
                }
            }
            if ui
                .small_button(self.text.render(&Message::new("ui.levels.clear_boundary")))
                .clicked()
            {
                *change = Some(Change::Boundary(building_id, None));
            }
            if ui
                .small_button(self.text.render(&Message::new("ui.levels.duplicate")))
                .clicked()
            {
                *change = Some(Change::DuplicateBuilding(building_id));
            }
            let miss = ui.make_persistent_id(("boundary-miss", building_id));
            if ui.data(|d| d.get_temp::<bool>(miss)).unwrap_or(false) {
                ui.label(self.text.render(&Message::new("ui.levels.select_closed")));
            }
        })
        .response
        .context_menu(|ui| {
            if ui
                .button(self.text.render(&Message::new("ui.levels.show_building")))
                .clicked()
            {
                *change = Some(Change::ShowBuilding(building_id));
                ui.close();
            }
            if ui
                .button(self.text.render(&Message::new("ui.levels.add")))
                .clicked()
            {
                let levels = &self.doc.state().levels;
                let name = free_name(levels, |n| {
                    let numbered = Message::with("ui.levels.numbered", vec![n.to_string()]);
                    self.text.render(&numbered)
                });
                *change = Some(Change::AddLevelIn(building_id, name));
                ui.close();
            }
            if ui
                .button(self.text.render(&Message::new("ui.levels.duplicate")))
                .clicked()
            {
                *change = Some(Change::DuplicateBuilding(building_id));
                ui.close();
            }
        });
    }

    /// Makes one change from the panel, as one undo step.
    fn apply_change(&mut self, change: Change) {
        let mut refused: Option<&'static str> = None;
        self.undoable(|doc| {
            match change {
                Change::Current(id) => {
                    doc.set_current_level(id);
                }
                Change::SelectLevel(id) => {
                    let mut ids = doc.walls_on_level(id);
                    ids.extend(doc.plain_on_level(id));
                    doc.select(&ids);
                }
                Change::Shown(id, shown) => {
                    doc.set_level_hidden(id, !shown);
                }
                Change::Linked(id, linked) => {
                    doc.set_level_linked(id, linked);
                }
                Change::Locked(id, locked) => {
                    doc.set_level_locked(id, locked);
                }
                Change::Isolate(id) => {
                    doc.isolate_level(id);
                }
                Change::ShowAll => {
                    doc.show_all_levels();
                }
                Change::Rename(id, name) => {
                    doc.rename_level(id, &name);
                }
                Change::Height(id, height) => {
                    if !doc.set_level_elevation(id, height) {
                        refused = Some("ui.levels.height_refused");
                    }
                }
                Change::Delete(id) => {
                    if !doc.remove_level(id) {
                        refused = Some("ui.levels.delete_refused");
                    }
                }
                Change::Building(id, building) => {
                    doc.put_level_in_building(id, building);
                }
                Change::DuplicateLevel(id) => {
                    doc.duplicate_level(id);
                }
                other => Self::apply_building(doc, other, &mut refused),
            }
            // Walls move and stretch with their levels.
            doc.refresh_history();
        });
        if let Some(key) = refused {
            let line = self.text.render(&Message::new(key));
            self.processor.note(line);
        }
    }

    /// Applies the building, sub-level and saved-state changes, inside the undo step `apply_change` opens.
    fn apply_building(
        doc: &mut curva_document::Document,
        change: Change,
        refused: &mut Option<&'static str>,
    ) {
        match change {
            Change::ShowBuilding(id) => {
                let shown: Vec<u64> = doc
                    .state()
                    .levels
                    .all()
                    .iter()
                    .filter(|l| l.building == Some(id))
                    .map(|l| l.id)
                    .collect();
                for level in shown {
                    doc.set_level_hidden(level, false);
                }
            }
            Change::AddLevelIn(id, name) => {
                let levels = &doc.state().levels;
                let elevation = levels.offered_elevation_in(Some(id), doc.state().unit);
                match doc.add_level(&name, elevation) {
                    Some(level) => {
                        doc.put_level_in_building(level, Some(id));
                    }
                    None => *refused = Some("ui.levels.add_refused"),
                }
            }
            Change::DuplicateBuilding(id) => {
                doc.duplicate_building(id);
            }
            Change::Boundary(id, curve) => {
                doc.set_building_boundary(id, curve);
            }
            Change::AddBuilding(name) => {
                if doc.add_building(&name, 0.0).is_none() {
                    *refused = Some("ui.levels.building_refused");
                }
            }
            Change::AddSub(id, name) => {
                let step = 1500.0 / doc.state().unit.millimetres();
                if doc.add_sub_level(id, &name, step).is_none() {
                    *refused = Some("ui.levels.sub_refused");
                }
            }
            Change::SaveState(name) => {
                doc.save_level_state(&name);
            }
            Change::RestoreState(name) => {
                doc.restore_level_state(&name);
            }
            Change::DeleteState(name) => {
                doc.delete_level_state(&name);
            }
            // The level changes are applied by apply_change, which hands these to this function.
            Change::Current(_)
            | Change::Shown(..)
            | Change::Linked(..)
            | Change::Locked(..)
            | Change::Isolate(_)
            | Change::ShowAll
            | Change::Rename(..)
            | Change::Height(..)
            | Change::Delete(_)
            | Change::Building(..)
            | Change::DuplicateLevel(_)
            | Change::SelectLevel(_) => {}
        }
    }

    /// One level's row: its indent, radio, eye, lock, isolate, building, sub-level button, name,
    /// height and delete.
    #[allow(clippy::too_many_arguments)]
    fn level_row(
        &self,
        ui: &mut egui::Ui,
        row: &Row,
        symbol: &str,
        speed: f64,
        buildings: &[(u64, String)],
        model: &str,
        change: &mut Option<Change>,
    ) {
        let response = ui.horizontal(|ui| {
            self.level_switches(ui, row, buildings, model, change);
            self.level_name_height(ui, row, symbol, speed, change);
        });
        response
            .response
            .context_menu(|ui| self.level_menu(ui, row, change));
    }

    /// The buttons above the saved states: add a level, several levels, show all and add a building.
    fn level_toolbar(&mut self, ui: &mut egui::Ui, empty: bool, change: &mut Option<Change>) {
        let add = if empty {
            "ui.levels.add_ground"
        } else {
            "ui.levels.add"
        };
        ui.horizontal(|ui| {
            if ui.button(self.text.render(&Message::new(add))).clicked() {
                self.add_level();
            }
            self.several_levels_button(ui);
            if ui
                .button(self.text.render(&Message::new("ui.levels.show_all")))
                .clicked()
            {
                *change = Some(Change::ShowAll);
            }
            if ui
                .button(self.text.render(&Message::new("ui.levels.add_building")))
                .clicked()
            {
                *change = Some(Change::AddBuilding(self.next_building_name()));
            }
        });
    }

    /// The building chooser of a level row.
    fn building_choice(
        &self,
        ui: &mut egui::Ui,
        row: &Row,
        buildings: &[(u64, String)],
        model: &str,
        change: &mut Option<Change>,
    ) {
        let id = row.id;
        if !buildings.is_empty() {
            let selected = row
                .building
                .and_then(|b| buildings.iter().find(|(bid, _)| *bid == b))
                .map_or_else(|| model.to_owned(), |(_, n)| n.clone());
            let mut choice = row.building;
            ui_kit::dropdown(ui, ("level-building", id), selected, |ui| {
                ui_kit::pick(ui, &mut choice, None, model);
                for (bid, name) in buildings {
                    ui_kit::pick(ui, &mut choice, Some(*bid), name.as_str());
                }
            });
            if choice != row.building {
                *change = Some(Change::Building(id, choice));
            }
        }
    }

    /// The row's radio, eye, lock, isolate, duplicate, building and sub-level buttons.
    fn level_switches(
        &self,
        ui: &mut egui::Ui,
        row: &Row,
        buildings: &[(u64, String)],
        model: &str,
        change: &mut Option<Change>,
    ) {
        let id = row.id;
        if row.depth > 0 {
            ui.add_space(ui_kit::SECTION_GAP);
        }
        if ui.radio(row.is_current, "").clicked() {
            *change = Some(Change::Current(id));
        }
        // The same eye as the Layers panel: an open eye when the level is shown, a shut one
        // when it is hidden. The current level cannot be hidden, so its eye is greyed.
        let hint = if row.shown {
            self.text.render(&Message::new("ui.levels.hide"))
        } else {
            self.text.render(&Message::new("ui.levels.show"))
        };
        let eye = ui.add_enabled_ui(!row.is_current, |ui| {
            ui_kit::icon_button(
                ui,
                if row.shown { "show" } else { "hide" },
                ui_kit::TOOL_BUTTON,
                &hint,
            )
            .clicked()
        });
        if row.is_current {
            eye.response
                .on_disabled_hover_text(self.text.render(&Message::new("ui.levels.current_shown")));
        } else if eye.inner {
            *change = Some(Change::Shown(id, !row.shown));
        }
        let lock = if row.locked {
            "ui.levels.unlock"
        } else {
            "ui.levels.lock"
        };
        if ui
            .small_button(self.text.render(&Message::new(lock)))
            .clicked()
        {
            *change = Some(Change::Locked(id, !row.locked));
        }
        let mut linked = row.linked;
        if ui_kit::toggle(
            ui,
            &mut linked,
            self.text.render(&Message::new("ui.levels.linked")),
        )
        .changed()
        {
            *change = Some(Change::Linked(id, linked));
        }
        if ui
            .small_button(self.text.render(&Message::new("ui.levels.isolate")))
            .clicked()
        {
            *change = Some(Change::Isolate(id));
        }
        if ui
            .small_button(self.text.render(&Message::new("ui.levels.duplicate")))
            .clicked()
        {
            *change = Some(Change::DuplicateLevel(id));
        }
        self.building_choice(ui, row, buildings, model, change);
        if row.depth == 0
            && ui
                .small_button(self.text.render(&Message::new("ui.levels.add_sub")))
                .clicked()
        {
            *change = Some(Change::AddSub(id, self.next_sub_name()));
        }
    }

    /// The row's name, height, unit and delete button.
    fn level_name_height(
        &self,
        ui: &mut egui::Ui,
        row: &Row,
        symbol: &str,
        speed: f64,
        change: &mut Option<Change>,
    ) {
        let id = row.id;
        let key = ui.make_persistent_id(("level-name", id));
        let mut text = ui
            .data(|d| d.get_temp::<String>(key))
            .unwrap_or_else(|| row.name.clone());
        let response =
            ui.add(egui::TextEdit::singleline(&mut text).desired_width(ui_kit::FIELD_WIDTH));
        if response.changed() {
            ui.data_mut(|d| d.insert_temp(key, text.clone()));
        }
        if response.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(key));
            if text != row.name {
                *change = Some(Change::Rename(id, text));
            }
        }
        let key = ui.make_persistent_id(("level-height", id));
        if let Some(height) = committed_number(ui, key, row.elevation, -1e9..=1e9, speed) {
            *change = Some(Change::Height(id, height));
        }
        ui.label(symbol);
        let delete = self.text.render(&Message::new("ui.levels.delete"));
        let button = ui.add_enabled(row.walls == 0, egui::Button::new(delete));
        if row.walls > 0 {
            let why = Message::with("ui.levels.has_walls", vec![row.walls.to_string()]);
            button.on_disabled_hover_text(self.text.render(&why));
        } else if button.clicked() {
            *change = Some(Change::Delete(id));
        }
    }

    /// The row's right-click menu: make current, show or hide, isolate, select its objects,
    /// duplicate and delete. A level with objects on it cannot be deleted, and says why.
    fn level_menu(&self, ui: &mut egui::Ui, row: &Row, change: &mut Option<Change>) {
        let id = row.id;
        let text = |key: &str| self.text.render(&Message::new(key));
        let make_current = ui.add_enabled(
            !row.is_current,
            egui::Button::new(text("ui.levels.make_current")),
        );
        if make_current.clicked() {
            *change = Some(Change::Current(id));
            ui.close();
        }
        let shown = if row.shown {
            "ui.levels.hide"
        } else {
            "ui.levels.show"
        };
        let toggle = ui.add_enabled(!row.is_current, egui::Button::new(text(shown)));
        if toggle.clicked() {
            *change = Some(Change::Shown(id, !row.shown));
            ui.close();
        }
        if ui.button(text("ui.levels.isolate")).clicked() {
            *change = Some(Change::Isolate(id));
            ui.close();
        }
        if ui.button(text("ui.levels.select_objects")).clicked() {
            *change = Some(Change::SelectLevel(id));
            ui.close();
        }
        if ui.button(text("ui.levels.duplicate")).clicked() {
            *change = Some(Change::DuplicateLevel(id));
            ui.close();
        }
        let why = (row.walls > 0).then(|| {
            self.text.render(&Message::with(
                "ui.levels.has_walls",
                vec![row.walls.to_string()],
            ))
        });
        let delete = ui.add_enabled(why.is_none(), egui::Button::new(text("ui.levels.delete")));
        let delete = match why {
            Some(why) => delete.on_disabled_hover_text(why),
            None => delete,
        };
        if delete.clicked() {
            *change = Some(Change::Delete(id));
            ui.close();
        }
    }

    /// The saved level states: a name and a save button, then each state with restore and delete.
    fn states_section(&self, ui: &mut egui::Ui, change: &mut Option<Change>) {
        let names = self.doc.level_state_names();
        ui.separator();
        ui.label(ui_kit::strong(
            self.text.render(&Message::new("ui.levels.states")),
        ));
        let key = ui.make_persistent_id("level-state-name");
        ui.horizontal(|ui| {
            let mut text = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_default();
            let response =
                ui.add(egui::TextEdit::singleline(&mut text).desired_width(ui_kit::FIELD_WIDTH));
            if response.changed() {
                ui.data_mut(|d| d.insert_temp(key, text.clone()));
            }
            let save = ui.button(self.text.render(&Message::new("ui.levels.save_state")));
            if save.clicked() && !text.trim().is_empty() {
                *change = Some(Change::SaveState(text.trim().to_owned()));
                ui.data_mut(|d| d.remove::<String>(key));
            }
        });
        for name in names {
            ui.horizontal(|ui| {
                ui.label(name.as_str());
                if ui
                    .button(self.text.render(&Message::new("ui.levels.restore")))
                    .clicked()
                {
                    *change = Some(Change::RestoreState(name.clone()));
                }
                if ui
                    .button(self.text.render(&Message::new("ui.levels.delete")))
                    .clicked()
                {
                    *change = Some(Change::DeleteState(name.clone()));
                }
            });
        }
    }

    /// The first selected object that is a closed curve, for a building's boundary.
    fn selected_closed_curve(&self) -> Option<u64> {
        self.selected_shapes()
            .into_iter()
            .find_map(|(id, shape)| match shape {
                Shape::Curve(curve) if curve.is_closed().unwrap_or(false) => Some(id),
                _ => None,
            })
    }

    /// The name the next sub-level gets: `Sub-level 2`, `Sub-level 3`… that no level has.
    fn next_sub_name(&self) -> String {
        free_name(&self.doc.state().levels, |n| {
            self.text.render(&Message::with(
                "ui.levels.sub_numbered",
                vec![n.to_string()],
            ))
        })
    }

    /// The name the next building gets: `Building 1`, `Building 2`… that no building has.
    fn next_building_name(&self) -> String {
        free_building_name(&self.doc.state().levels, |n| {
            self.text.render(&Message::with(
                "ui.levels.building_numbered",
                vec![n.to_string()],
            ))
        })
    }

    /// Adds the ground floor, or a level a storey above the highest.
    fn add_level(&mut self) {
        let levels = &self.doc.state().levels;
        let name = if levels.is_empty() {
            self.text.render(&Message::new("ui.levels.ground"))
        } else {
            free_name(levels, |n| {
                let numbered = Message::with("ui.levels.numbered", vec![n.to_string()]);
                self.text.render(&numbered)
            })
        };
        // The new level goes in the building of the current level, a storey above its highest.
        let building = levels.current().and_then(|l| l.building);
        let elevation = levels.offered_elevation_in(building, self.doc.state().unit);
        let mut refused = None;
        self.undoable(|doc| {
            match doc.add_level(&name, elevation) {
                Some(id) => {
                    doc.put_level_in_building(id, building);
                }
                None => refused = Some("ui.levels.add_refused"),
            }
            doc.refresh_history();
        });
        if let Some(key) = refused {
            let line = self.text.render(&Message::new(key));
            self.processor.note(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, Curva, free_name};
    use curva_document::Document;

    #[test]
    fn a_new_level_takes_a_number_no_level_has() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0);
        doc.add_level("Level 3", 3000.0);
        let name = free_name(&doc.state().levels, |n| format!("Level {n}"));
        assert_eq!(name, "Level 4");
    }

    #[test]
    fn a_level_sub_level_or_building_that_cannot_be_added_says_why() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let tower = doc.add_building("Tower", 0.0).expect("a building");
        let mut refused = None;
        Curva::apply_building(
            &mut doc,
            Change::AddSub(ground, String::new()),
            &mut refused,
        );
        assert_eq!(refused, Some("ui.levels.sub_refused"));
        let mut refused = None;
        Curva::apply_building(&mut doc, Change::AddBuilding(String::new()), &mut refused);
        assert_eq!(refused, Some("ui.levels.building_refused"));
        let mut refused = None;
        Curva::apply_building(
            &mut doc,
            Change::AddLevelIn(tower, "Ground".to_owned()),
            &mut refused,
        );
        assert_eq!(refused, Some("ui.levels.add_refused"));
    }

    #[test]
    fn a_sub_level_with_a_new_name_is_added_and_nothing_is_said() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let mut refused = None;
        Curva::apply_building(
            &mut doc,
            Change::AddSub(ground, "Mezzanine".to_owned()),
            &mut refused,
        );
        assert_eq!(refused, None);
        assert_eq!(doc.state().levels.all().len(), 2);
    }
}
