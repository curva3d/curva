//! Sides folded to icons, and the panels hidden with F12: the arrow on a title, the icons, the
//! arrow under them, a command's settings coming out of a folded side, and Show panels.

use super::*;
use crate::layout::{Dock, Piece};

fn icon(piece: &'static str) -> Spot {
    Spot::Noted("strip", piece, 0.0, 0.0)
}

pub(super) fn folding() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Hover(Spot::Noted("fold", "ui.tab.properties", 0.0, 0.0)),
        Step::Wait(SETTLE),
        Step::Click(Spot::Noted("fold", "ui.tab.properties", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("folded.png"),
        Step::Check("K1 the arrow turns the side into icons", |c, ui, _| {
            let folded = c.layout.is_folded(Dock::Right) && !c.layout.is_in_view(Piece::Properties);
            let drawn = c.drawn_of(Piece::Properties).is_some();
            let strip = ui_checks::spot_rect(ui.ctx(), ("strip", "arrow"));
            verdict(
                folded && !drawn && strip.is_some(),
                format!("arrow at {strip:.0?}"),
            )
        }),
        Step::Click(icon("ui.tab.properties"), false),
        Step::Wait(SETTLE),
        Step::Picture("opened.png"),
        Step::Check("K2 an icon opens its panel beside the strip", |c, ui, _| {
            let strip = ui_checks::spot_rect(ui.ctx(), ("strip", "arrow")).ok_or("no strip")?;
            let panel = c.drawn_of(Piece::Properties).ok_or("no panel")?;
            let beside = panel.max.x < strip.min.x && panel.max.x > strip.min.x - 24.0;
            let front = c.layout.is_in_view(Piece::Properties);
            verdict(
                beside && front,
                format!("panel {panel:.0?}, arrow {strip:.0?}"),
            )
        }),
        Step::Click(icon("ui.tab.properties"), false),
        Step::Wait(SETTLE),
        Step::Check("K3 the same icon puts it back", |c, _, _| {
            let away = !c.layout.is_in_view(Piece::Properties);
            verdict(
                away && c.drawn_of(Piece::Properties).is_none(),
                format!("away {away}"),
            )
        }),
        Step::Command("Fillet"),
        Step::Wait(SETTLE),
        Step::Check("K4 a command's settings slide out", |c, _, _| {
            let shown = c.drawn_of(Piece::Properties);
            verdict(shown.is_some(), format!("{shown:.0?}"))
        }),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Check("K5 and go back when it ends", |c, _, _| {
            let shown = c.drawn_of(Piece::Properties);
            verdict(shown.is_none(), format!("{shown:.0?}"))
        }),
        Step::Click(Spot::Noted("strip", "arrow", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("K6 the arrow brings the side back as it was", |c, _, _| {
            let shown = c.drawn_of(Piece::Properties);
            let whole = !c.layout.is_folded(Dock::Right);
            let edge = c.window_rect.max.x - layout::GAP;
            let there = shown.is_some_and(|rect| (rect.max.x - edge).abs() < 1.0);
            verdict(
                there && whole,
                format!("drawn at {shown:.0?}, whole {whole}"),
            )
        }),
    ];
    steps.extend(hidden_panels());
    steps
}

fn hidden_panels() -> Vec<Step> {
    vec![
        Step::Do("F12", |c, _, _| {
            c.toggle_panels();
            Ok("hidden".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("bare.png"),
        Step::Check("K7 only the command line and its bars stay", |c, _, _| {
            let kept = [Piece::Command, Piece::Aids, Piece::Corner];
            let kept = kept.iter().all(|piece| c.drawn_of(*piece).is_some());
            let away = [Piece::CommandTabs, Piece::Properties, Piece::Status];
            let away = away.iter().all(|piece| c.drawn_of(*piece).is_none());
            verdict(kept && away, format!("kept {kept}, away {away}"))
        }),
        Step::Click(Spot::Noted("panels", "show", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("K8 Show panels brings them back", |c, _, _| {
            let back = [Piece::CommandTabs, Piece::Properties, Piece::Status];
            let back = back.iter().all(|piece| c.drawn_of(*piece).is_some());
            verdict(back && !c.frames.bare, format!("back {back}"))
        }),
    ]
}
