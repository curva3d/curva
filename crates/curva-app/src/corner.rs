//! The corner at the bottom right (owner, 22 December 2026): a bar with the display style, the
//! model's unit and Curva's version, and over it the buttons that move the view.

use crate::ui_kit::{CORNER_GAP, NARROW_WINDOW, NAVIGATION_HEIGHT, NAVIGATION_WIDTH};
use crate::*;
use curva_document::Unit;

/// The units a model can be in, in the order they are offered.
pub(crate) const UNITS: [(Unit, &str); 4] = [
    (Unit::Millimetres, "ui.unit.millimetres"),
    (Unit::Metres, "ui.unit.metres"),
    (Unit::Feet, "ui.unit.feet"),
    (Unit::Inches, "ui.unit.inches"),
];

/// What the buttons over the bar do, by the keys of their names.
pub(crate) const VIEW_BUTTONS: [&str; 4] =
    ["ui.nav.orbit", "ui.nav.extents", "ui.nav.home", "ui.focus"];

impl Curva {
    /// The display style, the unit and the version, with the view's buttons over them.
    pub(crate) fn corner_piece(&mut self, ui: &mut egui::Ui) {
        let bar = ui.available_rect_before_wrap();
        let narrow = self.window_rect.width() < NARROW_WINDOW;
        let version = format!("v{}", env!("CARGO_PKG_VERSION"));
        let width = ui_kit::chip_line(ui, ui_kit::CHIP_GAP, |ui| {
            // Views that share the window each have their own style beside their name.
            if self.shown.alone().is_some() {
                self.style_choice(ui);
            }
            self.unit_choice(ui, narrow.then_some(version.as_str()));
            if !narrow {
                ui_kit::bar_caption(ui, &version);
            }
        });
        self.bar_width(2, width);
        let alone = self
            .layout
            .place(layout::Piece::Corner)
            .is_some_and(layout::Place::is_fitted_bar);
        if alone {
            self.view_buttons(ui.ctx(), bar.expand(ui_kit::CORNER_PAD));
        }
    }

    /// The active view's display style.
    fn style_choice(&mut self, ui: &mut egui::Ui) {
        let current = self.panes[self.active].display;
        let above = |opener: &egui::Response, add: &mut dyn FnMut(&mut egui::Ui)| {
            ui_kit::popup_above(opener, ui_kit::MENU_WIDTH, add)
        };
        if let Some(mode) = self.style_menu(ui, current, ui_kit::Opener::Button, above) {
            self.panes[self.active].set_display(mode);
        }
    }

    /// The display styles, opened from the name of the `current` one as `open` places them; the
    /// one chosen. It is as wide as the longest, so nothing moves when it changes.
    pub(crate) fn style_menu(
        &self,
        ui: &mut egui::Ui,
        current: DisplayMode,
        look: ui_kit::Opener,
        open: impl Fn(&egui::Response, &mut dyn FnMut(&mut egui::Ui)),
    ) -> Option<DisplayMode> {
        let names = grid::DISPLAY_MODES.map(|mode| {
            let name = self.text.render(&Message::new(mode_key(mode)));
            (mode, name)
        });
        let width = names
            .iter()
            .map(|(_, name)| ui_kit::name_opener_width(ui, look, name))
            .fold(0.0, f32::max);
        let shown = names.iter().find(|(mode, _)| *mode == current);
        let shown = shown.map_or("", |(_, name)| name.as_str());
        let opener = ui_kit::name_opener(ui, look, width, shown, None);
        ui_checks::note_spot(ui.ctx(), ("corner", "style"), opener.rect);
        let opener = ui_kit::described(opener, || self.about("ui.display_style"));
        let mut chosen = None;
        open(&opener, &mut |ui| {
            for (mode, name) in &names {
                if ui_kit::menu_choice(ui, *mode == current, name).clicked() {
                    chosen = Some(*mode);
                    ui.close();
                }
            }
        });
        chosen
    }

    /// The model's unit. Choosing another asks whether to scale the model, as Settings does. The
    /// `version` is said here when it has no room of its own.
    fn unit_choice(&mut self, ui: &mut egui::Ui, version: Option<&str>) {
        let current = self.doc.state().unit;
        let look = ui_kit::Opener::Button;
        let width = UNITS
            .iter()
            .map(|(unit, _)| ui_kit::name_opener_width(ui, look, unit.symbol()))
            .fold(0.0, f32::max);
        let opener = ui_kit::name_opener(ui, look, width, current.symbol(), None);
        ui_checks::note_spot(ui.ctx(), ("corner", "unit"), opener.rect);
        let mut about = self.about("ui.unit");
        if let Some(version) = version {
            about.keys = format!("Curva {version}");
        }
        let opener = ui_kit::described(opener, || about);
        let mut chosen = None;
        ui_kit::popup_above(&opener, ui_kit::MENU_WIDTH, |ui| {
            for (unit, key) in UNITS {
                let name = self.text.render(&Message::new(key));
                if ui_kit::menu_choice(ui, unit == current, &name).clicked() {
                    chosen = Some(unit);
                    ui.close();
                }
            }
        });
        if let Some(unit) = chosen.filter(|unit| *unit != current) {
            self.settings_ui.unit_asked = Some(unit);
        }
    }

    /// Orbit, Zoom extents, Home and Focus view, in a bar of their own over the one at `bar`.
    fn view_buttons(&mut self, ctx: &egui::Context, bar: egui::Rect) {
        let place = egui::Rect::from_min_size(
            egui::pos2(
                bar.max.x - NAVIGATION_WIDTH,
                bar.min.y - CORNER_GAP - NAVIGATION_HEIGHT,
            ),
            egui::vec2(NAVIGATION_WIDTH, NAVIGATION_HEIGHT),
        );
        let about = VIEW_BUTTONS.map(|key| self.about(key));
        // A flat space is always seen from above (#872).
        let turns = !self.in_flat_space();
        let icons = [
            icons::panels::orbit as icons::panels::PanelIcon,
            icons::panels::extents,
            icons::panels::home,
            icons::panels::focus,
        ];
        let buttons = VIEW_BUTTONS.into_iter().zip(icons).zip(about);
        let shown: Vec<egui::Response> =
            ui_kit::small_bar(ctx, "view buttons", place, self.settings.glass, |ui| {
                buttons
                    .map(|((key, icon), about)| {
                        let enabled = turns || key != "ui.nav.orbit";
                        let button = ui_kit::view_button(ui, enabled, icon, about);
                        ui_checks::note_spot(ui.ctx(), ("corner", key), button.rect);
                        button
                    })
                    .collect()
            });
        let [orbit, extents, home, focus] = shown.as_slice() else {
            return;
        };
        let turned = orbit.drag_delta();
        let locked = self.pane_view_locked(self.active);
        if orbit.dragged()
            && turned != egui::Vec2::ZERO
            && crate::navigation::pane_camera_may_change(locked)
        {
            let (dx, dy) = (f64::from(turned.x), f64::from(turned.y));
            self.panes[self.active].camera.orbit(dx, dy);
        }
        if extents.clicked() {
            self.apply_view(ViewRequest::ZoomExtents);
        }
        if home.clicked() {
            self.view_home();
        }
        if focus.clicked() {
            self.ask_focus(!self.is_focused());
        }
    }

    /// The active view as it started, with the whole model in it. `UndoView` goes back.
    fn view_home(&mut self) {
        if !self.in_flat_space() {
            let pane = &mut self.panes[self.active];
            pane.camera = pane.view.camera();
        }
        self.refresh_scene();
        if let Some((low, high)) = self.outlines.bounds() {
            self.frame_pane(self.active, low, high);
        }
    }
}

/// A wall three metres long as `from` says it, then in `to` scaled, and in `to` with its number
/// kept, for the question about changing the unit.
pub(crate) fn wall_in(from: Unit, to: Unit) -> Vec<String> {
    let long = |unit: Unit| {
        let text = format!("{:.2}", 3000.0 / unit.millimetres());
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    vec![
        format!("{} {}", long(from), from.symbol()),
        format!("{} {}", long(to), to.symbol()),
        format!("{} {}", long(from), to.symbol()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_about_the_unit_shows_both_answers_on_a_wall() {
        let said = wall_in(Unit::Millimetres, Unit::Metres);
        assert_eq!(said, ["3000 mm", "3 m", "3000 m"]);
        let said = wall_in(Unit::Metres, Unit::Feet);
        assert_eq!(said, ["3 m", "9.84 ft", "3 ft"]);
    }
}
