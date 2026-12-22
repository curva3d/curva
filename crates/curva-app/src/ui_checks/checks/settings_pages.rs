//! Settings and Print: every page, a switch, the unit's question, the pages in a narrow panel, and
//! Print stepping through the sheets ticked.

use super::*;
use crate::layout::{Dock, Piece};
use crate::settings::SettingsTab;

fn page(name: &'static str) -> Spot {
    Spot::Noted("page", name, 0.0, 0.0)
}

fn row(name: &'static str) -> Spot {
    Spot::Noted("setting", name, 0.0, 0.0)
}

pub(super) fn settings_pages() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Do("open Settings", |c, _, _| {
            c.open_settings(SettingsTab::General);
            Ok("open".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("general.png"),
        Step::Do("the grid is on", |c, _, _| {
            c.settings.grid = true;
            Ok("on".to_owned())
        }),
        Step::Click(row("Grid"), false),
        Step::Wait(SETTLE),
        Step::Check("S1 a switch turns its setting off", |c, _, _| {
            verdict(!c.settings.grid, format!("grid {}", c.settings.grid))
        }),
        Step::Click(row("Grid"), false),
        Step::Wait(SETTLE),
        Step::Check("S2 and on again, where it was", |c, _, _| {
            verdict(c.settings.grid, format!("grid {}", c.settings.grid))
        }),
        // The last of the four units is at the right end.
        Step::Click(Spot::Noted("setting", "Units", 90.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("unit-question.png"),
        Step::Check("S3 another unit asks what to do", |c, _, _| {
            let asked = c.settings_ui.unit_asked;
            verdict(asked.is_some(), format!("asked {asked:?}"))
        }),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Check("S4 Escape leaves the unit", |c, _, _| {
            let (asked, unit) = (c.settings_ui.unit_asked, c.doc.state().unit);
            let kept = asked.is_none() && unit == curva_document::Unit::Millimetres;
            verdict(kept, format!("asked {asked:?}, unit {unit:?}"))
        }),
    ];
    for (name, picture) in [
        ("Interface", "interface.png"),
        ("Shortcuts", "shortcuts.png"),
        ("AI Assistant", "assistant.png"),
    ] {
        steps.extend([
            Step::Click(page(name), false),
            Step::Wait(SETTLE),
            Step::Picture(picture),
        ]);
    }
    steps.extend(narrow_and_print());
    steps
}

fn narrow_and_print() -> Vec<Step> {
    vec![
        Step::Click(page("About"), false),
        Step::Wait(SETTLE),
        Step::Picture("about.png"),
        Step::Check("S5 a name at the left shows its page", |c, _, _| {
            let tab = c.settings_ui.settings_tab;
            verdict(tab == SettingsTab::About, format!("{tab:?}"))
        }),
        Step::Do("dock it at the left, narrow", |c, _, _| {
            c.open_settings(SettingsTab::General);
            c.layout = c.layout.pulled(
                Piece::Settings,
                Dock::Left,
                egui::vec2(ui_kit::SIDE_WIDTH, ui_kit::SIDE_WIDTH),
            );
            Ok("docked".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("narrow.png"),
        Step::Check("S6 no control leaves a narrow panel", |c, ui, _| {
            let panel = c.drawn_of(Piece::Settings).ok_or("no Settings")?;
            let size = ui_checks::spot_rect(ui.ctx(), ("setting", "Interface size"));
            let size = size.ok_or("no Interface size")?;
            let inside = size.min.x >= panel.min.x && size.max.x <= panel.max.x;
            verdict(inside, format!("{size:.0?} in {panel:.0?}"))
        }),
        Step::Do("two sheets, and Print", |c, _, _| {
            c.layout = c.layout.without(Piece::Settings);
            let paper = curva_document::layouts::paper_size("A3").ok_or("no A3")?;
            for name in ["Plans", "Elevations"] {
                c.doc.add_layout(name.to_owned(), paper, true);
            }
            c.open_piece(Piece::Print);
            Ok("open".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Settle,
        Step::Picture("print.png"),
        Step::Click(Spot::Noted("print", "next", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("S7 the arrow shows the next sheet", |c, _, _| {
            let page = c.print_panel.shown_page();
            verdict(page == 1, format!("page {page}"))
        }),
    ]
}
