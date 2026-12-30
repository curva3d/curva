//! The Settings panel, the theme and the dialogs it asks.

pub(crate) mod project;

use crate::*;

/// The Settings panel's tab and the questions it is asking.
#[derive(Default)]
pub(crate) struct SettingsUi {
    /// The Settings panel's tab showing.
    pub(crate) settings_tab: SettingsTab,
    /// A unit chosen in Settings, while asking whether to scale the model to it.
    pub(crate) unit_asked: Option<curva_document::Unit>,
    /// Whether the light theme, and increased contrast, were last put in use, once they have been.
    pub(crate) applied_light: Option<(bool, bool)>,
    /// The Style panel.
    pub(crate) styles: crate::style_panel::StylePanel,
    /// The Shortcuts tab: the command whose next key press is being taken, if any.
    pub(crate) capturing: Option<crate::keymap::Action>,
    /// Whether the Shortcuts tab was drawn in the last frame. A key press is taken for it only then,
    /// so a closed tab never keeps the shortcuts from working.
    pub(crate) shortcut_drawn: bool,
    /// The file dialog the Shortcuts tab opened, and where its answer comes back.
    pub(crate) shortcut_file: Option<crate::shortcut_settings::ShortcutFile>,
    /// The project's detail being typed, by its place in the list, and what is typed so far.
    pub(crate) project_typed: Option<(usize, String)>,
    /// What the Shortcuts tab last said about a file it read or wrote.
    pub(crate) shortcut_notice: Option<String>,
    /// The Shortcuts tab's profile being renamed: the name typed so far while the field is open.
    pub(crate) rename_profile: Option<String>,
}

/// The Settings panel's tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    #[default]
    General,
    Interface,
    Shortcuts,
    Assistant,
    About,
}

/// The smallest and largest interface sizes, in percent, that can be typed or dragged to.
pub(crate) const SMALLEST_SIZE: u32 = 50;
pub(crate) const LARGEST_SIZE: u32 = 300;

/// The zoom for an interface `size` in percent, kept between the smallest and largest sizes.
fn interface_zoom(size: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)] // A small whole number.
    let size = size.clamp(SMALLEST_SIZE, LARGEST_SIZE) as f32;
    size / 100.0
}

impl Curva {
    /// The least the window can be made, in points, so that a larger interface asks for a larger
    /// window; less on a screen smaller than that. Pictures and checks take any size.
    fn keep_window_large_enough(&self, ctx: &egui::Context) {
        if self.startup.pictures_run || ui_checks::recording() {
            return;
        }
        let screen = ctx.input(|input| input.viewport().monitor_size);
        let least = screen.map_or(ui_kit::LEAST_WINDOW, |size| ui_kit::LEAST_WINDOW.min(size));
        let id = egui::Id::NULL.with("least window");
        // Read the zoom before the data lock: a read inside `data_mut` locks the context again.
        let zoom = ctx.zoom_factor();
        if ctx.data(|data| data.get_temp(id)) != Some((least, zoom)) {
            ctx.data_mut(|data| data.insert_temp(id, (least, zoom)));
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(least));
        }
    }

    /// Puts the chosen theme in use (or the system's), when it changes: the interface's look,
    /// the viewports' grids and the colours objects are drawn in.
    pub(crate) fn apply_theme(&mut self, ctx: &egui::Context) {
        ui_kit::set_reduce_motion(self.settings.reduce_motion);
        ui_kit::set_descriptions(self.settings.descriptions);
        // Curva sets the size itself, from Settings and its own keys.
        if ctx.options(|options| options.zoom_with_keyboard) {
            ctx.options_mut(|options| options.zoom_with_keyboard = false);
        }
        let zoom = interface_zoom(self.settings.interface_size);
        if (ctx.zoom_factor() - zoom).abs() > f32::EPSILON {
            ctx.set_zoom_factor(zoom);
        }
        self.keep_window_large_enough(ctx);
        let light = self.settings.light(ctx.system_theme());
        let contrast = self.settings.increased_contrast;
        if self.settings_ui.applied_light == Some((light, contrast)) {
            return;
        }
        self.settings_ui.applied_light = Some((light, contrast));
        theme::use_light(light, contrast);
        ui_kit::apply_theme(ctx);
        for pane in &mut self.panes {
            let plane = pane.plane;
            pane.set_plane(plane);
        }
        self.drawn = None;
    }

    /// Brings the Settings panel out at a tab: back from closed, floating in the centre of the
    /// window, or to the front of the panel holding it.
    pub(crate) fn open_settings(&mut self, tab: SettingsTab) {
        self.settings_ui.settings_tab = tab;
        self.show_panels_again();
        let window = self.window_rect;
        self.layout = self.layout.restored(layout::Piece::Settings, window);
        if let Some(panel) = self.layout.panel_of(layout::Piece::Settings)
            && let Some(index) = self
                .layout
                .place(panel)
                .and_then(|p| p.pieces.iter().position(|p| *p == layout::Piece::Settings))
        {
            self.layout = self
                .layout
                .with_active(panel, index)
                .with_hidden(panel, false);
        }
        self.save_layout();
    }

    /// The Settings panel, in pages: General, Interface, Shortcuts, AI Assistant and About.
    pub(crate) fn settings_piece(&mut self, ui: &mut egui::Ui) {
        let tabs: [(SettingsTab, &'static str, icons::panels::PanelIcon); 5] = [
            (
                SettingsTab::General,
                "ui.settings.general",
                icons::panels::properties,
            ),
            (
                SettingsTab::Interface,
                "ui.settings.interface",
                icons::panels::panel,
            ),
            (
                SettingsTab::Shortcuts,
                "ui.settings.shortcuts",
                icons::panels::select,
            ),
            (
                SettingsTab::Assistant,
                "ui.piece.assistant",
                icons::panels::spark,
            ),
            (SettingsTab::About, "ui.file.about", icons::panels::more),
        ];
        let pages = tabs.map(|(_, key, icon)| (self.text.render(&Message::new(key)), icon));
        let panel = self.layout.panel_of(layout::Piece::Settings);
        let place = panel.and_then(|panel| self.layout.place(panel));
        let dialog = place.is_some_and(layout::Place::is_dialog);
        let showing = self.settings_ui.settings_tab;
        let at = tabs.iter().position(|(tab, ..)| *tab == showing);
        let clicked = ui_kit::side_pages(ui, &pages, at.unwrap_or(0), dialog, |ui| match showing {
            SettingsTab::General => self.general_settings(ui),
            SettingsTab::Interface => self.interface_settings(ui),
            SettingsTab::Shortcuts => self.shortcuts_settings(ui),
            SettingsTab::Assistant => self.assistant_settings(ui),
            SettingsTab::About => self.about_settings(ui),
        });
        if let Some(index) = clicked {
            self.settings_ui.settings_tab = tabs[index].0;
        }
    }

    /// Settings → Interface: every panel with a switch to show or close it, and a way back to the
    /// standard arrangement.
    pub(crate) fn interface_settings(&mut self, ui: &mut egui::Ui) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut turned = None;
        ui_kit::setting_group(ui, say("ui.settings.panels"), |ui| {
            for piece in layout::Piece::ALL {
                let mut shown = self.layout.is_shown(piece);
                if ui_kit::setting_switch(ui, &mut shown, &say(piece.name_key()), None) {
                    turned = Some((piece, shown));
                }
            }
        });
        ui_kit::setting_note(ui, say("ui.settings.interface_note"));
        let reset = ui.button(say("ui.layout.reset")).clicked();
        if let Some((piece, shown)) = turned {
            self.layout = if shown {
                self.layout.restored(piece, self.window_rect)
            } else {
                // Only this piece goes, even from a panel with others.
                let alone = self.layout.pulled(
                    piece,
                    layout::Dock::Floating { x: 0.0, y: 0.0 },
                    layout::FLOATING_STANDARD,
                );
                alone.closing(piece)
            };
            self.save_layout();
        }
        if reset {
            self.reset_workspace();
            self.open_piece(layout::Piece::Settings);
        }
    }

    /// Settings → About: the mark, the version, the licence, and the credits.
    pub(crate) fn about_settings(&mut self, ui: &mut egui::Ui) {
        let mark = self.top_mark(ui.ctx());
        let line = self.text.render(&Message::new("ui.about.line"));
        let name = format!("Curva {}", env!("CARGO_PKG_VERSION"));
        ui_kit::about_heading(ui, mark.as_ref(), name, line);
        ui.label(self.text.render(&Message::new("ui.about.licence")));
        ui_kit::setting_group(
            ui,
            self.text.render(&Message::new("ui.about.credits")),
            |ui| {
                ui_kit::setting_note(ui, include_str!("../../../ATTRIBUTION.md"));
            },
        );
    }

    /// As Rhino does, asks whether changing the unit should scale the model to keep its real
    /// size or keep the numbers as they are.
    pub(crate) fn unit_question(&mut self, ctx: &egui::Context) {
        let Some(unit) = self.settings_ui.unit_asked else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let name = say(match unit {
            curva_document::Unit::Millimetres => "ui.settings.mm",
            curva_document::Unit::Metres => "ui.settings.m",
            curva_document::Unit::Feet => "ui.settings.ft",
            curva_document::Unit::Inches => "ui.settings.in",
        })
        .to_lowercase();
        let with_name = |key| self.text.render(&Message::with(key, vec![name.clone()]));
        let (title, question) = (with_name("ui.units.title"), with_name("ui.units.question"));
        let buttons = [
            ui_kit::main_choice(say("ui.units.scale")),
            ui_kit::other_choice(say("ui.units.keep")),
            ui_kit::other_choice(say("ui.units.cancel")),
        ];
        let example = self.text.render(&Message::with(
            "ui.units.example",
            crate::corner::wall_in(self.doc.state().unit, unit),
        ));
        let answer = ui_kit::dialog(ctx, "unit question", &title, &buttons, |ui| {
            ui.label(question);
            ui.label(ui_kit::quiet(example));
        })
        .map(|index| [Some(true), Some(false), None][index]);
        if let Some(choice) = answer {
            self.settings_ui.unit_asked = None;
            if let Some(scale) = choice {
                let before = self.doc.state().clone();
                self.doc.set_unit(unit, scale);
                self.doc.record_change(before);
            }
        }
    }

    /// The Display panel: the active viewport's display mode, as a button with a V pointing down
    /// that opens the list of modes.
    pub(crate) fn display_piece(&mut self, ui: &mut egui::Ui) {
        let current = self.panes[self.active].display;
        let title = self.text.render(&Message::new(mode_key(current)));
        let mut chosen = None;
        // The display mode and, beside it, the view (`panels::view_picker`).
        let half = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(60.0);
        ui.horizontal(|ui| {
            ui_kit::dropdown_sized(ui, "display mode", title, half, |ui| {
                for mode in DISPLAY_MODES {
                    let name = self.text.render(&Message::new(mode_key(mode)));
                    if ui_kit::choice(ui, mode == current, name).clicked() {
                        chosen = Some(mode);
                    }
                }
            });
            // A flat space is always seen from above (#872).
            ui.add_enabled_ui(!self.in_flat_space(), |ui| self.view_picker(ui));
        });
        if let Some(mode) = chosen {
            self.panes[self.active].set_display(mode);
        }
    }

    /// Settings → AI Assistant.
    pub(crate) fn assistant_settings(&mut self, ui: &mut egui::Ui) {
        self.assistant_connections(ui);
    }

    /// Keeps the settings for the next session.
    pub(crate) fn save_settings(&self) {
        if self.benchmark.is_none()
            && !self.startup.pictures_run
            && let Some(file) = theme::file()
        {
            let _ = self.settings.save(&file);
        }
    }
}
