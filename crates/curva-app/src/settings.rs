//! The Settings panel, the theme and the dialogs it asks.

mod project;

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
    project_typed: Option<(usize, String)>,
    /// What the Shortcuts tab last said about a file it read or wrote.
    pub(crate) shortcut_notice: Option<String>,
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

/// The interface sizes on offer, in percent.
const INTERFACE_SIZES: [u32; 5] = [100, 125, 150, 175, 200];

/// The smallest and largest interface sizes, in percent, that can be typed or dragged to.
pub(crate) const SMALLEST_SIZE: u32 = 50;
pub(crate) const LARGEST_SIZE: u32 = 300;

/// The zoom for an interface `size` in percent, kept between the smallest and largest sizes.
fn interface_zoom(size: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)] // A small whole number.
    let size = size.clamp(SMALLEST_SIZE, LARGEST_SIZE) as f32;
    size / 100.0
}

/// The words for a key, in the user's language.
type Say<'a> = dyn Fn(&'static str) -> String + 'a;

/// The theme, glass or solid panels, the interface's size, contrast and motion, each a
/// segmented control or a switch, as a settings form in Apple's guidelines.
fn look_settings(ui: &mut egui::Ui, settings: &mut theme::Settings, say: &Say<'_>) {
    ui_kit::section(ui, say("ui.settings.theme"));
    let themes = [
        theme::ThemeChoice::System,
        theme::ThemeChoice::Light,
        theme::ThemeChoice::Dark,
    ];
    let words = [
        "ui.settings.system",
        "ui.settings.light",
        "ui.settings.dark",
    ]
    .map(say);
    let at = themes
        .iter()
        .position(|t| *t == settings.theme)
        .unwrap_or(0);
    if let Some(index) = ui_kit::segmented(ui, &words, at) {
        settings.theme = themes[index];
    }
    ui_kit::section(ui, say("ui.settings.panels"));
    let words = ["ui.settings.glass", "ui.settings.solid"].map(say);
    if let Some(index) = ui_kit::segmented(ui, &words, usize::from(!settings.glass)) {
        settings.glass = index == 0;
    }
    ui_kit::section(ui, say("ui.settings.size"));
    let words = INTERFACE_SIZES.map(|size| format!("{size}%"));
    let at = INTERFACE_SIZES
        .iter()
        .position(|s| *s == settings.interface_size)
        .unwrap_or(0);
    if let Some(index) = ui_kit::segmented(ui, &words, at) {
        settings.interface_size = INTERFACE_SIZES[index];
    }
    // Any size between, typed (a click on the number) or dragged, a percent at a time.
    #[allow(clippy::cast_precision_loss)] // Small whole numbers.
    let mut size = settings.interface_size as f32;
    if ui_kit::slider(
        ui,
        &mut size,
        SMALLEST_SIZE as f32..=LARGEST_SIZE as f32,
        1.0,
        "%",
    ) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let typed = size.round() as u32;
        settings.interface_size = typed.clamp(SMALLEST_SIZE, LARGEST_SIZE);
    }
    ui_kit::toggle(
        ui,
        &mut settings.increased_contrast,
        say("ui.settings.contrast"),
    );
    ui_kit::toggle(ui, &mut settings.reduce_motion, say("ui.settings.motion"));
}

/// The model's unit.
fn unit_choice(ui: &mut egui::Ui, unit: &mut curva_document::Unit, say: &Say<'_>) {
    ui_kit::section(ui, say("ui.settings.units"));
    let words = [
        "ui.settings.mm",
        "ui.settings.m",
        "ui.settings.ft",
        "ui.settings.in",
    ]
    .map(say);
    let units = curva_document::Unit::ALL;
    let at = units.iter().position(|u| u == unit).unwrap_or(0);
    if let Some(index) = ui_kit::segmented(ui, &words, at) {
        *unit = units[index];
    }
}

/// Feet and inches as fractions to a chosen precision, or as decimals.
fn length_display_choice(
    ui: &mut egui::Ui,
    display: &mut curva_document::units::LengthDisplay,
    say: &Say<'_>,
) {
    ui.horizontal(|ui| {
        let words = ["ui.settings.fractions", "ui.settings.decimals"].map(say);
        if let Some(index) = ui_kit::segmented(ui, &words, usize::from(display.decimals)) {
            display.decimals = index == 1;
        }
        ui.add_enabled_ui(!display.decimals, |ui| {
            ui_kit::dropdown_sized(
                ui,
                "fraction precision",
                format!("1/{}\"", display.denominator),
                64.0,
                |ui| {
                    for d in curva_document::units::LengthDisplay::DENOMINATORS {
                        ui_kit::pick(ui, &mut display.denominator, d, format!("1/{d}\""));
                    }
                },
            );
        });
    });
}

/// How many undo steps are kept at least and how much memory they may take at most, and how
/// many steps and megabytes are `held` now.
/// What the alias rows keep between frames: the row being added, the text to import, and what
/// was last refused.
#[derive(Clone, Default)]
struct AliasDraft {
    name: String,
    runs: String,
    text: String,
    note: String,
}

/// The words for a refused alias.
fn refusal_text(why: curva_commands::aliases::Refused) -> String {
    use curva_commands::aliases::Refused;
    match why {
        Refused::BadName => "An alias name is one word and not empty.".to_owned(),
        Refused::EmptyExpansion => "An alias needs something to run.".to_owned(),
        Refused::Taken => "That name is already a command.".to_owned(),
    }
}

/// The aliases: a row each to change what it runs or remove it, a row to add one, and the text to
/// import from or copy to. Names the commands use are refused.
fn alias_rows(ui: &mut egui::Ui, settings: &mut theme::Settings, say: &Say<'_>) {
    use curva_commands::aliases::Aliases;
    let id = egui::Id::new("alias draft");
    let mut draft: AliasDraft = ui.memory_mut(|m| m.data.get_temp(id)).unwrap_or_default();
    let taken = |name: &str| curva_commands::commands::resolve(name).is_some();
    ui_kit::section(ui, say("ui.settings.aliases"));
    let mut aliases = Aliases::from_map(&settings.aliases);
    let mut remove = None;
    let mut edited = Vec::new();
    for (name, runs) in settings.aliases.clone() {
        ui.horizontal(|ui| {
            ui.label(name.as_str());
            let mut text = runs.clone();
            if ui.add(ui_kit::field(&mut text)).changed() {
                edited.push((name.clone(), text));
            }
            if ui.small_button(say("ui.settings.alias_remove")).clicked() {
                remove = Some(name.clone());
            }
        });
    }
    for (name, runs) in edited {
        if let Err(why) = aliases.set(&name, &runs, &taken) {
            draft.note = refusal_text(why);
        }
    }
    if let Some(name) = remove {
        aliases.remove(&name);
    }
    ui.horizontal(|ui| {
        ui.label(say("ui.settings.alias_name"));
        ui.add(ui_kit::field(&mut draft.name));
        ui.label(say("ui.settings.alias_runs"));
        ui.add(ui_kit::field(&mut draft.runs));
        if ui.button(say("ui.settings.alias_add")).clicked() {
            match aliases.set(&draft.name, &draft.runs, &taken) {
                Ok(()) => {
                    draft.name.clear();
                    draft.runs.clear();
                    draft.note.clear();
                }
                Err(why) => draft.note = refusal_text(why),
            }
        }
    });
    ui.add(egui::TextEdit::multiline(&mut draft.text).desired_rows(3));
    ui.horizontal(|ui| {
        if ui.button(say("ui.settings.alias_import")).clicked() {
            let (read, skipped) = Aliases::from_text(&draft.text, &taken);
            for (name, runs) in read.to_map() {
                // Read from the text, so each name was checked there already.
                let _ = aliases.set(&name, &runs, &taken);
            }
            draft.note = if skipped.is_empty() {
                String::new()
            } else {
                format!("Left out: {}", skipped.join("; "))
            };
        }
        if ui.button(say("ui.settings.alias_copy")).clicked() {
            ui.ctx().copy_text(aliases.to_text());
        }
    });
    if !draft.note.is_empty() {
        ui.label(draft.note.as_str());
    }
    settings.aliases = aliases.to_map();
    ui.memory_mut(|m| m.data.insert_temp(id, draft));
}

fn undo_settings(
    ui: &mut egui::Ui,
    settings: &mut theme::Settings,
    held: (usize, usize),
    text: &Translations,
    say: &Say<'_>,
) {
    ui_kit::section(ui, say("ui.settings.undo"));
    ui.horizontal(|ui| {
        ui.label(say("ui.settings.undo_steps"));
        ui.add(egui::DragValue::new(&mut settings.undo_min_steps).range(0..=1000));
    });
    ui.horizontal(|ui| {
        ui.label(say("ui.settings.undo_memory"));
        ui.add(egui::DragValue::new(&mut settings.undo_max_megabytes).range(1..=65536));
    });
    let (steps, bytes) = held;
    ui.label(text.render(&Message::with(
        "ui.settings.undo_held",
        vec![
            steps.to_string(),
            format!("{:.1}", bytes as f64 / theme::MEGABYTE as f64),
        ],
    )));
}

impl Curva {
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

    /// The Settings panel, in tabs: General, Interface, Shortcuts, AI Assistant and About.
    pub(crate) fn settings_piece(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (tab, key) in [
                (SettingsTab::General, "ui.settings.general"),
                (SettingsTab::Interface, "ui.settings.interface"),
                (SettingsTab::Shortcuts, "ui.settings.shortcuts"),
                (SettingsTab::Assistant, "ui.piece.assistant"),
                (SettingsTab::About, "ui.file.about"),
            ] {
                let label = self.text.render(&Message::new(key));
                if ui_kit::tab(ui, self.settings_ui.settings_tab == tab, label).clicked() {
                    self.settings_ui.settings_tab = tab;
                }
            }
        });
        ui.separator();
        ui_kit::scroll(ui, ui_kit::Scroll::Down, |ui| {
            match self.settings_ui.settings_tab {
                SettingsTab::General => self.general_settings(ui),
                SettingsTab::Interface => self.interface_settings(ui),
                SettingsTab::Shortcuts => self.shortcuts_settings(ui),
                SettingsTab::Assistant => self.assistant_settings(ui),
                SettingsTab::About => self.about_settings(ui),
            }
        });
    }

    /// Settings → General: theme, glass or solid panels, the model's unit, the grid, updates.
    pub(crate) fn general_settings(&mut self, ui: &mut egui::Ui) {
        let before = self.settings.clone();
        let mut unit = self.doc.state().unit;
        let held = self.doc.undo_held();
        let text = &self.text;
        let settings = &mut self.settings;
        let say = |key: &'static str| text.render(&Message::new(key));
        look_settings(ui, settings, &say);
        unit_choice(ui, &mut unit, &say);
        let typing = &mut self.settings_ui.project_typed;
        project::rows(ui, &mut self.doc, typing, &say);
        // Feet and inches show as fractions to a chosen precision, or as decimals.
        let mut display = self.doc.state().length_display;
        if matches!(
            self.doc.state().unit,
            curva_document::Unit::Feet | curva_document::Unit::Inches
        ) {
            length_display_choice(ui, &mut display, &say);
        }
        let display_changed = display != self.doc.state().length_display;
        ui_kit::toggle(ui, &mut settings.grid, say("ui.settings.grid"));
        ui_kit::toggle(
            ui,
            &mut settings.descriptions,
            say("ui.settings.descriptions"),
        );
        ui_kit::toggle(ui, &mut settings.trackpad, say("ui.settings.trackpad"));
        alias_rows(ui, settings, &say);
        ui_kit::toggle(ui, &mut settings.check_updates, say("ui.settings.updates"));
        let mut desktop_change = None;
        // From an AppImage, a place in the desktop's applications can be added or removed.
        if desktop::appimage().is_some()
            && let Some(data) = desktop::data_home()
        {
            let mut listed = desktop::added(&data);
            if ui_kit::toggle(ui, &mut listed, say("ui.settings.in_applications")).changed() {
                desktop_change = Some(listed);
            }
        }
        undo_settings(ui, settings, held, text, &say);
        if display_changed {
            self.doc.set_length_display(display);
        }
        if let Some(wanted) = desktop_change {
            self.set_in_applications(wanted);
        }
        if unit != self.doc.state().unit {
            self.settings_ui.unit_asked = Some(unit);
        }
        self.grid_colour_settings(ui);
        if self.settings != before {
            self.settings_saved();
        }
    }

    /// Keeps changed settings: the theme is applied afresh and the settings are saved (not while
    /// measuring speed).
    fn settings_saved(&mut self) {
        self.settings_ui.applied_light = None;
        if self.benchmark.is_none()
            && let Some(file) = theme::file()
        {
            let _ = self.settings.save(&file);
        }
    }

    /// Settings → Interface: every panel with a switch to show or close it, and a way back to the
    /// standard arrangement.
    pub(crate) fn interface_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(
            self.text
                .render(&Message::new("ui.settings.interface_note")),
        );
        let window = self.window_rect;
        for piece in layout::Piece::ALL {
            let mut shown = self.layout.is_shown(piece);
            let name = self.text.render(&Message::new(piece.name_key()));
            if ui_kit::toggle(ui, &mut shown, name).changed() {
                self.layout = if shown {
                    self.layout.restored(piece, window)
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
        }
        ui.add_space(ui_kit::ITEM_GAP);
        if ui
            .button(self.text.render(&Message::new("ui.layout.reset")))
            .clicked()
        {
            self.layout = layout::Layout::default().restored(layout::Piece::Settings, window);
            self.save_layout();
        }
    }

    /// Settings → About: the version, the licence, and the credits.
    pub(crate) fn about_settings(&self, ui: &mut egui::Ui) {
        ui_kit::heading(ui, format!("Curva {}", env!("CARGO_PKG_VERSION")));
        ui.label(self.text.render(&Message::new("ui.about.licence")));
        ui.separator();
        ui.label(include_str!("../../../ATTRIBUTION.md"));
    }

    /// As Rhino does, asks whether changing the unit should scale the model to keep its real
    /// size or keep the numbers as they are.
    pub(crate) fn unit_question(&mut self, ctx: &egui::Context) {
        let Some(unit) = self.settings_ui.unit_asked else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let question = self.text.render(&Message::with(
            "ui.units.question",
            vec![unit.symbol().to_owned()],
        ));
        let buttons = [
            ui_kit::main_choice(say("ui.units.scale")),
            ui_kit::other_choice(say("ui.units.keep")),
            ui_kit::other_choice(say("ui.units.cancel")),
        ];
        let example = self.text.render(&Message::with(
            "ui.units.example",
            crate::corner::wall_in(self.doc.state().unit, unit),
        ));
        let title = say("ui.settings.units");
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
