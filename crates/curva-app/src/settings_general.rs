//! Settings, General page: how Curva looks, what belongs to the model, and how one works.

use crate::settings::{LARGEST_SIZE, SMALLEST_SIZE};
use crate::ui_kit::{setting, setting_group, setting_switch};
use crate::*;
use curva_document::Unit;
use curva_document::units::LengthDisplay;

/// The words of a message, for a function given only what it draws.
pub(crate) type Say<'a> = dyn Fn(&'static str) -> String + 'a;

/// The interface sizes on offer, in percent.
const INTERFACE_SIZES: [u32; 5] = [100, 125, 150, 175, 200];

/// The theme, glass or solid panels, the interface's size, contrast and motion.
fn look(ui: &mut egui::Ui, settings: &mut theme::Settings, say: &Say<'_>) {
    let themes = [
        (theme::ThemeChoice::System, "ui.settings.system"),
        (theme::ThemeChoice::Light, "ui.settings.light"),
        (theme::ThemeChoice::Dark, "ui.settings.dark"),
    ];
    setting(ui, &say("ui.settings.theme"), None, |ui| {
        let words = themes.map(|(_, key)| say(key));
        let at = themes.iter().position(|(t, _)| *t == settings.theme);
        if let Some(index) = ui_kit::segmented(ui, &words, at.unwrap_or(0)) {
            settings.theme = themes[index].0;
        }
    });
    setting(ui, &say("ui.settings.panels"), None, |ui| {
        let words = ["ui.settings.glass", "ui.settings.solid"].map(say);
        if let Some(index) = ui_kit::segmented(ui, &words, usize::from(!settings.glass)) {
            settings.glass = index == 0;
        }
    });
    interface_size(ui, &mut settings.interface_size, say);
    let words = say("ui.settings.contrast");
    setting_switch(ui, &mut settings.increased_contrast, &words, None);
    let words = say("ui.settings.motion");
    let note = say("ui.settings.motion_note");
    setting_switch(ui, &mut settings.reduce_motion, &words, Some(&note));
}

/// The interface's size: one of the usual ones, or any between typed (a click on the number) or
/// dragged, a percent at a time.
fn interface_size(ui: &mut egui::Ui, size: &mut u32, say: &Say<'_>) {
    setting(ui, &say("ui.settings.size"), None, |ui| {
        let words = INTERFACE_SIZES.map(|size| format!("{size}%"));
        let at = INTERFACE_SIZES.iter().position(|s| s == size);
        // None is marked for a size of one's own.
        if let Some(index) = ui_kit::segmented(ui, &words, at.unwrap_or(usize::MAX)) {
            *size = INTERFACE_SIZES[index];
        }
    });
    let own = say("ui.settings.own_size");
    setting(ui, &own, None, |ui| {
        #[allow(clippy::cast_precision_loss)] // Small whole numbers.
        let (mut percent, ends) = (*size as f32, SMALLEST_SIZE as f32..=LARGEST_SIZE as f32);
        if ui_kit::slider(ui, &mut percent, ends, 1.0, "%") {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let typed = percent.round() as u32;
            *size = typed.clamp(SMALLEST_SIZE, LARGEST_SIZE);
        }
    });
}

/// The model's unit.
fn unit_choice(ui: &mut egui::Ui, unit: &mut Unit, say: &Say<'_>) {
    let note = say("ui.settings.units_note");
    setting(ui, &say("ui.settings.units"), Some(&note), |ui| {
        let words = [
            "ui.settings.mm",
            "ui.settings.m",
            "ui.settings.ft",
            "ui.settings.in",
        ]
        .map(say);
        let units = Unit::ALL;
        let at = units.iter().position(|u| u == unit).unwrap_or(0);
        if let Some(index) = ui_kit::segmented(ui, &words, at) {
            *unit = units[index];
        }
    });
}

/// Feet and inches as fractions to a chosen precision, or as decimals.
fn length_display(ui: &mut egui::Ui, display: &mut LengthDisplay, say: &Say<'_>) {
    setting(ui, &say("ui.settings.lengths"), None, |ui| {
        let words = ["ui.settings.fractions", "ui.settings.decimals"].map(say);
        if let Some(index) = ui_kit::segmented(ui, &words, usize::from(display.decimals)) {
            display.decimals = index == 1;
        }
        ui.add_enabled_ui(!display.decimals, |ui| {
            let shown = format!("1/{}\"", display.denominator);
            ui_kit::dropdown_sized(ui, "fraction precision", shown, 64.0, |ui| {
                for d in LengthDisplay::DENOMINATORS {
                    ui_kit::pick(ui, &mut display.denominator, d, format!("1/{d}\""));
                }
            });
        });
    });
}

/// How many undo steps are kept at least and how much memory they may take at most; `held` says
/// how many are kept now.
fn undo(ui: &mut egui::Ui, settings: &mut theme::Settings, held: &str, say: &Say<'_>) {
    setting(ui, &say("ui.settings.undo_steps"), Some(held), |ui| {
        ui.add(egui::DragValue::new(&mut settings.undo_min_steps).range(0..=1000));
    });
    setting(ui, &say("ui.settings.undo_memory"), None, |ui| {
        ui.add(egui::DragValue::new(&mut settings.undo_max_megabytes).range(1..=65536));
    });
}

/// The trackpad, descriptions and updates.
fn working(ui: &mut egui::Ui, settings: &mut theme::Settings, say: &Say<'_>) {
    let note = say("ui.settings.trackpad_note");
    let words = say("ui.settings.trackpad");
    setting_switch(ui, &mut settings.trackpad, &words, Some(&note));
    let words = say("ui.settings.descriptions");
    setting_switch(ui, &mut settings.descriptions, &words, None);
    let words = say("ui.settings.updates");
    setting_switch(ui, &mut settings.check_updates, &words, None);
}

impl Curva {
    /// Settings → General: how Curva looks, what belongs to the model, and how one works.
    pub(crate) fn general_settings(&mut self, ui: &mut egui::Ui) {
        let before = self.settings.clone();
        let mut unit = self.doc.state().unit;
        let mut display = self.doc.state().length_display;
        let held = self.undo_held();
        let text = &self.text;
        let settings = &mut self.settings;
        let say = |key: &'static str| text.render(&Message::new(key));
        setting_group(ui, say("ui.settings.look"), |ui| look(ui, settings, &say));
        setting_group(ui, say("ui.settings.model"), |ui| {
            unit_choice(ui, &mut unit, &say);
            if matches!(self.doc.state().unit, Unit::Feet | Unit::Inches) {
                length_display(ui, &mut display, &say);
            }
            file_templates::default_choice(ui, settings, text);
            setting_switch(ui, &mut settings.grid, &say("ui.settings.grid"), None);
            undo(ui, settings, &held, &say);
        });
        let typing = &mut self.settings_ui.project_typed;
        let doc = &mut self.doc;
        setting_group(ui, say("ui.settings.project"), |ui| {
            settings::project::rows(ui, doc, typing, &say);
        });
        let mut listed = None;
        setting_group(ui, say("ui.settings.working"), |ui| {
            working(ui, settings, &say);
            // From an AppImage, a place in the desktop's applications can be added or removed.
            if desktop::appimage().is_some()
                && let Some(data) = desktop::data_home()
            {
                let mut now = desktop::added(&data);
                if setting_switch(ui, &mut now, &say("ui.settings.in_applications"), None) {
                    listed = Some(now);
                }
            }
        });
        if display != self.doc.state().length_display {
            self.doc.set_length_display(display);
        }
        if let Some(wanted) = listed {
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

    /// How many undo steps are kept now, and the memory they take.
    fn undo_held(&self) -> String {
        let (steps, bytes) = self.doc.undo_held();
        let megabytes = bytes as f64 / theme::MEGABYTE as f64;
        self.text.render(&Message::with(
            "ui.settings.undo_held",
            vec![steps.to_string(), format!("{megabytes:.1}")],
        ))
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
}
