//! The UI kit: the one library every part of Curva's interface is drawn with (owner, 22 November
//! 2026: "I don't want custom code on the UI, all of it needs to be a library that is utilized").
//! Panels say what they show (a section, a chip, a dropdown, tabs) and the kit decides how it
//! looks, so changing the kit changes the whole interface, and a new panel or specialization
//! looks like the rest without trying. A test (`panel_code_uses_the_ui_kit`) fails the build if
//! code outside the kit paints, picks fonts or colours, or sizes spacing itself.
//!
//! It draws what the owner's mockup shows (27 December 2026: "make sure you follow the mock up"),
//! with its numbers: `mockup.rs` holds the kit to them.
//!
//! The rules:
//! - Inside every panel, [`PAD`] on all four sides.
//! - [`ROW_GAP`] between rows, [`ITEM_GAP`] between things in a row, [`CHIP_GAP`] between chips.
//! - Buttons, fields and chips are [`ROW`] tall, with [`CONTROL_RADIUS`] corners; chips are round
//!   at their ends.
//! - An inner corner's radius is the outer one's less the gap between them ([`inside`]).
//! - Panels have no edge, no light along them and no blur behind: a ground, a soft shadow and
//!   round corners. Menus, dialogs and descriptions neither.
//! - Text comes in four sizes only: [`TITLE_FONT`], [`BODY_FONT`], [`SMALL_FONT`] and
//!   [`CAPTION_FONT`].
//! - Colours come from the theme by role ([`colours`]), never picked by hand.
//! - Anything chosen is marked one way: a neutral wash, its words in the text colour
//!   ([`chosen_shape`]). Anything switched on is filled in the text colour ([`on_shape`]).
//! - The accent is for what is selected in the model and the tool in use, and nothing else (owner,
//!   22 December 2026).
//! - Anything with a name that turns on and off is a [`toggle`] chip; a bare tick in a table
//!   cell, with no name beside it, stays a tick box.
//! - Icons are centred on their ink, across and down (`icons::paint` does this).

use eframe::egui;

mod bar;
pub(crate) mod colours;
mod command;
mod command_line;
mod containers;
mod controls;
mod describe;
mod dialog;
mod fields;
mod focus_bar;
mod form;
pub(crate) mod glow;
mod menus;
#[cfg(test)]
mod mockup;
mod motion;
pub(crate) mod overhead_lines;
mod panel_parts;
mod pill;
mod settings_page;
mod shapes;
mod side_strip;
mod sizes;
mod soft_shadow;
mod start_card;
mod suggestions;
mod table;
mod text;
mod tree;
mod view_heads;
mod view_tabs;
mod wide_table;

pub(crate) use bar::*;
pub(crate) use command::*;
pub(crate) use command_line::*;
pub(crate) use containers::*;
pub(crate) use controls::*;
pub(crate) use describe::*;
pub(crate) use dialog::*;
pub(crate) use fields::*;
pub(crate) use focus_bar::*;
pub(crate) use form::*;
pub(crate) use menus::*;
pub(crate) use motion::*;
pub(crate) use panel_parts::*;
pub(crate) use pill::*;
pub(crate) use settings_page::*;
pub(crate) use shapes::*;
pub(crate) use side_strip::*;
pub(crate) use sizes::*;
pub(crate) use soft_shadow::SoftShadows;
pub(crate) use start_card::*;
pub(crate) use suggestions::*;
pub(crate) use table::*;
pub(crate) use text::*;
pub(crate) use tree::*;
pub(crate) use view_heads::*;
pub(crate) use view_tabs::*;
pub(crate) use wide_table::*;

/// Sets egui's own widgets to the kit's text sizes, spacing, row height and corners, so a stock
/// button, field or slider matches the kit's own controls. Run after the theme's colours.
pub(crate) fn apply(style: &mut egui::Style) {
    use egui::{FontFamily, FontId, TextStyle};
    for (text_style, size, family) in [
        (TextStyle::Body, BODY_FONT, FontFamily::Proportional),
        (TextStyle::Button, BODY_FONT, FontFamily::Proportional),
        (TextStyle::Small, SMALL_FONT, FontFamily::Proportional),
        (TextStyle::Heading, HEADING_FONT, FontFamily::Proportional),
        (TextStyle::Monospace, MONO_FONT, FontFamily::Monospace),
    ] {
        style
            .text_styles
            .insert(text_style, FontId::new(size, family));
    }
    let spacing = &mut style.spacing;
    spacing.item_spacing = egui::vec2(ITEM_GAP, ROW_GAP);
    spacing.interact_size.y = ROW;
    spacing.button_padding = egui::vec2(CONTROL_PAD, 2.0);
    // Chosen things in egui's own widgets (items in a dropdown, selected text) take the kit's
    // wash.
    style.visuals.selection.bg_fill = colours::chosen_fill();
    // egui also draws a focused field's outline with this one.
    style.visuals.selection.stroke = egui::Stroke::new(MARK, colours::text());
    let widgets = &mut style.visuals.widgets;
    for widget in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        widget.corner_radius = CONTROL_RADIUS.into();
    }
    // Menus and lists that open: their rows' corners run beside their own.
    style.visuals.menu_corner_radius = MENU_RADIUS.into();
    style.spacing.menu_margin = egui::Margin::same(MENU_PAD);
    style.visuals.popup_shadow = menu_shadow();
    style.visuals.window_shadow = menu_shadow();
}

/// Puts the theme in use on every part of the interface: its colours, then the kit's sizes.
pub(crate) fn apply_theme(ctx: &egui::Context) {
    ctx.set_visuals(crate::theme::visuals(crate::theme::current()));
    ctx.all_styles_mut(apply);
}

/// Runs `add` with `gap` between things side by side, the kit's gap again after.
pub(crate) fn with_gap<R>(ui: &mut egui::Ui, gap: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let before = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = gap;
    let out = add(ui);
    ui.spacing_mut().item_spacing.x = before;
    out
}

/// Rows that stand directly on each other.
pub(crate) fn rows_together(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = 0.0;
}

/// Parts of a row that say themselves how far apart they are.
pub(crate) fn parts_together(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.x = 0.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kit_sets_egui_to_its_spacing_and_corners() {
        let mut style = egui::Style::default();
        apply(&mut style);
        assert_eq!(style.spacing.item_spacing, egui::vec2(ITEM_GAP, ROW_GAP));
        assert_eq!(style.spacing.interact_size.y, ROW);
        assert_eq!(
            style.visuals.widgets.inactive.corner_radius,
            CONTROL_RADIUS.into()
        );
        assert_eq!(style.text_styles[&egui::TextStyle::Body].size, BODY_FONT);
    }

    /// The owner's rule (22 December 2026: "neat" corners): an inner corner runs beside the outer
    /// one, so its radius is the outer one's less the gap.
    #[test]
    fn inner_corners_run_beside_the_outer_ones() {
        let beside = [
            ("controls in a panel", CONTROL_RADIUS, PANEL_RADIUS, PAD),
            (
                "parts of a segmented control",
                SEGMENT_RADIUS,
                CONTROL_RADIUS,
                SEGMENT_INSET,
            ),
            ("buttons in the top bar", CHIP_RADIUS, TOP_RADIUS, TOP_PAD),
            ("chips in the bars below", CHIP_RADIUS, BAR_RADIUS, PAD),
            (
                "rows in a menu",
                CONTROL_RADIUS,
                MENU_RADIUS,
                f32::from(MENU_PAD),
            ),
        ];
        for (what, inner, outer, gap) in beside {
            assert_eq!(f32::from(inner), f32::from(outer) - gap, "{what}");
        }
        assert_eq!(
            f32::from(CHIP_RADIUS),
            ROW / 2.0,
            "chips are round at their ends"
        );
        let mut style = egui::Style::default();
        apply(&mut style);
        assert_eq!(style.visuals.menu_corner_radius, MENU_RADIUS.into());
        assert_eq!(style.spacing.menu_margin, egui::Margin::same(MENU_PAD));
    }

    /// What only the kit may do: paint, pick fonts, colours, corners and frames, set spacing,
    /// or build windows, scroll areas, dropdowns and tabs of its own.
    const KIT_ONLY: [&str; 29] = [
        "radio_value(",
        "selectable_value(",
        "Button::selectable",
        "egui::Window::",
        "Checkbox::",
        ".painter()",
        "painter_at(",
        "layer_painter(",
        "RichText::",
        "FontId::",
        "Color32::",
        "gamma_multiply",
        "egui::Shape::",
        "epaint::",
        "egui::Frame::",
        "ScrollArea::",
        "ComboBox::",
        "ui.heading(",
        "selectable_label(",
        "spacing_mut()",
        "theme::current()",
        "theme::ACCENT",
        "CornerRadius",
        "Stroke::new(",
        "rect_filled(",
        ".checkbox(",
        "style_mut()",
        "on_hover_text(",
        "on_hover_ui(",
    ];

    /// The files that may: the kit, the icon library, the theme, and what is drawn in the 3D
    /// view rather than on a panel (the gumball, control points, the selection window, dots, the grid,
    /// the view styles' backgrounds,
    /// picked parts, the viewports, the sheets of a layout and the printed page's preview).
    fn may_paint(path: &str) -> bool {
        path.starts_with("ui_kit/")
            || path.starts_with("icons")
            || [
                "theme.rs",
                "gumball.rs",
                "grips.rs",
                "mouse.rs",
                "dots.rs",
                "part_picking.rs",
                "viewports.rs",
                "sheets.rs",
                "grid.rs",
                "styles.rs",
                "panels/print_preview.rs",
            ]
            .contains(&path)
    }

    /// Every source file under `dir`, with its path from `src`.
    fn sources(src: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(src, &path, out);
            // The numbers of the approved drawing, which are test code.
            } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("mockup.rs") {
                let name = path
                    .strip_prefix(src)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((name, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }

    /// The lines of `text` that are not test code, with their numbers from 1. A `#[cfg(test)]` at
    /// the left edge takes out the one item under it, not the rest of the file: a helper only the
    /// tests use can stand in the middle, with Curva's own code after it.
    fn without_tests(text: &str) -> Vec<(usize, &str)> {
        let mut lines = text.lines().enumerate();
        let mut kept = Vec::new();
        while let Some((index, line)) = lines.next() {
            if !line.starts_with("#[cfg(test)]") {
                kept.push((index + 1, line));
                continue;
            }
            // The item's first line, after any other attributes and comments.
            let first = lines.find(|(_, l)| !l.starts_with('#') && !l.starts_with("//"));
            let whole = first.is_none_or(|(_, l)| l.ends_with(';') || l.ends_with('}'));
            if !whole {
                // As rustfmt lays it out, the item ends at the next line that closes at the edge.
                lines.find(|(_, l)| l.starts_with('}') || *l == "];" || *l == ");");
            }
        }
        kept
    }

    #[test]
    fn only_test_code_is_left_out_of_the_kit_check() {
        let text = "a\n#[cfg(test)]\nuse b;\nc\n#[cfg(test)]\n#[allow(x)]\nfn d(\n    e: f,\n) {\n\
                    \x20   g\n}\nh\n#[cfg(test)]\nmod tests {\n    i\n}\n";
        assert_eq!(without_tests(text), [(1, "a"), (4, "c"), (12, "h")]);
    }

    /// The owner's rule (22 November 2026): no custom code on the UI; every panel uses the kit.
    /// Test code is not counted.
    #[test]
    fn panel_code_uses_the_ui_kit() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&src, &src, &mut files);
        let mut found = Vec::new();
        for (path, text) in files.iter().filter(|(path, _)| !may_paint(path)) {
            for (number, line) in without_tests(text) {
                let line = line.split("//").next().unwrap_or(line);
                for pattern in KIT_ONLY.iter().filter(|p| line.contains(*p)) {
                    found.push(format!("{path}:{number}: {pattern}"));
                }
            }
        }
        assert!(
            found.is_empty(),
            "drawn without the UI kit:\n{}",
            found.join("\n")
        );
    }

    /// Files whose numbers are not the interface's own: drawings (icons, the glow), what is drawn
    /// in the 3D view or on paper, the pictures and checks Curva makes of itself, and the agent's
    /// pictures of a model.
    fn may_have_sizes(path: &str) -> bool {
        path != "styles.rs" && may_paint(path) && !path.starts_with("ui_kit/")
            || [
                "ui_kit/sizes.rs",
                "ui_kit/motion.rs",
                "ui_kit/glow.rs",
                "ui_kit/soft_shadow.rs",
                "sheets_png.rs",
                "agent.rs",
                "ui_pictures.rs",
                "ui_checks.rs",
                "benchmark.rs",
                "screen_lines.rs",
            ]
            .contains(&path)
            || path.starts_with("ui_checks/")
    }

    /// Whether `line` names a size (`const PAD: f32 = 8.0;`) or writes one or a time where it is
    /// used (`add_space(8.0)`).
    fn writes_a_size(line: &str) -> bool {
        let digit = |text: &str| text.starts_with(|c: char| c.is_ascii_digit());
        let named = line.split_once("const ").is_some_and(|(_, rest)| {
            rest.split_once(": ").is_some_and(|(_, rest)| {
                let sized = ["f32", "u8", "Vec2", "egui::Vec2", "[f32"];
                sized.iter().any(|kind| rest.starts_with(kind))
                    && rest
                        .split_once(" = ")
                        .is_some_and(|(_, value)| value.split([' ', '(', '[', '-']).any(digit))
            })
        });
        named
            || [
                "add_space(",
                "desired_width(",
                "set_width(",
                "set_min_width(",
                "Duration::from_millis(",
            ]
            .iter()
            .any(|call| line.split(call).skip(1).any(digit))
    }

    #[test]
    fn a_size_written_by_hand_is_found() {
        for line in [
            "const GAP: f32 = 24.0;",
            "    pub(crate) const CELL: egui::Vec2 = egui::vec2(58.0, 46.0);",
            "ui.add_space(8.0);",
            "from_now(std::time::Duration::from_millis(100));",
        ] {
            assert!(writes_a_size(line), "{line}");
        }
        for line in [
            "const PANEL_MARGIN: f32 = ui_kit::PAD;",
            "const DOWN: egui::Vec2 = egui::Vec2::DOWN;",
            "const MOST_VIEWS_KEPT: usize = 50;",
            "ui.add_space(ui_kit::ROW_GAP);",
        ] {
            assert!(!writes_a_size(line), "{line}");
        }
    }

    /// The owner's rule (22 December 2026: "modular and easy to edit and adjust"): a change of
    /// mind about a size or a time is one edit, in `sizes.rs` or `motion.rs`.
    #[test]
    fn sizes_and_times_are_written_once() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&src, &src, &mut files);
        let mut found = Vec::new();
        for (path, text) in files.iter().filter(|(path, _)| !may_have_sizes(path)) {
            for (number, line) in without_tests(text) {
                let line = line.split("//").next().unwrap_or(line);
                if writes_a_size(line) {
                    found.push(format!("{path}:{number}: {}", line.trim()));
                }
            }
        }
        assert!(
            found.is_empty(),
            "sizes go in ui_kit/sizes.rs and times in ui_kit/motion.rs:\n{}",
            found.join("\n")
        );
    }

    /// Every colour picked by hand is in the theme, by what it is for, also those of the 3D view
    /// and the icons: a change of mind about one is one edit there. The kit's own washes and
    /// shadows are worked out from the theme in `colours.rs` and the kit's drawings.
    #[test]
    fn colours_are_picked_in_the_theme() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&src, &src, &mut files);
        let mut found = Vec::new();
        for (path, text) in &files {
            if path == "theme.rs" || path.starts_with("ui_kit/") || path.starts_with("ui_checks") {
                continue;
            }
            for (number, line) in without_tests(text) {
                let line = line.split("//").next().unwrap_or(line);
                let picked = line.split("Color32::from_").skip(1).any(|rest| {
                    rest.split_once('(')
                        .is_some_and(|(_, value)| value.starts_with(|c: char| c.is_ascii_digit()))
                });
                if picked {
                    found.push(format!("{path}:{number}: {}", line.trim()));
                }
            }
        }
        assert!(
            found.is_empty(),
            "colours go in theme.rs, by what they are for:\n{}",
            found.join("\n")
        );
    }

    /// Orange is for what is selected in the model and the tool in use, with what the tool shows in
    /// the 3D view (owner, 22 December 2026). These are the files that may use it; a new one is a
    /// decision, not a detail.
    #[test]
    fn the_accent_is_kept_for_the_model_and_the_tool_in_use() {
        const MAY: &[&str] = &["theme.rs", "gumball.rs", "mouse.rs"];
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&src, &src, &mut files);
        let mut found = Vec::new();
        for (path, text) in files
            .iter()
            .filter(|(path, _)| !MAY.contains(&path.as_str()))
        {
            for (number, line) in without_tests(text) {
                let line = line.split("//").next().unwrap_or(line);
                if line.contains("theme::ACCENT") {
                    found.push(format!("{path}:{number}: {}", line.trim()));
                }
            }
        }
        assert!(
            found.is_empty(),
            "orange outside its two uses:\n{}",
            found.join("\n")
        );
    }
}
