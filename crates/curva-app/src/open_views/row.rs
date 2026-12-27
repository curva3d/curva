//! The row of tabs of the open views, over the command line and never wider than it.

use super::Wanted;
use crate::ui_kit::{COMMAND_WIDTH, Description, VIEW_TABS_GAP, VIEW_TABS_HEIGHT};
use crate::*;

/// The keys that go to the next and the previous open view.
const NEXT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::PageDown);
const PREVIOUS: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::PageUp);

/// The row's own state on screen.
#[derive(Default)]
pub(crate) struct RowLook {
    roll: ui_kit::Roll,
    /// The tab showing, how many there are, how long their names are and the row's width, as last
    /// drawn.
    seen: (u64, usize, usize, u32),
}

impl RowLook {
    /// Whether the row must slide to the tab `showing`: it is another, there are other tabs, or
    /// there is other room. The names count too: a layout is named after its tab is there.
    fn changed(&mut self, showing: u64, tabs: &[ui_kit::ViewTab<'_>], width: f32) -> bool {
        let names = tabs.iter().map(|tab| tab.name.len()).sum();
        let seen = (showing, tabs.len(), names, width.round() as u32);
        std::mem::replace(&mut self.seen, seen) != seen
    }
}

/// What was asked in the row, done once it is drawn.
#[derive(Clone, Copy)]
enum Asked {
    Show(u64),
    Close(u64),
    CloseOthers(u64),
    Step(isize),
    Open(Wanted),
    NewLayout,
    Look(panels::view_picker::Picked),
}

impl Curva {
    /// Draws the row where the command line is now, in a window whose panels leave `free`.
    pub(crate) fn open_views_row(&mut self, ctx: &egui::Context, free: egui::Rect) {
        self.follow_tabs();
        let focused = self.is_focused();
        let gone = ui_kit::glide(
            ctx,
            egui::Id::NULL.with("open views away"),
            f32::from(u8::from(focused)),
            ui_kit::SLIDE_TIME,
        );
        let mut asked = None;
        ctx.input_mut(|input| {
            if input.consume_shortcut(&NEXT) {
                asked = Some(Asked::Step(1));
            } else if input.consume_shortcut(&PREVIOUS) {
                asked = Some(Asked::Step(-1));
            }
        });
        if gone >= 1.0 {
            // In the Focus view the keys still go through them.
            if let Some(asked) = asked {
                self.tabs_asked(asked);
            }
            return;
        }
        let place = self.tabs_place(ctx, free);
        let place = place.translate(egui::vec2(0.0, gone * VIEW_TABS_HEIGHT));
        let titles = self.tab_titles();
        let showing = self.open_views.showing;
        let on = titles.iter().position(|(id, ..)| *id == showing);
        let on = on.unwrap_or_default();
        let tabs: Vec<ui_kit::ViewTab<'_>> = titles
            .iter()
            .map(|(id, name, icon)| ui_kit::ViewTab {
                id: *id,
                name,
                icon: *icon,
            })
            .collect();
        let glass = self.settings.glass;
        let look = &mut self.open_views.look;
        let follow = look.changed(showing, &tabs, place.width());
        let row = ui_kit::view_tabs(ctx, place, glass, (&tabs, on), (&mut look.roll, follow));
        for (step, button, key, keys) in [
            (-1, &row.previous, "ui.open_views.previous", &PREVIOUS),
            (1, &row.next, "ui.open_views.next", &NEXT),
        ] {
            if let Some(button) = button {
                ui_checks::note_spot(ctx, ("open views", key), button.rect);
                let keys = ctx.format_shortcut(keys);
                ui_kit::described_over(button, || Description {
                    keys,
                    ..self.about(key)
                });
                if button.clicked() {
                    asked = Some(Asked::Step(step));
                }
            }
        }
        for (at, (response, (id, name, _))) in row.tabs.iter().zip(&titles).enumerate() {
            asked = self.one_tab(response, (*id, name), at == on).or(asked);
            if let Some(spot) = ["0", "1", "2", "3", "4", "5"].get(at) {
                ui_checks::note_spot(ctx, ("open views", spot), response.rect);
            }
        }
        if let Some(close) = &row.close {
            ui_checks::note_spot(ctx, ("open views", "close"), close.rect);
            ui_kit::described_over(close, || self.about("ui.open_views.close"));
            if close.clicked() {
                asked = Some(Asked::Close(showing));
            }
        }
        ui_checks::note_spot(ctx, ("open views", "row"), row.rect);
        ui_checks::note_spot(ctx, ("open views", "add"), row.add.rect);
        asked = self.add_menu(&row.add).or(asked);
        if let Some(asked) = asked {
            self.tabs_asked(asked);
        }
    }

    /// The middle of the row's bottom edge and the most width it has, as a rectangle: over the
    /// command line while that is along the bottom, moving with it, else low in the view.
    fn tabs_place(&self, ctx: &egui::Context, free: egui::Rect) -> egui::Rect {
        let id = egui::Id::NULL.with("open views place");
        let line = self
            .layout
            .places
            .iter()
            .find(|p| p.is_command_alone() && p.dock == layout::Dock::Bottom && !p.hidden);
        let drawn = line.and_then(|_| {
            let panels = self.frames.drawn_panels.iter();
            panels
                .filter(|(panel, _)| *panel == layout::Piece::Command)
                .map(|(_, rect)| *rect)
                .next()
        });
        let over = |middle: f32, bottom: f32, width: f32| {
            egui::Rect::from_min_max(
                egui::pos2(middle - width / 2.0, bottom - VIEW_TABS_HEIGHT),
                egui::pos2(middle + width / 2.0, bottom),
            )
        };
        if let Some(line) = drawn {
            let place = over(line.center().x, line.min.y - VIEW_TABS_GAP, line.width());
            ui_kit::place_rect(ctx, id, place);
            return place;
        }
        let place = over(free.center().x, free.max.y, free.width().min(COMMAND_WIDTH));
        ui_kit::glide_rect(ctx, id, place)
    }

    /// One tab: a click shows it, a click on the one showing opens its view and lens, and a
    /// right-click closes it or the others.
    fn one_tab(
        &self,
        response: &egui::Response,
        (id, name): (u64, &str),
        showing: bool,
    ) -> Option<Asked> {
        let more = self.open_views.tabs.len() > 1;
        let model = showing && !self.in_flat_space() && self.shown.alone().is_some();
        ui_kit::described_over(response, || Description {
            name: name.to_owned(),
            line: if model {
                self.about("ui.open_views.tab").line
            } else {
                String::new()
            },
            ..Description::default()
        });
        let mut asked = None;
        let opened = response.secondary_clicked() || (model && response.clicked());
        ui_kit::popup_above_when(response, opened && (model || more), |ui| {
            if model {
                let pane = &self.panes[self.active];
                if let Some(picked) = self.view_box(ui, Some(pane.view), Some(&pane.camera)) {
                    asked = Some(Asked::Look(picked));
                }
                if more {
                    ui_kit::menu_line(ui);
                }
            }
            if more {
                for (key, does) in [
                    ("ui.open_views.close", Asked::Close(id)),
                    ("ui.open_views.close_others", Asked::CloseOthers(id)),
                ] {
                    let word = self.text.render(&Message::new(key));
                    if ui_kit::menu_item(ui, true, &word, None).clicked() {
                        asked = Some(does);
                        ui.close();
                    }
                }
            }
        });
        if response.clicked() && !showing {
            asked = Some(Asked::Show(id));
        }
        asked
    }

    /// What the plus opens: a view of the model, all four, a layout or a new one.
    fn add_menu(&self, add: &egui::Response) -> Option<Asked> {
        ui_kit::described_over(add, || self.about("ui.open_views.add"));
        let mut asked = None;
        ui_kit::popup_above_when(add, add.clicked(), |ui| {
            if let Some(panels::view_picker::Picked::View(view)) = self.view_box(ui, None, None) {
                asked = Some(Asked::Open(Wanted::View(view)));
            }
            ui_kit::menu_line(ui);
            let mut item = |ui: &mut egui::Ui, word: &str, does: Asked| {
                if ui_kit::menu_item(ui, true, word, None).clicked() {
                    asked = Some(does);
                }
            };
            let say = |key| self.text.render(&Message::new(key));
            item(ui, &say("ui.open_views.two"), Asked::Open(Wanted::Two));
            item(ui, &say("ui.open_views.four"), Asked::Open(Wanted::Four));
            for (index, layout) in self.doc.layouts().iter().enumerate() {
                let title = crate::sheets::layout_title(&self.text, layout, index);
                item(ui, &title, Asked::Open(Wanted::Sheet(layout.id)));
            }
            item(ui, &say("ui.layout.new"), Asked::NewLayout);
            if asked.is_some() {
                ui.close();
            }
        });
        asked
    }

    fn tabs_asked(&mut self, asked: Asked) {
        match asked {
            Asked::Show(id) => self.show_tab(id),
            Asked::Close(id) => self.close_tab(id),
            Asked::CloseOthers(id) => self.close_other_tabs(id),
            Asked::Step(by) => self.step_tab(by),
            Asked::Open(wanted) => self.open_view(wanted),
            Asked::NewLayout => self.run_from_button("Layout"),
            Asked::Look(picked) => self.look(picked),
        }
    }

    /// The first tab's number, for the checks.
    pub(crate) fn first_tab(&self) -> u64 {
        self.open_views.tabs.first().map_or(0, |tab| tab.id)
    }

    /// What is open and which shows, for the checks: `Perspective* Top`.
    pub(crate) fn tabs_line(&self) -> String {
        let titles = self.tab_titles();
        let mark = |id| {
            if id == self.open_views.showing {
                "*"
            } else {
                ""
            }
        };
        let names: Vec<String> = titles
            .iter()
            .map(|(id, name, _)| format!("{name}{}", mark(*id)))
            .collect();
        names.join(", ")
    }
}
