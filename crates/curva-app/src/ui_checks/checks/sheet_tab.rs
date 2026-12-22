//! The Sheet tab: a sheet brings it with its commands and leaving the sheet the tab from before;
//! and the bar without the commands' names.

use super::*;

pub(super) fn sheet_tab() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("choose Modify, then open a sheet", |c, ui, _| {
            let now = ui.input(|input| input.time);
            c.command_bar.choose_group(2, now);
            let paper = curva_document::layouts::paper_size("A3").ok_or("no A3")?;
            let sheet = c.doc.add_layout("Plans".to_owned(), paper, true);
            c.go_to_space(Some(sheet));
            Ok("open".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("sheet.png"),
        Step::Check("H1 the sheet brings its tab", |c, ui, _| {
            let detail = ui_checks::spot_rect(ui.ctx(), ("bar", "Detail"));
            let on = c.command_bar.on_sheet() && detail.is_some();
            verdict(on, format!("Detail at {detail:.0?}"))
        }),
        Step::Click(Spot::Noted("bar", "Detail", 0.0, 0.0), false),
        Step::Wait(4),
        Step::Check("H2 its button runs Detail", |c, _, _| {
            let running = c.processor.running();
            verdict(running == Some("Detail"), format!("{running:?}"))
        }),
        Step::Escape,
        Step::Wait(4),
        Step::Do("go back to the model", |c, _, _| {
            c.go_to_space(None);
            Ok("model".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Check("H3 leaving it brings Modify back", |c, _, _| {
            let (group, on) = (c.command_bar.group(), c.command_bar.on_sheet());
            verdict(group == 2 && !on, format!("tab {group}, on a sheet {on}"))
        }),
        Step::Click(Spot::Noted("dots", "ui.tab.edit", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Click(Spot::Noted("sheet", "names", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("no-names.png"),
        Step::Check("H4 the names can be hidden", |c, _, _| {
            let hidden = c.settings.bar.no_names;
            verdict(hidden, format!("hidden {hidden}"))
        }),
        Step::Do("the standard bar again", |c, _, _| {
            c.settings.bar.reset();
            Ok("reset".to_owned())
        }),
        Step::Escape,
        Step::Wait(3),
    ]
}
