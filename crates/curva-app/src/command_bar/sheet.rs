//! The sheet the bar's dots open: every command of the tab under its groups' names, each with its
//! icon and full name, and a dot by those on the bar. It closes on Escape, on a click outside or
//! when a command starts; the pin keeps it open (`docs/specs/ui-frame.md`, step 4).

use super::carry::Carried;
use super::{BarGroup, CommandTab, TAB_GROUPS};
use crate::*;

/// Whether the sheet is open, and what is typed in it.
#[derive(Default)]
pub(crate) struct Sheet {
    pub(crate) open: bool,
    /// Whether it stays open when a command starts or the pointer goes elsewhere.
    pub(crate) pinned: bool,
    typed: String,
    /// The group whose dots were pressed, which stay marked.
    at: usize,
    /// Whether the list has still to scroll to that group.
    go_to: bool,
}

/// What was done in the sheet.
#[derive(Default)]
struct Answer {
    run: Option<&'static str>,
    /// Put on the bar, or taken off it.
    turned: Option<(BarGroup, &'static str)>,
    reset: bool,
    /// Whether the commands' names are to stand on the bar.
    names: Option<bool>,
    close: bool,
    pin: bool,
}

/// The commands of `tab` in the rows the sheet shows them in, `columns` to a row: a new row starts
/// where a new kind of command does.
pub(super) fn rows(tab: &CommandTab, columns: usize) -> Vec<Vec<&'static str>> {
    let mut rows: Vec<Vec<&'static str>> = vec![Vec::new()];
    for name in tab.commands {
        let full = rows.last().is_some_and(|row| row.len() >= columns.max(1));
        if full || tab.lines_before.contains(name) {
            rows.push(Vec::new());
        }
        if let Some(row) = rows.last_mut() {
            row.push(*name);
        }
    }
    rows
}

/// The commands of `tab` whose name holds `typed`, in any case.
fn found(tab: &CommandTab, typed: &str) -> Vec<&'static str> {
    let typed = typed.to_lowercase();
    tab.commands
        .iter()
        .filter(|name| name.to_lowercase().contains(&typed))
        .copied()
        .collect()
}

fn field_id() -> egui::Id {
    egui::Id::NULL.with("command sheet search")
}

impl Sheet {
    /// Opens it at group `index` of the tab, or closes it when it is open there.
    pub(crate) fn toggle(&mut self, index: usize) {
        if self.open {
            *self = Self {
                pinned: self.pinned,
                ..Self::default()
            };
        } else {
            self.open = true;
            self.at = index;
            self.go_to = true;
        }
    }

    /// Whether group `index`'s dots opened it.
    pub(super) fn opened_by(&self, index: usize) -> bool {
        self.open && self.at == index
    }

    /// Whether its search has the keyboard, so that keys are not taken as shortcuts.
    pub(crate) fn has_keys(&self, ctx: &egui::Context) -> bool {
        self.open && ctx.memory(|memory| memory.has_focus(field_id()))
    }
}

impl Curva {
    /// Draws the sheet beside the bar at `bar`, while it is open.
    pub(super) fn command_sheet(&mut self, ctx: &egui::Context, bar: egui::Rect) {
        if !self.command_bar.sheet.open {
            return;
        }
        let escape = (!self.command_bar.sheet.pinned || self.command_bar.sheet.has_keys(ctx))
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut sheet = std::mem::take(&mut self.command_bar.sheet);
        let mut answer = Answer::default();
        let shown = ui_kit::sheet(ctx, "command sheet", bar, self.window_rect, |ui| {
            self.sheet_head(ui, &mut sheet, &mut answer);
            self.sheet_commands(ui, &mut sheet, &mut answer);
            self.sheet_foot(ui, &mut answer);
        });
        // The dots that opened it are on the bar, and a menu opened from it is part of it.
        let elsewhere = shown.clicked_elsewhere()
            && answer.turned.is_none()
            && !egui::Popup::is_any_open(ctx)
            && !ctx
                .pointer_interact_pos()
                .is_some_and(|at| bar.contains(at));
        if answer.pin {
            sheet.pinned = !sheet.pinned;
        }
        let done = !sheet.pinned && (answer.run.is_some() || elsewhere);
        if answer.close || escape || done {
            sheet = Sheet {
                pinned: sheet.pinned && !answer.close,
                ..Sheet::default()
            };
            ctx.memory_mut(|memory| memory.surrender_focus(field_id()));
        }
        self.command_bar.sheet = sheet;
        if let Some((group, name)) = answer.turned {
            self.turn_on_bar(group, name);
        }
        if let Some(names) = answer.names {
            self.settings.bar.no_names = !names;
            self.save_settings();
        }
        if answer.reset {
            self.settings.bar.reset();
            self.save_settings();
        }
        if let Some(name) = answer.run {
            self.run_from_button(name);
        }
    }

    /// Puts `command` on `group` of the bar, or takes it off.
    pub(super) fn turn_on_bar(&mut self, group: BarGroup, command: &str) {
        if self.settings.bar.has(group, command) {
            self.settings.bar.remove(group, command);
        } else {
            self.settings.bar.add(group, command);
        }
        self.save_settings();
    }

    /// The search, the tab's name with how many commands it has, the pin and the cross.
    fn sheet_head(&self, ui: &mut egui::Ui, sheet: &mut Sheet, answer: &mut Answer) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let group = self.command_bar.showing();
        let count: usize = group.tabs.iter().map(|tab| tab.commands.len()).sum();
        ui.horizontal(|ui| {
            ui.add(
                ui_kit::field(&mut sheet.typed)
                    .id(field_id())
                    .hint_text(say("ui.sheet.find"))
                    .desired_width(ui_kit::SHEET_FIELD),
            );
            let count = Message::with("ui.sheet.count", vec![say(group.name), count.to_string()]);
            ui.label(ui_kit::quiet(self.text.render(&count)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let close = self.about("ui.sheet.close");
                answer.close =
                    ui_kit::sheet_button(ui, icons::panels::cross, false, close).clicked();
                let pin = self.about("ui.sheet.pin");
                answer.pin =
                    ui_kit::sheet_button(ui, icons::panels::pin, sheet.pinned, pin).clicked();
            });
        });
    }

    /// The commands: the tab's under its groups' names or, while something is typed, those of
    /// every tab that have it in their name.
    fn sheet_commands(&self, ui: &mut egui::Ui, sheet: &mut Sheet, answer: &mut Answer) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let columns = ui_kit::sheet_columns(ui.available_width());
        let typed = sheet.typed.trim().to_owned();
        let room = ui.available_height() - ui_kit::ROW - 2.0 * ui_kit::ROW_GAP;
        ui_kit::scroll_list(ui, room, |ui| {
            let tabs: Vec<&'static CommandTab> = if typed.is_empty() {
                self.command_bar.showing().tabs.iter().collect()
            } else {
                TAB_GROUPS.iter().flat_map(|group| group.tabs).collect()
            };
            let mut any = false;
            for (index, tab) in tabs.into_iter().enumerate() {
                let rows = if typed.is_empty() {
                    rows(tab, columns)
                } else {
                    let found = found(tab, &typed);
                    found.chunks(columns).map(<[_]>::to_vec).collect()
                };
                if rows.is_empty() {
                    continue;
                }
                any = true;
                let heading = ui_kit::sheet_heading(ui, say(tab.name));
                if typed.is_empty() && sheet.go_to && sheet.at == index {
                    heading.scroll_to_me(Some(egui::Align::Min));
                    sheet.go_to = false;
                }
                for row in rows {
                    self.sheet_row(ui, (tab, &row, columns), answer);
                }
            }
            if !any {
                ui.label(ui_kit::quiet(say("ui.search.none")));
            }
        });
    }

    fn sheet_row(
        &self,
        ui: &mut egui::Ui,
        (tab, row, columns): (&'static CommandTab, &[&'static str], usize),
        answer: &mut Answer,
    ) {
        for (place, name) in ui_kit::sheet_places(ui, columns).into_iter().zip(row) {
            let stands = self.settings.bar.group_of(tab, name);
            let on_bar = stands.is_some();
            let response = ui_kit::sheet_command(ui, place, name, on_bar);
            ui_checks::note_spot(ui.ctx(), ("sheet", *name), place);
            response.dnd_set_drag_payload(Carried {
                command: name,
                from: None,
            });
            if response.clicked() {
                answer.run = Some(*name);
            }
            let response = ui_kit::described(response, || self.about_command(ui.ctx(), name));
            response.context_menu(|ui| {
                if self.bar_item(ui, on_bar) {
                    answer.turned = Some((stands.unwrap_or(BarGroup::Tab(tab)), *name));
                }
            });
        }
    }

    /// The item that puts a command on the bar, or takes it off; returns whether it was chosen.
    pub(super) fn bar_item(&self, ui: &mut egui::Ui, on_bar: bool) -> bool {
        let key = if on_bar {
            "ui.bar.remove"
        } else {
            "ui.bar.add"
        };
        let chosen = ui_kit::menu_item(ui, true, self.text.render(&Message::new(key)), None);
        if chosen.clicked() {
            ui.close();
        }
        chosen.clicked()
    }

    /// How to change the bar, and the way back to the one Curva starts with.
    fn sheet_foot(&self, ui: &mut egui::Ui, answer: &mut Answer) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui.horizontal(|ui| {
            ui.label(ui_kit::caption(say("ui.sheet.how")));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let reset = ui.add_enabled(
                    self.settings.bar.changed(),
                    egui::Button::new(say("ui.bar.reset")),
                );
                answer.reset = reset.clicked();
                let mut names = !self.settings.bar.no_names;
                let chip = ui_kit::toggle(ui, &mut names, say("ui.bar.names"));
                ui_checks::note_spot(ui.ctx(), ("sheet", "names"), chip.rect);
                answer.names = chip.changed().then_some(names);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_holds_every_command_of_its_tabs_once() {
        for tab in TAB_GROUPS.iter().flat_map(|group| group.tabs) {
            for columns in 1..=4 {
                let rows = rows(tab, columns);
                assert!(
                    rows.iter()
                        .all(|row| !row.is_empty() && row.len() <= columns)
                );
                assert_eq!(rows.concat(), tab.commands, "{} in order", tab.name);
            }
        }
    }

    #[test]
    fn the_sheets_search_finds_any_part_of_a_name() {
        let curves = &TAB_GROUPS[0].tabs[0];
        assert!(found(curves, "crv").contains(&"BlendCrv"));
        assert!(found(curves, "zzz").is_empty());
    }

    #[test]
    fn the_dots_open_the_sheet_and_close_it_again() {
        let mut sheet = Sheet::default();
        sheet.toggle(2);
        assert!(sheet.open);
        assert!(sheet.opened_by(2) && !sheet.opened_by(0));
        assert!(sheet.go_to, "it scrolls to that group");
        sheet.toggle(1);
        assert!(!sheet.open);
    }
}
