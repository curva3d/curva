//! The menu of the object under the pointer. Holding the right button still over an object for
//! half a second opens it at the pointer. A short right-click stays Enter, as in Rhino (#697).
//! Each item selects the object and then does what its table entry says: brings the Properties
//! panel out, or runs an existing command, so undo and the command line work as they do for it.
//! The items per kind are one table, so one line adds an item.

use crate::ui_kit;
use crate::*;
use curva_architecture::{doors::DOOR_TYPE, walls::WALL_TYPE, windows::WINDOW_TYPE};

/// How long the right button is held still before the menu opens, in seconds.
pub(crate) const HOLD_SECS: f64 = 0.5;

/// How far the pointer may move, in pixels, and still count as holding still.
pub(crate) const STILL_PX: f32 = 4.0;

/// Whether a press held for `held` seconds, with the pointer moved `moved` pixels, opens the menu.
/// A command that is running stops it, so a long press does nothing new while one runs.
pub(crate) fn opens(held: f64, moved: f32, busy: bool) -> bool {
    !busy && held >= HOLD_SECS && moved <= STILL_PX
}

/// Whether a release after `held` seconds, with the pointer moved `moved` pixels, is a short
/// click, which is Enter.
pub(crate) fn is_short_click(held: f64, moved: f32) -> bool {
    held < HOLD_SECS && moved <= STILL_PX
}

/// The kind of object, which says which items its menu has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Wall,
    Door,
    Window,
    Other,
}

/// The kind of an object from its type.
pub(crate) fn kind_of(opo_type: &str) -> Kind {
    match opo_type {
        WALL_TYPE => Kind::Wall,
        DOOR_TYPE => Kind::Door,
        WINDOW_TYPE => Kind::Window,
        _ => Kind::Other,
    }
}

/// What an item does once it is chosen, after the object is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Run {
    /// Brings the Properties panel out, if it is closed or behind another tab.
    Panel,
    /// Runs this command.
    Command(&'static str),
}

/// One item of the menu: its translation key, and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) key: &'static str,
    pub(crate) run: Run,
}

/// The items every object has.
const COMMON: &[Item] = &[
    Item {
        key: "ui.object_menu.properties",
        run: Run::Panel,
    },
    Item {
        key: "ui.object_menu.hide",
        run: Run::Command("Hide"),
    },
    Item {
        key: "ui.object_menu.lock",
        run: Run::Command("Lock"),
    },
    Item {
        key: "ui.object_menu.isolate",
        run: Run::Command("Isolate"),
    },
    Item {
        key: "ui.object_menu.delete",
        run: Run::Command("Delete"),
    },
    Item {
        key: "ui.object_menu.duplicate",
        run: Run::Command("Duplicate"),
    },
];

/// The items a wall has, after the common ones.
const WALL: &[Item] = &[
    Item {
        key: "ui.object_menu.flip",
        run: Run::Command("Flip"),
    },
    Item {
        key: "ui.object_menu.split",
        run: Run::Command("Split"),
    },
    Item {
        key: "ui.object_menu.set_path",
        run: Run::Command("WallSetPath"),
    },
];

/// The items a door has, after the common ones: its hinge side and its swing, each a door flip.
const DOOR: &[Item] = &[
    Item {
        key: "ui.object_menu.flip_side",
        run: Run::Command("DoorFlipHinge"),
    },
    Item {
        key: "ui.object_menu.flip_swing",
        run: Run::Command("DoorFlipSwing"),
    },
    Item {
        key: "ui.object_menu.position",
        run: Run::Command("OpeningMove"),
    },
];

/// The items a window has, after the common ones: its side, and its position on the wall.
const WINDOW: &[Item] = &[
    Item {
        key: "ui.object_menu.flip_side",
        run: Run::Command("WindowFlip"),
    },
    Item {
        key: "ui.object_menu.position",
        run: Run::Command("OpeningMove"),
    },
];

/// The items of an object of `kind`: the common ones, then its own.
pub(crate) fn items(kind: Kind) -> Vec<Item> {
    let own: &[Item] = match kind {
        Kind::Wall => WALL,
        Kind::Door => DOOR,
        Kind::Window => WINDOW,
        Kind::Other => &[],
    };
    COMMON.iter().chain(own).copied().collect()
}

/// A right button press in progress: when and where it began, and whether the menu has opened
/// from it, so its release is not also Enter.
#[derive(Clone, Copy, Debug)]
struct Press {
    start: f64,
    origin: egui::Pos2,
    opened: bool,
}

/// An open menu: the object, the pane it is in, and the point it opened at.
#[derive(Clone, Copy, Debug)]
struct Open {
    object: u64,
    pane: usize,
    at: egui::Pos2,
}

fn press_id() -> egui::Id {
    egui::Id::unique(("object-menu", "press"))
}

fn open_id() -> egui::Id {
    egui::Id::unique(("object-menu", "open"))
}

fn items_id() -> egui::Id {
    egui::Id::unique(("object-menu", "items"))
}

/// The object the open menu is for, if one is open.
pub(crate) fn open_object(ctx: &egui::Context) -> Option<u64> {
    ctx.data(|d| d.get_temp::<Open>(open_id()))
        .map(|open| open.object)
}

/// The centre of the menu item with this translation key, as it is drawn, if the menu is open.
pub(crate) fn item_centre(ctx: &egui::Context, key: &str) -> Option<egui::Pos2> {
    open_object(ctx)?;
    ctx.data(|d| d.get_temp::<Vec<(&'static str, egui::Rect)>>(items_id()))?
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, r)| r.center())
}

impl Curva {
    /// Runs the right button for the object menu, in pane `pane`. Returns true for a short click,
    /// which is Enter.
    pub(crate) fn object_menu_mouse(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        let ctx = ui.ctx().clone();
        let now = ui.input(|i| i.time);
        if ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary))
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            && response.rect.contains(origin)
        {
            let press = Press {
                start: now,
                origin,
                opened: false,
            };
            ctx.data_mut(|d| d.insert_temp(press_id(), press));
        }
        self.draw_open_object_menu(ui, pane);
        let Some(mut press) = ctx.data(|d| d.get_temp::<Press>(press_id())) else {
            return false;
        };
        let moved = ui
            .input(|i| i.pointer.interact_pos())
            .map_or(0.0, |p| (p - press.origin).length());
        let held = now - press.start;
        if ui.input(|i| i.pointer.secondary_down()) {
            let busy = self.processor.is_running();
            if !press.opened && opens(held, moved, busy) {
                self.open_object_menu_at(ui, pane, response, size, press.origin);
                press.opened = true;
                ctx.data_mut(|d| d.insert_temp(press_id(), press));
            }
            return false;
        }
        ctx.data_mut(|d| d.remove::<Press>(press_id()));
        is_short_click(held, moved) && !press.opened
    }

    /// Opens the menu for the object under `at`, if there is one, and selects it.
    fn open_object_menu_at(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
        at: egui::Pos2,
    ) {
        let local = [
            f64::from(at.x - response.rect.min.x),
            f64::from(at.y - response.rect.min.y),
        ];
        let camera = &self.panes[pane].camera;
        let under = self.filtered_picks(self.outlines.pick_all(camera, local, size, PICK_REACH));
        let Some(&object) = under.first() else {
            return;
        };
        self.doc.select(&[object]);
        let open = Open { object, pane, at };
        ui.ctx().data_mut(|d| d.insert_temp(open_id(), open));
    }

    /// Draws the open menu when it is in this pane, runs the item clicked, and closes it on a click
    /// away, Escape, or an item.
    fn draw_open_object_menu(&mut self, ui: &egui::Ui, pane: usize) {
        let ctx = ui.ctx().clone();
        let Some(open) = ctx.data(|d| d.get_temp::<Open>(open_id())) else {
            return;
        };
        if open.pane != pane {
            return;
        }
        let kind = self
            .doc
            .opo_object(open.object)
            .map_or(Kind::Other, |o| kind_of(&o.opo_type));
        let labelled: Vec<(Item, String)> = items(kind)
            .into_iter()
            .map(|item| (item, self.text.render(&Message::new(item.key))))
            .collect();
        let mut chosen: Option<Item> = None;
        let mut rects: Vec<(&'static str, egui::Rect)> = Vec::new();
        let area = egui::Area::new(egui::Id::unique(("object-menu", "panel")))
            .order(egui::Order::Foreground)
            .fixed_pos(open.at + egui::vec2(8.0, 8.0))
            .show(&ctx, |ui| {
                ui_kit::popup_frame(ui).show(ui, |ui| {
                    for (item, label) in &labelled {
                        let entry = ui_kit::choice(ui, false, label.as_str());
                        rects.push((item.key, entry.rect));
                        if entry.clicked() {
                            chosen = Some(*item);
                        }
                    }
                });
            });
        ctx.data_mut(|d| d.insert_temp(items_id(), rects));
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let clicked_away = ctx.input(|i| i.pointer.primary_clicked())
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| !area.response.rect.contains(p));
        if let Some(item) = chosen {
            self.doc.select(&[open.object]);
            match item.run {
                Run::Panel => self.open_piece(crate::layout::Piece::Properties),
                Run::Command(command) => self.processor.submit(&mut self.doc, command),
            }
        }
        if chosen.is_some() || escape || clicked_away {
            ctx.data_mut(|d| d.remove::<Open>(open_id()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_click_is_enter_and_opens_nothing() {
        assert!(is_short_click(0.1, 0.0));
        assert!(!opens(0.1, 0.0, false));
    }

    #[test]
    fn a_still_hold_of_half_a_second_opens_the_menu() {
        assert!(opens(HOLD_SECS, 0.0, false));
        assert!(opens(0.9, 2.0, false));
        assert!(!is_short_click(0.9, 0.0));
    }

    #[test]
    fn a_hold_that_moves_is_an_orbit_or_pan_not_a_menu() {
        assert!(!opens(0.9, STILL_PX + 1.0, false));
        assert!(!is_short_click(0.9, STILL_PX + 1.0));
        assert!(!is_short_click(0.1, STILL_PX + 1.0));
    }

    #[test]
    fn a_running_command_stops_a_long_press_from_opening_the_menu() {
        assert!(!opens(0.9, 0.0, true));
    }

    #[test]
    fn a_wall_has_its_own_items_after_the_common_ones() {
        let keys: Vec<&str> = items(Kind::Wall).iter().map(|i| i.key).collect();
        assert_eq!(
            keys,
            [
                "ui.object_menu.properties",
                "ui.object_menu.select_kind",
                "ui.object_menu.hide",
                "ui.object_menu.lock",
                "ui.object_menu.flip",
                "ui.object_menu.split",
            ]
        );
    }

    #[test]
    fn properties_opens_the_panel_rather_than_only_selecting() {
        assert_eq!(COMMON[0].run, Run::Panel);
    }

    #[test]
    fn a_window_has_flip_side_and_a_door_has_its_two_flips() {
        assert!(
            items(Kind::Window)
                .iter()
                .any(|i| i.key == "ui.object_menu.flip_side")
        );
        assert_eq!(items(Kind::Door).len(), COMMON.len() + 3);
    }

    #[test]
    fn the_kind_follows_the_object_type() {
        assert_eq!(kind_of(WALL_TYPE), Kind::Wall);
        assert_eq!(kind_of(DOOR_TYPE), Kind::Door);
        assert_eq!(kind_of("IfcSlab"), Kind::Other);
    }
}
