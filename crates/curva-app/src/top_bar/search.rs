//! Search in the top row: finds a command by its name, as the command line does, shows its keys
//! and runs it. A box on a wide window, an icon on a narrower one; either opens the box it is typed
//! in, with the commands under it.

use crate::*;

/// What has been typed in Search and where its list stands.
#[derive(Default)]
pub(crate) struct Search {
    typed: String,
    /// The match Enter runs, moved with the arrow keys.
    highlight: usize,
    /// Whether it is being used: the list shows, and the keyboard is its own.
    pub(crate) open: bool,
}

/// The keys Search takes while it is typed in.
#[derive(Clone, Copy, Default)]
struct Keys {
    down: bool,
    up: bool,
    enter: bool,
    escape: bool,
}

/// The commands to offer for what has been typed, the same in Search and in the command line.
pub(crate) fn matches(typed: &str) -> Vec<&'static str> {
    curva_commands::commands::completions(typed)
}

/// What Search lists: the commands that match or, before anything is typed, a few to start with.
fn offered(typed: &str) -> Vec<&'static str> {
    if typed.is_empty() {
        STARTERS.to_vec()
    } else {
        matches(typed)
    }
}

/// What Search offers before anything is typed.
const STARTERS: [&str; 4] = ["Wall", "ZoomExtents", "4View", "Undo"];

impl Search {
    /// Search open with `typed` in it, for a picture of it.
    pub(crate) fn typing(typed: &str) -> Self {
        Self {
            typed: typed.to_owned(),
            open: true,
            ..Self::default()
        }
    }

    /// Moves the highlight among `count` matches.
    fn step(&mut self, keys: Keys, count: usize) {
        if count == 0 {
            self.highlight = 0;
        } else if keys.down {
            self.highlight = (self.highlight + 1) % count;
        } else if keys.up {
            self.highlight = (self.highlight + count - 1) % count;
        }
    }

    /// What Enter runs: as in the command line, a part of a name never starts New, which
    /// discards the model.
    fn answer(&self) -> Option<&'static str> {
        if self.typed.trim().is_empty() {
            return STARTERS.get(self.highlight).copied();
        }
        let line = curva_commands::commands::autofilled(self.typed.trim(), self.highlight);
        curva_commands::commands::resolve(&line).map(|command| command.name)
    }

    fn close(&mut self) {
        *self = Self::default();
    }
}

fn field_id() -> egui::Id {
    egui::Id::NULL.with("top bar search")
}

impl Curva {
    /// Whether a search for a command has the keyboard, the top row's or the sheet's, so that
    /// its keys are not taken as shortcuts.
    pub(crate) fn searching(&self, ctx: &egui::Context) -> bool {
        self.bar.search.open || self.command_bar.sheet.has_keys(ctx)
    }

    /// Search in `rect`, a field or an icon. Returns the command to run.
    pub(super) fn search(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        as_field: bool,
    ) -> Option<&'static str> {
        let about = self.about("ui.search");
        // Taken before the box and the command line would act on them.
        let keys = self.search_keys(ui.ctx());
        if keys.escape {
            self.end_search(ui.ctx());
            return None;
        }
        let face = ui_kit::BarFace {
            icon: Some(icons::panels::search),
            ..Default::default()
        };
        let was = self.bar.search.open;
        let button = if as_field {
            ui_kit::search_face(ui, rect, was, about)
        } else {
            ui_kit::bar_button(ui, rect, "search", face, about)
        };
        let mut opened = false;
        if button.clicked() {
            self.end_search(ui.ctx());
            opened = !was;
            self.bar.search.open = opened;
        }
        if !self.bar.search.open {
            return None;
        }
        self.search_list(ui.ctx(), rect, opened, keys)
    }

    /// The keys of the list, while Search has the keyboard.
    fn search_keys(&self, ctx: &egui::Context) -> Keys {
        if !self.bar.search.open || !ctx.memory(|memory| memory.has_focus(field_id())) {
            return Keys::default();
        }
        ctx.input_mut(|input| {
            let mut take = |key| input.consume_key(egui::Modifiers::NONE, key);
            Keys {
                down: take(egui::Key::ArrowDown),
                up: take(egui::Key::ArrowUp),
                enter: take(egui::Key::Enter),
                escape: take(egui::Key::Escape),
            }
        })
    }

    /// The box Search is typed in, under its button, and what it finds.
    fn search_list(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        opened: bool,
        keys: Keys,
    ) -> Option<&'static str> {
        let under = rect.right_bottom() + egui::vec2(0.0, ui_kit::MENU_GAP);
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let (hint, none) = (say("ui.search.commands"), say("ui.search.none"));
        let search = &mut self.bar.search;
        let (text, rules) = (&self.text, &self.settings.keys);
        let shown = ui_kit::search_popup(ctx, under, |ui| {
            let field = ui_kit::search_box(ui, field_id(), &mut search.typed, &hint);
            // Asked for after it is drawn, so that the command line sees a box has the keys.
            if opened {
                field.request_focus();
            }
            if field.changed() {
                search.highlight = 0;
            }
            let found = offered(search.typed.trim());
            search.step(keys, found.len());
            search.highlight = search.highlight.min(found.len().saturating_sub(1));
            if found.is_empty() {
                ui_kit::menu_heading(ui, &none);
                return None;
            }
            let rows: Vec<_> = found
                .iter()
                .map(|name| {
                    let about = descriptions::of_command(ui.ctx(), text, rules, name);
                    let kind = command_bar::tab_name(name);
                    (about, kind.map_or_else(String::new, say))
                })
                .collect();
            let follow = keys.down || keys.up;
            ui_kit::found_list(ui, &rows, search.highlight, follow).map(|row| found[row])
        });
        let entered = keys.enter.then(|| search.answer()).flatten();
        let elsewhere = shown.response.clicked_elsewhere()
            && !ctx
                .pointer_interact_pos()
                .is_some_and(|at| rect.contains(at));
        let chosen = shown.inner.or(entered);
        if chosen.is_some() || (elsewhere && !opened) {
            self.end_search(ctx);
        }
        chosen
    }

    /// Clears Search and gives the keyboard back to the command line.
    fn end_search(&mut self, ctx: &egui::Context) {
        self.bar.search.close();
        ctx.memory_mut(|memory| memory.surrender_focus(field_id()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_and_the_command_line_give_the_same_list() {
        let processor = curva_commands::Processor::default();
        for typed in ["", "l", "Li", "bool", "zz", "New", "sel"] {
            assert_eq!(matches(typed), processor.completions(typed), "{typed}");
        }
    }

    #[test]
    fn enter_runs_the_match_highlighted_but_never_new_from_a_part_of_its_name() {
        let answer = |typed: &str, highlight| {
            Search {
                typed: typed.to_owned(),
                highlight,
                open: true,
            }
            .answer()
        };
        assert_eq!(answer("Circle", 0), Some("Circle"));
        let second = matches("sel")[1];
        assert_eq!(answer("sel", 1), Some(second));
        assert_eq!(answer("zz", 0), None);
        assert_eq!(answer("New", 0), Some("New"));
        assert_ne!(answer("ne", 0), Some("New"));
    }

    #[test]
    fn the_arrows_go_round_the_list() {
        let mut search = Search::default();
        let (down, up) = (
            Keys {
                down: true,
                ..Keys::default()
            },
            Keys {
                up: true,
                ..Keys::default()
            },
        );
        search.step(up, 3);
        assert_eq!(search.highlight, 2);
        search.step(down, 3);
        assert_eq!(search.highlight, 0);
        search.step(down, 0);
        assert_eq!(search.highlight, 0);
    }
}
