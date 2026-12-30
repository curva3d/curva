//! The two themes, and the settings that choose between them (spec
//! `docs/specs/ui-look-and-layout.md` §1): warm greys in the Claude app's manner, one accent,
//! orange `#e0782f`, and Inter for the interface. The theme in use is kept here so every part of
//! the interface paints with it.

use eframe::egui::{self, Color32};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// The one accent, for two things only: what is selected in the model and the tool in use (owner,
/// 22 December 2026). With them go what the tool shows in the 3D view, as previews and held
/// snaps. The interface's own chosen things are neutral.
pub const ACCENT: Color32 = Color32::from_rgb(0xe0, 0x78, 0x2f);

/// The button of the tool in use, and its icon and name.
pub const TOOL: Color32 = ACCENT;
pub const TOOL_TEXT: Color32 = Color32::from_rgb(0x1c, 0x1d, 0x21);

/// The selection window's edge and fill, over the viewports.
pub const SELECTION_BOX_EDGE: Color32 = Color32::from_rgb(230, 230, 235);
pub const SELECTION_BOX_FILL: Color32 = Color32::from_rgba_premultiplied(30, 40, 60, 40);

/// Behind pictures for agents: the dark grey they had before Bevy drew them.
pub const PICTURE_BACKGROUND: Color32 = Color32::from_rgb(28, 31, 36);

/// White paper, behind the Hidden and Technical display modes' pictures.
pub const PAPER: Color32 = Color32::WHITE;

/// Rhino's Shaded viewport grey, behind the look pictures for comparing with it.
pub const RHINO_GREY: Color32 = Color32::from_rgb(158, 163, 171);

// Drawn over the 3D view, in both themes.

/// A control point that is not picked.
pub const GRIP_COLOUR: Color32 = Color32::from_rgb(235, 235, 245);

/// A picked control point, in the accent like selected objects.
pub const GRIP_PICKED: Color32 = ACCENT;

/// The thin edge round a control point, so that it shows on anything.
pub const GRIP_EDGE: Color32 = Color32::BLACK;
/// The colour of the handles a selected wall shows: its height grip, the outline of a height being
/// dragged and its flip arrow.
pub const HANDLE: Color32 = Color32::from_rgb(200, 120, 40);

/// The lines between a smooth curve's control points.
pub const CONTROL_POLYGON: Color32 = Color32::from_rgb(150, 150, 165);

/// Laid over the picked faces and edges of a body.
pub const PART_TINT: Color32 = Color32::from_rgba_unmultiplied_const(255, 220, 60, 90);

/// The gumball's x, y and z axes.
pub const GUMBALL_AXES: [Color32; 3] = [
    Color32::from_rgb(230, 80, 80),
    Color32::from_rgb(90, 200, 100),
    Color32::from_rgb(90, 130, 240),
];

/// The Massing display mode's background (#551): light blue at the top shading to a light,
/// slightly warm grey at the bottom, behind the model as every display mode's background is.
pub const MASSING_SKY: (Color32, Color32) = (
    Color32::from_rgb(170, 204, 232),
    Color32::from_rgb(184, 184, 179),
);

/// A layout's sheet.
pub const SHEET: Color32 = Color32::from_rgb(250, 250, 247);

/// The lines drawn on a sheet, from 0 to 1.
pub const PAPER_INK: [f32; 3] = [0.12, 0.12, 0.14];

// In the icons, in both themes.

/// The x axis of a construction plane.
pub const ICON_X_AXIS: Color32 = Color32::from_rgb(220, 90, 80);

/// The z axis of a construction plane.
pub const ICON_Z_AXIS: Color32 = Color32::from_rgb(90, 130, 230);

/// One theme's colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Whether it is the dark one.
    pub dark: bool,
    /// Whether Increase contrast is on: panels have a line round them.
    pub contrast: bool,
    /// Behind everything.
    pub window: Color32,
    /// The 3D view's colour at the bottom, which it shades to from `window` at the top.
    pub window_low: Color32,
    /// Laid over the paper around a sheet, so that the sheet lies on the view's own grey and what
    /// is beside it still shows.
    pub desk: Color32,
    /// A solid panel.
    pub panel: Color32,
    /// A glass panel, which lets a little of the model through.
    pub glass: Color32,
    /// A fine line between parts of a panel, and the outline of a chip that is off. Panels
    /// themselves have no edge.
    pub panel_edge: Color32,
    /// A line that must be seen: a focused field's edge, where a dragged row would land.
    pub line_strong: Color32,
    /// Text.
    pub text: Color32,
    /// Quieter text: titles, hints.
    pub quiet: Color32,
    /// A button or field at rest.
    pub control: Color32,
    /// A button or field under the pointer.
    pub hover: Color32,
    /// A chosen tab, row or menu item: a wash behind words in the text colour.
    pub chosen: Color32,
    /// Something switched on, as Ortho: filled.
    pub on: Color32,
    /// The words on something switched on.
    pub on_text: Color32,
    /// Something live and working, such as a connected agent.
    pub live: Color32,
    /// Errors and what destroys something: red, never the accent.
    pub danger: Color32,
    /// The viewport's colours.
    pub viewport: curva_viewport::Palette,
}

/// The dark theme (owner, 22 December 2026: the panels and the 3D view were too dark; the values
/// are in `docs/specs/ui-frame.md` §3): middle greys, slightly cool, the panels nearly solid glass
/// a little darker than the view they float on.
pub const DARK: Theme = Theme {
    dark: true,
    contrast: false,
    window: Color32::from_rgb(0x5f, 0x62, 0x6c),
    window_low: Color32::from_rgb(0x45, 0x47, 0x50),
    desk: Color32::from_rgba_unmultiplied_const(45, 47, 54, 204),
    panel: Color32::from_rgb(0x43, 0x45, 0x4d),
    glass: Color32::from_rgba_unmultiplied_const(0x3c, 0x3e, 0x46, 240),
    panel_edge: white_at(20),
    line_strong: white_at(56),
    text: Color32::from_rgb(0xf2, 0xf3, 0xf5),
    quiet: Color32::from_rgb(0xd6, 0xd8, 0xde),
    control: white_at(20),
    hover: white_at(41),
    chosen: white_at(41),
    on: Color32::from_rgb(0xf2, 0xf3, 0xf5),
    on_text: Color32::from_rgb(0x2f, 0x31, 0x38),
    live: Color32::from_rgb(0x7a, 0xd3, 0x89),
    danger: Color32::from_rgb(0xff, 0xbe, 0xb4),
    viewport: curva_viewport::Palette::DARK,
};

/// The light theme (owner, 22 December 2026): white glass over a white view that shades to a pale
/// cool grey, with fine dark edges.
pub const LIGHT: Theme = Theme {
    dark: false,
    contrast: false,
    window: Color32::WHITE,
    window_low: Color32::from_rgb(0xe4, 0xe7, 0xec),
    desk: Color32::from_rgba_unmultiplied_const(190, 196, 206, 102),
    panel: Color32::WHITE,
    glass: Color32::from_rgba_unmultiplied_const(0xff, 0xff, 0xff, 230),
    panel_edge: black_at(15),
    line_strong: black_at(36),
    text: Color32::from_rgb(0x1c, 0x1d, 0x21),
    quiet: Color32::from_rgb(0x57, 0x5a, 0x64),
    control: black_at(13),
    hover: black_at(26),
    chosen: black_at(26),
    on: Color32::from_rgb(0x1c, 0x1d, 0x21),
    on_text: Color32::WHITE,
    live: Color32::from_rgb(0x1b, 0x77, 0x33),
    danger: Color32::from_rgb(0xaf, 0x30, 0x27),
    viewport: curva_viewport::Palette::LIGHT,
};

/// The dark theme with Increase contrast on, as Apple's accessibility setting: solid panels,
/// firmer edges and controls, and quiet text closer to the rest.
pub const DARK_CONTRAST: Theme = Theme {
    contrast: true,
    panel: Color32::from_rgb(0x2c, 0x2e, 0x34),
    glass: Color32::from_rgb(0x2c, 0x2e, 0x34),
    panel_edge: white_at(115),
    line_strong: white_at(150),
    text: Color32::WHITE,
    quiet: Color32::from_rgb(0xe6, 0xe7, 0xeb),
    control: white_at(30),
    hover: white_at(56),
    chosen: white_at(56),
    on: Color32::WHITE,
    on_text: Color32::BLACK,
    ..DARK
};

/// The light theme with Increase contrast on.
pub const LIGHT_CONTRAST: Theme = Theme {
    contrast: true,
    glass: Color32::WHITE,
    panel_edge: black_at(89),
    line_strong: black_at(130),
    text: Color32::BLACK,
    quiet: Color32::from_rgb(0x3c, 0x3e, 0x46),
    control: black_at(28),
    hover: black_at(48),
    chosen: black_at(48),
    on: Color32::BLACK,
    live: Color32::from_rgb(0x12, 0x5c, 0x26),
    danger: Color32::from_rgb(0x96, 0x1f, 0x17),
    ..LIGHT
};

/// A wash of white, `alpha` strong out of 255, over whatever is behind.
const fn white_at(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

/// A wash of black, `alpha` strong out of 255.
const fn black_at(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(0, 0, 0, alpha)
}

static LIGHT_ON: AtomicBool = AtomicBool::new(false);
static CONTRAST_ON: AtomicBool = AtomicBool::new(false);

/// The theme in use.
#[must_use]
pub fn current() -> &'static Theme {
    match (
        LIGHT_ON.load(Ordering::Relaxed),
        CONTRAST_ON.load(Ordering::Relaxed),
    ) {
        (true, false) => &LIGHT,
        (true, true) => &LIGHT_CONTRAST,
        (false, false) => &DARK,
        (false, true) => &DARK_CONTRAST,
    }
}

/// Puts the light or dark theme in use, with or without increased contrast.
pub fn use_light(light: bool, contrast: bool) {
    LIGHT_ON.store(light, Ordering::Relaxed);
    CONTRAST_ON.store(contrast, Ordering::Relaxed);
}

/// Which theme to use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    /// The system's.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// The print choices last made. Which sheets are ticked is not kept.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrintChoices {
    /// The colours: `Colour`, `Grey` or `Black`; anything else prints as shown.
    pub colour: String,
    /// The paper's name, such as `A3`; empty for the sheet's own size.
    pub paper: String,
    /// Whether line widths stay as set when a page is drawn smaller.
    pub keep_widths: bool,
    /// Whether it goes to the printer rather than a PDF.
    pub printer: bool,
    /// Whether each sheet is its own PDF.
    pub each_sheet: bool,
}

/// The user's settings, kept beside the layout in Curva's own folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Which theme.
    pub theme: ThemeChoice,
    /// Glass panels, which let a little of the model through, or solid ones.
    pub glass: bool,
    /// Whether the grid shows.
    pub grid: bool,
    /// Whether a plan shown in a viewport is drawn from its vector page, the one the PDF prints,
    /// rather than from the 3D model (live-plans spec §2). Off until the screen and the PDF are
    /// shown to match.
    pub plan_pages: bool,
    /// The grid's colour chosen for each display mode.
    pub grid_colours: crate::grid::GridColours,
    /// Whether Curva looks for a newer release on GitHub when it opens.
    pub check_updates: bool,
    /// The AI Assistant's connection.
    pub assistant: crate::assistant::Connection,
    /// Undo steps kept whatever they hold, as Rhino's "Minimum undo steps".
    pub undo_min_steps: usize,
    /// Megabytes undo may hold beyond those, as Rhino's "Maximum memory used".
    pub undo_max_megabytes: usize,
    /// Whether Curva, run from an AppImage, has offered to add itself to the applications.
    pub desktop_offered: bool,
    /// The SketchUp import choices last made (issue #432).
    pub sketchup: curva_document::formats::SketchUpImport,
    /// Whether those choices are used without showing the SketchUp import dialog.
    pub sketchup_always: bool,
    /// The file template new files start with, by name.
    pub file_template: String,
    /// The one last chosen from the list `New` shows, which is marked in it the next time.
    pub last_file_template: String,
    /// The print choices last made, kept between sessions.
    pub print: PrintChoices,
    /// How large the interface is drawn, in percent: 100 to 200, as Apple's text size.
    pub interface_size: u32,
    /// Firmer edges, nearly solid panels and stronger quiet text, as Apple's Increase contrast.
    pub increased_contrast: bool,
    /// No fades, slides or pulsing glow, as Apple's Reduce motion.
    pub reduce_motion: bool,
    /// Whether resting the pointer on a button says what it does.
    pub descriptions: bool,
    /// Two fingers on a trackpad orbit and pan the views instead of zooming (#876).
    pub trackpad: bool,
    /// What each drag does to a view, tried in order and the first that fits wins: Curva's own
    /// profile is the drags it made before profiles (#489).
    pub navigation: Vec<crate::navigation::Rule>,
    /// The keys for each command, as the active profile sets them; Curva's own keys by default
    /// (#489 step 2).
    pub keys: Vec<crate::keymap::KeyRule>,
    /// The named shortcut profiles besides Curva's own, and which one is in use (#489 step 3).
    pub profiles: crate::shortcut_profile::Profiles,
    /// The commands the user has put on the command bar, for the groups they changed.
    pub bar: crate::command_bar::BarChoices,
    /// The specialization in use, as an index into `top_bar::SPECIALIZATIONS`.
    pub specialization: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            glass: true,
            grid: true,
            plan_pages: false,
            grid_colours: crate::grid::GridColours::default(),
            check_updates: true,
            assistant: crate::assistant::Connection::default(),
            undo_min_steps: curva_document::UndoLimits::default().min_steps,
            undo_max_megabytes: curva_document::UndoLimits::default().max_bytes / MEGABYTE,
            desktop_offered: false,
            sketchup: curva_document::formats::SketchUpImport::default(),
            sketchup_always: false,
            file_template: curva_document::file_templates::EMPTY.to_owned(),
            last_file_template: curva_document::file_templates::EMPTY.to_owned(),
            print: PrintChoices::default(),
            interface_size: 100,
            increased_contrast: false,
            reduce_motion: false,
            descriptions: true,
            trackpad: false,
            navigation: crate::navigation::curva_rules(),
            keys: crate::keymap::curva_keys(),
            profiles: crate::shortcut_profile::Profiles::default(),
            bar: crate::command_bar::BarChoices::default(),
            specialization: 0,
        }
    }
}

/// Bytes in a megabyte, as the undo setting counts them.
pub const MEGABYTE: usize = 1024 * 1024;

impl Settings {
    /// How much undo may keep.
    #[must_use]
    pub fn undo_limits(&self) -> curva_document::UndoLimits {
        curva_document::UndoLimits {
            min_steps: self.undo_min_steps,
            max_bytes: self.undo_max_megabytes.saturating_mul(MEGABYTE),
        }
    }

    /// Whether the light theme is wanted, given what the system uses.
    #[must_use]
    pub fn light(&self, system: Option<egui::Theme>) -> bool {
        match self.theme {
            ThemeChoice::System => system == Some(egui::Theme::Light),
            ThemeChoice::Light => true,
            ThemeChoice::Dark => false,
        }
    }

    /// The settings saved in `file`, or the standard ones. A file that exists but cannot be read is
    /// kept beside itself as `settings.damaged.json` before the standard ones are used, so no
    /// settings are lost without a trace; the flag says that this happened.
    #[must_use]
    pub fn load_reporting(file: &Path) -> (Self, bool) {
        if !file.exists() {
            return (Self::default(), false);
        }
        let parsed: Option<Self> = std::fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let Some(mut read) = parsed else {
            let kept = file.with_file_name("settings.damaged.json");
            let _ = std::fs::copy(file, kept);
            return (Self::default(), true);
        };
        // One a later Curva added is not known here.
        if read.specialization >= crate::top_bar::SPECIALIZATIONS.len() {
            read.specialization = 0;
        }
        // A named profile that is no longer there falls back to Curva's own.
        read.profiles.settle();
        (read, false)
    }

    /// Saves the settings to `file`.
    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(file, text)
    }
}

/// Where the settings are kept.
#[must_use]
pub fn file() -> Option<PathBuf> {
    Some(crate::recovery::app_folder()?.join("settings.json"))
}

/// egui's look for a theme: its greys and text, with selection and focus marked in them.
#[must_use]
pub fn visuals(theme: &Theme) -> egui::Visuals {
    let mut visuals = if theme.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = theme.panel;
    visuals.window_fill = theme.panel;
    // Letters keep their own shapes and weight, as the system draws them, rather than being
    // fitted to whole pixels and made bolder.
    visuals.text_options.font_hinting = false;
    visuals.text_options.color_transfer_function = if theme.dark {
        egui::epaint::FontColorTransferFunction::Gamma(0.85)
    } else {
        egui::epaint::FontColorTransferFunction::Off
    };
    visuals.weak_text_color = Some(theme.quiet);
    // Menus, lists and dialogs stand on their shadow alone, with no edge round them.
    visuals.window_stroke = egui::Stroke::NONE;
    visuals.extreme_bg_color = theme.control;
    visuals.faint_bg_color = theme.control;
    visuals.override_text_color = Some(theme.text);
    visuals.hyperlink_color = theme.text;
    visuals.selection.bg_fill = theme.chosen;
    visuals.selection.stroke = egui::Stroke::new(1.0, theme.text);
    visuals.text_cursor.stroke = egui::Stroke::new(2.0, theme.text);
    for (widget, fill) in [
        (&mut visuals.widgets.inactive, theme.control),
        (&mut visuals.widgets.hovered, theme.hover),
        (&mut visuals.widgets.active, theme.hover),
        (&mut visuals.widgets.open, theme.hover),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.fg_stroke.color = theme.text;
    }
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, theme.panel_edge);
    visuals.widgets.noninteractive.fg_stroke.color = theme.text;
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.bg_stroke = egui::Stroke::NONE;
        widget.expansion = 0.0;
    }
    visuals
}

/// The fonts: Inter for the interface, bundled with its licence in `licenses/fonts/`; the
/// standard monospace font stays for the command history, so typed values line up.
#[must_use]
pub fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../fonts/Inter-Regular.ttf"
        ))),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "Inter".to_owned());
    // Two heavier weights, each a family of its own: Medium for the file's name and what is
    // switched on, SemiBold for what a panel is about.
    let medium: &[u8] = include_bytes!("../fonts/Inter-Medium.ttf");
    let semibold: &[u8] = include_bytes!("../fonts/Inter-SemiBold.ttf");
    for (name, data) in [("Medium", medium), ("SemiBold", semibold)] {
        let file = format!("Inter {name}");
        let data = egui::FontData::from_static(data);
        fonts
            .font_data
            .insert(file.clone(), std::sync::Arc::new(data));
        let family = egui::FontFamily::Name(name.into());
        fonts
            .families
            .insert(family, vec![file, "Inter".to_owned()]);
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_specialization_is_kept_and_an_unknown_one_is_freeform() {
        let folder = std::env::temp_dir().join(format!("curva-kind-{}", std::process::id()));
        let file = folder.join("settings.json");
        for (chosen, read) in [(1, 1), (99, 0)] {
            let settings = Settings {
                specialization: chosen,
                ..Settings::default()
            };
            settings.save(&file).unwrap();
            assert_eq!(Settings::load_reporting(&file).0.specialization, read);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_settings_file_is_kept_and_reported_and_a_good_one_is_not() {
        let folder = std::env::temp_dir().join(format!("curva-settings-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("settings.json");
        let kept = folder.join("settings.damaged.json");
        let _ = std::fs::remove_file(&kept);

        assert_eq!(
            Settings::load_reporting(&file),
            (Settings::default(), false)
        );
        std::fs::write(&file, "{ not json").unwrap();
        let (settings, damaged) = Settings::load_reporting(&file);
        assert!(damaged);
        assert_eq!(settings, Settings::default());
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "{ not json");
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Every theme there is.
    const THEMES: &[Theme] = &[DARK, LIGHT, DARK_CONTRAST, LIGHT_CONTRAST];

    #[test]
    fn both_themes_give_every_colour_and_share_the_accent() {
        for theme in THEMES {
            let visuals = visuals(theme);
            assert_eq!(visuals.text_cursor.stroke.color, theme.text);
            assert_eq!(visuals.selection.bg_fill, theme.chosen);
            assert_eq!(visuals.override_text_color, Some(theme.text));
            // Text stands out from the panels in both.
            let lightness = |c: Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
            assert!(lightness(theme.text).abs_diff(lightness(theme.panel)) > 300);
            // The accent is for the model: nothing chosen or switched on takes it.
            for role in [theme.chosen, theme.on, theme.hover, theme.line_strong] {
                assert_ne!(role, ACCENT);
            }
        }
        assert_ne!(DARK.window, LIGHT.window);
    }

    /// `top`, see-through or not, laid over `under`, which is not.
    fn over(under: Color32, top: Color32) -> Color32 {
        let rest = 1.0 - f32::from(top.a()) / 255.0;
        let mix = |under: u8, top: u8| (f32::from(under) * rest + f32::from(top)).round() as u8;
        Color32::from_rgb(
            mix(under.r(), top.r()),
            mix(under.g(), top.g()),
            mix(under.b(), top.b()),
        )
    }

    /// The contrast of two colours as WCAG 2.2 measures it, from 1 to 21.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let part = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b())
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Words can be read wherever a panel floats: at least 4.5 against what is behind them, over
    /// white paper and over black, in every theme (`docs/specs/ui-frame.md` §3).
    #[test]
    fn words_can_be_read_on_everything_they_are_written_on() {
        assert!(contrast(TOOL_TEXT, TOOL) >= 4.5, "the tool in use");
        for theme in THEMES {
            let mut poor = Vec::new();
            let mut check = |what: &str, words: Color32, behind: Color32| {
                let found = contrast(words, behind);
                if found < 4.5 {
                    poor.push(format!("{what}: {found:.2}"));
                }
            };
            for ground in [
                theme.panel,
                over(Color32::WHITE, theme.glass),
                over(Color32::BLACK, theme.glass),
            ] {
                let field = over(ground, theme.control);
                for (name, words) in [
                    ("text", theme.text),
                    ("quiet text", theme.quiet),
                    ("an error", theme.danger),
                ] {
                    check(name, words, ground);
                    check(&format!("{name} on a field"), words, field);
                }
                check("live", theme.live, ground);
                check(
                    "text under the pointer",
                    theme.text,
                    over(ground, theme.hover),
                );
                check(
                    "text on a chosen row",
                    theme.text,
                    over(ground, theme.chosen),
                );
            }
            check("words switched on", theme.on_text, theme.on);
            assert!(poor.is_empty(), "dark: {}: {poor:?}", theme.dark);
        }
    }

    #[test]
    fn the_setting_or_the_system_chooses_the_theme() {
        let mut settings = Settings::default();
        assert!(settings.light(Some(egui::Theme::Light)));
        assert!(!settings.light(Some(egui::Theme::Dark)));
        settings.theme = ThemeChoice::Dark;
        assert!(!settings.light(Some(egui::Theme::Light)));
        settings.theme = ThemeChoice::Light;
        assert!(settings.light(None));
    }
}
