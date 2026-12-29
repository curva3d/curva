//! The menu of an object, or of the view where there is none: the right button held still opens it,
//! and so do the middle button's click and Shift+F10. A quick right click stays Enter. With the
//! button still held, sliding onto an item and letting go chooses it.

use crate::*;
use curva_architecture::{doors, slabs, walls, windows};
use curva_commands::selection_report::{of_the_same_kinds, one_kind};
use curva_document::OpeningSide;

/// What an item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    /// Runs this command on the selection.
    Run(&'static str),
    /// Turns the selected doors or windows over.
    Turn(OpeningSide),
    /// Selects every object of the kinds selected.
    SelectKinds,
    Properties,
    /// Runs the last command again.
    Repeat,
    Focus,
}

/// One item: its words, the keys that do the same, and what it does.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    words: String,
    keys: String,
    does: Does,
}

/// The menu while it is open.
pub(crate) struct ObjectMenu {
    at: egui::Pos2,
    heading: String,
    /// The items; `None` is a line between two kinds of things.
    items: Vec<Option<Item>>,
    /// Which item the pointer or the arrow keys are at.
    lit: Option<usize>,
    /// Where each item stood when last drawn, and the whole menu.
    rows: Vec<(usize, egui::Rect)>,
    place: egui::Rect,
    /// Whether the button that opened it is still held, and whether it has slid since.
    held: bool,
    slid: bool,
}

/// The items only objects of one kind have: the words' key, and what each does. One whose command
/// Curva does not have yet is left out until it does.
fn own_items(opo_type: &str) -> &'static [(&'static str, Does)] {
    match opo_type {
        walls::WALL_TYPE => &[
            ("ui.object_menu.wall_style", Does::Run("WallStyles")),
            ("ui.object_menu.wall_flip", Does::Run("Flip")),
            ("ui.object_menu.wall_split", Does::Run("WallSplit")),
            ("ui.object_menu.wall_extend", Does::Run("WallExtendTo")),
            ("ui.object_menu.wall_path", Does::Run("WallSetPath")),
        ],
        doors::DOOR_TYPE => &[
            ("ui.object_menu.door_style", Does::Run("DoorStyles")),
            ("ui.object_menu.door_hinge", Does::Turn(OpeningSide::Hinge)),
            ("ui.object_menu.door_swing", Does::Turn(OpeningSide::Swing)),
        ],
        windows::WINDOW_TYPE => &[
            ("ui.object_menu.window_style", Does::Run("WindowStyles")),
            ("ui.object_menu.window_turn", Does::Turn(OpeningSide::Swing)),
        ],
        slabs::SLAB_TYPE => &[
            ("ui.object_menu.slab_style", Does::Run("SlabStyles")),
            ("ui.object_menu.slab_opening", Does::Run("SlabOpening")),
        ],
        _ => &[],
    }
}

/// Whether Curva can do it: a command it does not have yet cannot run.
fn exists(does: Does) -> bool {
    match does {
        Does::Run(name) => curva_commands::commands::resolve(name).is_some(),
        _ => true,
    }
}

/// The next item from `lit` on, `step` of 1 or -1, passing over lines and going round.
fn stepped(items: &[Option<Item>], lit: Option<usize>, step: isize) -> Option<usize> {
    let real: Vec<usize> = (0..items.len()).filter(|&i| items[i].is_some()).collect();
    let count = real.len().cast_signed();
    let now = lit.and_then(|lit| real.iter().position(|&i| i == lit));
    let next = match (now, step > 0) {
        (Some(now), _) => (now.cast_signed() + step).rem_euclid(count.max(1)),
        (None, true) => 0,
        (None, false) => count - 1,
    };
    real.get(next.unsigned_abs()).copied()
}

impl Curva {
    fn menu_words(&self, key: &'static str) -> String {
        self.text.render(&Message::new(key))
    }

    fn menu_words_with(&self, key: &'static str, words: Vec<String>) -> String {
        self.text.render(&Message::with(key, words))
    }

    /// An item that runs a command, with that command's keys.
    fn command_item(&self, ctx: &egui::Context, words: String, name: &'static str) -> Option<Item> {
        // "Del" as in the Edit menu, not the key's name twice in one row.
        let keys = match keymap::keys_of(ctx, &self.settings.keys, name) {
            keys if keys == "Delete" => "Del".to_owned(),
            keys => keys,
        };
        Some(Item {
            words,
            keys,
            does: Does::Run(name),
        })
    }

    /// The menu of the selected objects: what only their kind can do, then what every object can.
    fn selection_items(&self, ctx: &egui::Context, ids: &[u64]) -> (String, Vec<Option<Item>>) {
        let kind = one_kind(&self.doc, ids).map(|kind| self.text.render(&kind).trim().to_owned());
        let heading = match (ids, &kind) {
            ([only], _) => {
                let state = self.doc.state();
                let layer = state.object(*only).and_then(|o| state.layer(o.layer));
                let layer = layer.map_or_else(String::new, |layer| layer.name.clone());
                let words = vec![self.object_title(*only), layer];
                self.menu_words_with("ui.object_menu.on_layer", words)
            }
            (_, Some(kind)) => format!("{} {kind}", ids.len()),
            _ => self.menu_words_with("ui.object_menu.objects", vec![ids.len().to_string()]),
        };
        let mut items = Vec::new();
        let first = ids.first().and_then(|id| self.doc.opo_object(*id));
        if let Some(object) = first.filter(|_| kind.is_some()) {
            for &(key, does) in own_items(&object.opo_type) {
                if exists(does) {
                    items.push(Some(Item {
                        words: self.menu_words(key),
                        keys: String::new(),
                        does,
                    }));
                }
            }
        }
        if !items.is_empty() {
            items.push(None);
        }
        let keys = keymap::shortcuts_for(&self.settings.keys, keymap::Action::Properties);
        items.push(Some(Item {
            words: self.menu_words("ui.object_menu.properties"),
            keys: keys
                .first()
                .map_or_else(String::new, |keys| ctx.format_shortcut(keys)),
            does: Does::Properties,
        }));
        items.push(Some(Item {
            words: match kind {
                Some(kind) => self.menu_words_with("ui.object_menu.select_kind", vec![kind]),
                None => self.menu_words("ui.object_menu.select_kinds"),
            },
            keys: String::new(),
            does: Does::SelectKinds,
        }));
        items.push(None);
        for (key, name) in [
            ("ui.object_menu.isolate", "Isolate"),
            ("ui.object_menu.hide", "Hide"),
            ("ui.object_menu.lock", "Lock"),
        ] {
            items.push(self.command_item(ctx, self.menu_words(key), name));
        }
        items.push(None);
        items.push(self.command_item(ctx, self.menu_words("ui.menu.delete"), "Delete"));
        (heading, items)
    }

    /// The menu where there is no object: the last command, selecting, what is hidden or locked,
    /// and the view.
    fn view_items(&self, ctx: &egui::Context) -> (String, Vec<Option<Item>>) {
        let showing = self.open_views.showing();
        let tabs = self.tab_titles();
        let view = tabs.into_iter().find(|(id, ..)| *id == showing);
        let view = view.map_or_else(String::new, |(_, name, _)| name);
        let heading = if self.doc.selection().is_empty() {
            self.menu_words_with("ui.object_menu.nothing", vec![view])
        } else {
            view
        };
        let mut items = Vec::new();
        if let Some(name) = self.processor.repeats() {
            items.push(Some(Item {
                words: self.menu_words_with("ui.object_menu.repeat", vec![name.to_owned()]),
                keys: ctx.format_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::NONE,
                    egui::Key::Enter,
                )),
                does: Does::Repeat,
            }));
            items.push(None);
        }
        items.push(self.command_item(ctx, self.menu_words("ui.object_menu.select_all"), "SelAll"));
        let objects = &self.doc.state().objects;
        let hidden = objects.iter().filter(|o| self.doc.can_show(o)).count();
        let here = self.doc.space();
        let locked = objects.iter().filter(|o| o.locked && o.space == here);
        for (count, key, name) in [
            (hidden, "ui.object_menu.show", "Show"),
            (locked.count(), "ui.object_menu.unlock", "Unlock"),
        ] {
            if count > 0 {
                let words = self.menu_words_with(key, vec![count.to_string()]);
                items.push(self.command_item(ctx, words, name));
            }
        }
        items.push(None);
        let extents = self.menu_words("ui.object_menu.extents");
        items.push(self.command_item(ctx, extents, "ZoomExtents"));
        items.push(Some(Item {
            words: self.menu_words("ui.object_menu.focus"),
            keys: ctx.format_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::SHIFT,
                egui::Key::F12,
            )),
            does: Does::Focus,
        }));
        (heading, items)
    }

    /// Opens the menu at `at`: of the selection when `on_object`, otherwise of the view.
    fn open_object_menu(&mut self, ctx: &egui::Context, at: egui::Pos2, on_object: bool) {
        let ids = self.doc.selection();
        let (heading, items) = if on_object && !ids.is_empty() {
            self.selection_items(ctx, &ids)
        } else {
            self.view_items(ctx)
        };
        self.mouse.object_menu = Some(ObjectMenu {
            at,
            heading,
            items,
            lit: None,
            rows: Vec::new(),
            place: egui::Rect::NOTHING,
            held: false,
            slid: false,
        });
        ctx.request_repaint();
    }

    /// Selects the object under `at`, unless it already is, and opens its menu; over nothing, the
    /// view's menu, leaving the selection as it is.
    fn menu_under(&mut self, ui: &egui::Ui, pane: usize, at: egui::Pos2, rect: egui::Rect) {
        let local = at - rect.min;
        let picks = self.outlines.pick_all(
            &self.panes[pane].camera,
            [f64::from(local.x), f64::from(local.y)],
            viewports::pane_size(rect),
            PICK_REACH,
        );
        let under = self.filtered_picks(picks, &self.panes[pane].hidden);
        self.active = pane;
        let nearest = under.first().copied();
        if let Some(id) = nearest
            && !self.doc.selection().contains(&id)
        {
            self.select_nothing();
            let chosen = self.picked_with_groups(&[id]);
            self.doc.select(&chosen);
        }
        self.open_object_menu(ui.ctx(), at, nearest.is_some());
    }

    /// The right button held still over a view, or the middle one clicked, opens the menu. Returns
    /// whether the mouse is the menu's for now, so that it neither moves the view nor is Enter.
    pub(crate) fn object_menu_press(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
    ) -> bool {
        let (pressed, down, still, origin, since, now) = ui.input(|input| {
            let pointer = &input.pointer;
            (
                pointer.button_pressed(egui::PointerButton::Secondary),
                pointer.secondary_down(),
                pointer.could_any_button_be_click(),
                pointer.press_origin(),
                pointer.press_start_time(),
                input.time,
            )
        });
        if pressed {
            self.mouse.held_for_menu = false;
        }
        if self.mouse.held_for_menu {
            return true;
        }
        let free = !self.processor.is_running()
            && self.mouse.choosing.is_none()
            && !self.shows_sheet(pane);
        if !free {
            return false;
        }
        if response.middle_clicked()
            && let Some(at) = response.interact_pointer_pos()
        {
            self.menu_under(ui, pane, at, response.rect);
            return true;
        }
        let (Some(at), Some(since)) = (origin, since) else {
            return false;
        };
        if !(down && still && response.is_pointer_button_down_on()) {
            return false;
        }
        let left = since + ui_kit::MENU_AFTER - now;
        if left > 0.0 {
            let wait = std::time::Duration::from_secs_f64(left);
            ui.ctx().request_repaint_after(wait);
            return false;
        }
        self.menu_under(ui, pane, at, response.rect);
        if let Some(menu) = &mut self.mouse.object_menu {
            menu.held = true;
        }
        self.mouse.held_for_menu = true;
        true
    }

    /// Shift+F10 opens the menu of the selection, or of the view, in the middle of the view.
    fn object_menu_key(&mut self, ctx: &egui::Context) {
        let free = self.typed.is_empty() && !self.processor.is_running() && !self.naming_layer;
        if !free || self.shows_sheet(self.active) {
            return;
        }
        let Some((rect, _)) = self.pane_areas.get(self.active).copied().flatten() else {
            return;
        };
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::SHIFT, egui::Key::F10)) {
            self.open_object_menu(ctx, rect.center(), true);
            if let Some(menu) = &mut self.mouse.object_menu {
                menu.lit = stepped(&menu.items, None, 1);
            }
        }
    }

    /// The menu, while open: an item clicked, slid onto, or taken with the arrow keys and Enter.
    /// Escape or a press anywhere else closes it.
    pub(crate) fn object_menu(&mut self, ctx: &egui::Context) {
        let Some(mut menu) = self.mouse.object_menu.take() else {
            self.object_menu_key(ctx);
            return;
        };
        let mut chosen = None;
        let (up, down, enter, escape) = ctx.input_mut(|input| {
            let mut key = |key| input.consume_key(egui::Modifiers::NONE, key);
            (
                key(egui::Key::ArrowUp),
                key(egui::Key::ArrowDown),
                key(egui::Key::Enter),
                key(egui::Key::Escape),
            )
        });
        let (at, moved, pressed, held) = ctx.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.delta() != egui::Vec2::ZERO,
                input.pointer.any_pressed(),
                input.pointer.secondary_down(),
            )
        });
        let over = at.and_then(|at| {
            let row = menu.rows.iter().find(|(_, row)| row.contains(at));
            row.map(|(index, _)| *index)
        });
        if moved {
            menu.lit = over;
            menu.slid |= at.is_some_and(|at| at.distance(menu.at) > ui_kit::MENU_SLIDE);
        }
        if up || down {
            menu.lit = stepped(&menu.items, menu.lit, if down { 1 } else { -1 });
        }
        if enter {
            chosen = menu.lit;
        }
        if menu.held && !held {
            menu.held = false;
            chosen = over.filter(|_| menu.slid);
        }
        let away = pressed && at.is_some_and(|at| !menu.place.contains(at));
        if escape || (enter && chosen.is_none()) || (away && !menu.held) {
            return;
        }
        let clicked = draw(ctx, &mut menu);
        match chosen
            .or(clicked)
            .and_then(|index| menu.items[index].take())
        {
            Some(item) => self.do_item(item.does),
            None => self.mouse.object_menu = Some(menu),
        }
    }

    /// Whether the open menu has an item that runs `name`, for the checks.
    pub(crate) fn menu_offers(&self, name: &str) -> bool {
        self.mouse.object_menu.as_ref().is_some_and(|menu| {
            let mut items = menu.items.iter().flatten();
            items.any(|item| item_name(item.does) == name)
        })
    }

    fn do_item(&mut self, does: Does) {
        match does {
            Does::Run(name) => self.run_from_button(name),
            Does::Repeat => self.run_from_button(""),
            Does::Turn(side) => {
                let ids = self.doc.selection();
                self.undoable(|doc| {
                    for id in ids {
                        doc.flip_opening(id, side);
                    }
                });
            }
            Does::SelectKinds => {
                let same = of_the_same_kinds(&self.doc, &self.doc.selection());
                self.doc.select(&same);
            }
            Does::Properties => self.open_piece(layout::Piece::Properties),
            Does::Focus => self.ask_focus(!self.is_focused()),
        }
    }
}

/// Draws the menu and keeps where its items stand. Returns the item clicked.
fn draw(ctx: &egui::Context, menu: &mut ObjectMenu) -> Option<usize> {
    let mut clicked = None;
    menu.rows.clear();
    let id = egui::Id::NULL.with("object menu");
    let (items, lit, rows) = (&menu.items, menu.lit, &mut menu.rows);
    menu.place = ui_kit::menu_at(ctx, id, menu.at, |ui| {
        ui_kit::menu_heading(ui, &menu.heading);
        for (index, item) in items.iter().enumerate() {
            let Some(item) = item else {
                ui_kit::menu_line(ui);
                continue;
            };
            let row = ui_kit::menu_item_lit(ui, lit == Some(index), &item.words, &item.keys);
            ui_checks::note_spot(ctx, ("object menu", item_name(item.does)), row.rect);
            rows.push((index, row.rect));
            if row.clicked() {
                clicked = Some(index);
            }
        }
    });
    clicked
}

/// An item's name, for the checks.
fn item_name(does: Does) -> &'static str {
    match does {
        Does::Run(name) => name,
        Does::Turn(OpeningSide::Hinge) => "hinge",
        Does::Turn(OpeningSide::Swing) => "swing",
        Does::SelectKinds => "kinds",
        Does::Properties => "properties",
        Does::Repeat => "repeat",
        Does::Focus => "focus",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &'static str) -> Option<Item> {
        Some(Item {
            words: name.to_owned(),
            keys: String::new(),
            does: Does::Run(name),
        })
    }

    #[test]
    fn the_arrow_keys_go_round_the_items_and_pass_the_lines() {
        let items = [item("Hide"), None, item("Lock")];
        assert_eq!(stepped(&items, None, 1), Some(0));
        assert_eq!(stepped(&items, None, -1), Some(2));
        assert_eq!(stepped(&items, Some(0), 1), Some(2));
        assert_eq!(stepped(&items, Some(2), 1), Some(0));
        assert_eq!(stepped(&items, Some(0), -1), Some(2));
        assert_eq!(stepped(&[None], None, 1), None);
    }

    #[test]
    fn a_wall_has_its_own_items_and_only_those_curva_can_do() {
        let can = |kind| {
            let items = own_items(kind).iter();
            items
                .filter(|(_, does)| exists(*does))
                .map(|(key, _)| *key)
                .collect::<Vec<_>>()
        };
        for key in ["wall_flip", "wall_split", "wall_extend", "wall_path"] {
            let key = format!("ui.object_menu.{key}");
            assert!(can(walls::WALL_TYPE).contains(&key.as_str()), "{key}");
        }
        assert!(can(doors::DOOR_TYPE).contains(&"ui.object_menu.door_hinge"));
        assert!(can(windows::WINDOW_TYPE).contains(&"ui.object_menu.window_turn"));
        assert!(own_items("IfcBeam").is_empty());
    }

    #[test]
    fn every_command_all_objects_share_is_one_curva_has() {
        for name in [
            "Isolate",
            "Hide",
            "Lock",
            "Delete",
            "SelAll",
            "Show",
            "Unlock",
            "ZoomExtents",
        ] {
            assert!(exists(Does::Run(name)), "{name}");
        }
    }
}
