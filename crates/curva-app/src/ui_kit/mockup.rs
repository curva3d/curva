//! Holds the interface to the drawing the owner approved (27 December 2026: "Make sure you follow
//! the mock up. The colours the shapes the effects etc."). The numbers here are read from the
//! drawing's own style sheet (`docs/specs/ui-frame/decisions.md` says which one), with the name of
//! its rule beside each. A change of mind goes in the drawing first, then in both places.

use super::*;
use crate::theme::{DARK, LIGHT};
use eframe::egui::Color32;

/// A colour of the drawing's style sheet: `#rrggbb`, and how solid it is.
fn css(hex: u32, solid: f32) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgba_unmultiplied(r, g, b, (solid * 255.0).round() as u8)
}

#[test]
fn the_dark_theme_is_the_drawings() {
    for (name, app, drawn) in [
        ("--vt", DARK.window, css(0x5f626c, 1.0)),
        ("--vb", DARK.window_low, css(0x454750, 1.0)),
        ("--glass", DARK.glass, css(0x3c3e46, 0.94)),
        ("--solid", DARK.panel, css(0x43454d, 1.0)),
        ("--edge", DARK.panel_edge, css(0xffffff, 0.08)),
        ("--ctl", DARK.control, css(0xffffff, 0.08)),
        ("--ctl2", DARK.hover, css(0xffffff, 0.16)),
        ("--ctl2", DARK.chosen, css(0xffffff, 0.16)),
        ("--line-strong", DARK.line_strong, css(0xffffff, 0.22)),
        ("--text", DARK.text, css(0xf2f3f5, 1.0)),
        ("--quiet", DARK.quiet, css(0xd6d8de, 1.0)),
        ("--text", DARK.on, css(0xf2f3f5, 1.0)),
        ("--inv", DARK.on_text, css(0x2f3138, 1.0)),
        ("--live", DARK.live, css(0x7ad389, 1.0)),
        // The drawing has #ffb8ae, a touch too dark to read on a field (4.36, less than 4.5).
        ("--warn", DARK.danger, css(0xffbeb4, 1.0)),
        ("--acc", crate::theme::ACCENT, css(0xe0782f, 1.0)),
    ] {
        assert_eq!(app, drawn, "{name}");
    }
}

#[test]
fn the_light_theme_is_the_drawings() {
    for (name, app, drawn) in [
        ("--vt", LIGHT.window, css(0xffffff, 1.0)),
        ("--vb", LIGHT.window_low, css(0xe4e7ec, 1.0)),
        ("--glass", LIGHT.glass, css(0xffffff, 0.9)),
        ("--solid", LIGHT.panel, css(0xffffff, 1.0)),
        ("--edge", LIGHT.panel_edge, css(0x000000, 0.06)),
        ("--ctl", LIGHT.control, css(0x000000, 0.05)),
        ("--ctl2", LIGHT.hover, css(0x000000, 0.1)),
        ("--ctl2", LIGHT.chosen, css(0x000000, 0.1)),
        ("--line-strong", LIGHT.line_strong, css(0x000000, 0.14)),
        ("--text", LIGHT.text, css(0x1c1d21, 1.0)),
        ("--quiet", LIGHT.quiet, css(0x575a64, 1.0)),
        ("--text", LIGHT.on, css(0x1c1d21, 1.0)),
        ("--inv", LIGHT.on_text, css(0xffffff, 1.0)),
        // The drawing has #1f8a3b and #c2352b, a shade too light to read on glass over a dark
        // model (3.54 and 3.92, less than 4.5).
        ("--live", LIGHT.live, css(0x1b7733, 1.0)),
        ("--warn", LIGHT.danger, css(0xaf3027, 1.0)),
    ] {
        assert_eq!(app, drawn, "{name}");
    }
}

#[test]
fn heights_gaps_and_corners_are_the_drawings() {
    for (name, app, drawn) in [
        (".cmdbar height", COMMAND_TABS_HEIGHT, 64.0),
        (".cmdbar radius", f32::from(COMMAND_BAR_RADIUS), 22.0),
        (".cmdbar padding", COMMAND_PAD, 6.0),
        (".lb width", BAR_BUTTON, 40.0),
        (".lb height", BAR_BUTTON_HEIGHT, 34.0),
        (".lb radius", f32::from(COMMAND_RADIUS), 9.0),
        (".lb font", CAPTION_FONT, 11.0),
        (".ib width", BARE_BUTTON, 28.0),
        (".card radius", f32::from(PANEL_RADIUS), 18.0),
        (".aids height", BAR_HEIGHT, 42.0),
        (".aids radius", f32::from(BAR_RADIUS), 21.0),
        (".aids bottom", GAP, 14.0),
        (".aid height", ROW, 26.0),
        (".aid padding", AID_PAD, 7.0),
        (".navbar padding", NAVIGATION_PAD, 4.0),
        (".navbar gap", TIGHT_GAP, 2.0),
        (".disp height", CORNER_BUTTON, 30.0),
        (".disp padding", CORNER_BUTTON_PAD, 12.0),
        (".menu radius", f32::from(MENU_RADIUS), 16.0),
        (".menu padding", f32::from(MENU_PAD), 6.0),
        (".cline width", COMMAND_WIDTH, 560.0),
        (".tk height", TICK_ROW, 28.0),
        (".pap radius", f32::from(PAGE_RADIUS), 4.0),
        (".dialog padding", f32::from(DIALOG_PAD), 18.0),
        (".btn height", DIALOG_BUTTON, 28.0),
        (".btn padding", DIALOG_BUTTON_PAD, 16.0),
    ] {
        assert_eq!(app, drawn, "{name}");
    }
}

/// How far down, how far around and how strong.
#[test]
fn shadows_are_the_drawings() {
    use super::containers::*;
    assert_eq!(PANEL_SHADOW, (6, 22, 0.14), ".glass");
    assert_eq!(LIFTED_SHADOW, (18, 44, 0.34), ".card.up");
    assert_eq!(COMMAND_SHADOW, (8, 24, 0.3), ".cline");
    assert_eq!(MENU_SHADOW, (16, 40, 0.25), ".menu");
    assert_eq!(DIALOG_SHADOW, (16, 44, 0.25), ".dialog");
    assert_eq!(PAGE_SHADOW, (4, 18, 0.25), ".pap");
}
