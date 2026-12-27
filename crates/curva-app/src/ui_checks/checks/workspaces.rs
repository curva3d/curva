//! Workspaces: another one from the list and back, saving one under a name typed in the dialog,
//! Reset, and Delete.

use super::*;
use crate::layout::{Dock, Piece};

fn list() -> Spot {
    Spot::Noted("top", "workspaces", 0.0, 0.0)
}

fn row(name: &'static str) -> Spot {
    Spot::Noted("workspace", name, 0.0, 0.0)
}

/// Properties at the right and nothing at the left, as in Modeling.
fn is_modeling(c: &Curva) -> Result<String, String> {
    let left = c.layout.on_side(Dock::Left).count();
    let side = c.drawn_of(Piece::Properties).is_some();
    verdict(
        left == 0 && side,
        format!("{left} at the left, Properties {side}"),
    )
}

pub(super) fn workspaces() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Click(list(), false),
        Step::Wait(SETTLE),
        Step::Picture("list.png"),
        Step::Click(row("1"), false),
        Step::Wait(SETTLE),
        Step::Picture("documentation.png"),
        Step::Check("W1 Documentation has the layouts at the left", |c, _, _| {
            let layouts = c.drawn_of(Piece::Layouts).ok_or("no Layouts")?;
            let left = (layouts.min.x - layout::GAP).abs() < 1.0;
            verdict(left, format!("{layouts:.0?}"))
        }),
        Step::Click(list(), false),
        Step::Wait(SETTLE),
        Step::Click(row("0"), false),
        Step::Wait(SETTLE),
        Step::Check("W2 and Modeling is as it was", |c, _, _| is_modeling(c)),
        Step::Do("fold the right side", |c, _, _| {
            c.layout = c.layout.with_folded(Dock::Right, true);
            Ok("folded".to_owned())
        }),
        Step::Click(list(), false),
        Step::Wait(SETTLE),
        Step::Click(row("save"), false),
        Step::Wait(SETTLE),
        Step::Type("Folded"),
        Step::Wait(SETTLE),
        Step::Picture("save.png"),
        Step::Enter,
        Step::Wait(SETTLE),
    ];
    steps.extend(saved_one());
    steps
}

fn saved_one() -> Vec<Step> {
    vec![
        Step::Do("unfold it", |c, _, _| {
            c.layout = c.layout.with_folded(Dock::Right, false);
            Ok("whole".to_owned())
        }),
        Step::Click(list(), false),
        Step::Wait(SETTLE),
        Step::Picture("saved-list.png"),
        Step::Click(row("reset"), false),
        Step::Wait(SETTLE),
        Step::Check("W3 Reset gives what was saved", |c, _, _| {
            let folded = c.layout.is_folded(Dock::Right);
            let typed = c.typed.is_empty();
            verdict(
                folded && typed,
                format!("folded {folded}, nothing typed {typed}"),
            )
        }),
        Step::Click(list(), false),
        Step::Wait(SETTLE),
        Step::Click(row("delete"), false),
        Step::Wait(SETTLE),
        Step::Picture("delete.png"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("W4 deleting it goes back to Modeling", |c, ui, _| {
            let gone = ui_checks::spot_rect(ui.ctx(), ("workspace", "3")).is_some();
            let kept = c.layout.on_side(Dock::Right).count();
            verdict(kept == 1 && gone, format!("{kept} at the right"))
        }),
    ]
}
