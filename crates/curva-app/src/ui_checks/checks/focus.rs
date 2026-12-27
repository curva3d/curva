//! The Focus view: only the model, commands working as everywhere, Escape that never leaves, and
//! everything back afterwards.

use super::*;
use crate::layout::Piece;

/// Longer than the 2.6 seconds the command line says what was done, at 60 frames a second.
const TOLD: u32 = 200;

/// Few enough frames that what shows for two seconds still does, however slowly they come.
const SOON: u32 = 10;

fn bar(ctx: &egui::Context) -> Option<egui::Rect> {
    ui_checks::spot_rect(ctx, ("focus", "bar"))
}

/// The command line while it is in sight.
fn line(c: &Curva) -> Option<egui::Rect> {
    c.drawn_of(Piece::Command)
        .filter(|rect| rect.max.y <= c.window_rect.max.y)
}

fn forget_bar(ctx: &egui::Context) {
    ui_checks::note_spot(ctx, ("focus", "bar"), egui::Rect::NOTHING);
}

pub(super) fn focus() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Command("Line"),
        Step::Type("0,500,0"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Type("1000,500,0"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Do("select an object", |c, _, checks| {
            let object = c.doc.state().objects.first().ok_or("no object")?.id;
            c.doc.select(&[object]);
            checks.ids = c.doc.selection();
            checks.count = c.doc.state().objects.len();
            Ok(format!("selected {:?}", checks.ids))
        }),
        Step::Wait(SETTLE),
        Step::Do("open the view from above", |c, _, _| {
            c.open_view(crate::open_views::Wanted::View(StandardView::Top));
            Ok("open".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Click(Spot::Noted("corner", "ui.focus", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        wake(),
        Step::Wait(SOON),
        Step::Picture("focus.png"),
        Step::Check("F1 only the model and the small bar", |c, ui, _| {
            let shown = [
                Piece::CommandTabs,
                Piece::Properties,
                Piece::Aids,
                Piece::Corner,
            ];
            let away = shown.iter().all(|piece| c.drawn_of(*piece).is_none());
            let bar = bar(ui.ctx()).ok_or("no small bar")?;
            let clear = c.doc.selection().is_empty() && !c.shows_grid() && line(c).is_none();
            verdict(
                away && clear,
                format!("away {away}, clear {clear}, bar {bar:.0?}"),
            )
        }),
        wake(),
        Step::Wait(SOON),
        Step::Click(
            Spot::Noted("focus", "ui.open_views.previous", 0.0, 0.0),
            false,
        ),
        Step::Wait(SETTLE),
        Step::Check("F1b the arrow goes to the view before", |c, _, _| {
            let titles = c.tab_titles();
            let first = titles
                .first()
                .is_some_and(|(id, ..)| *id == c.open_views.showing());
            verdict(
                titles.len() == 2 && first,
                format!("first of {}", titles.len()),
            )
        }),
    ];
    steps.extend(line_drawn());
    steps.extend(undone_and_left());
    steps
}

fn line_drawn() -> Vec<Step> {
    vec![
        Step::Command("Line"),
        Step::Wait(SETTLE),
        Step::Picture("command.png"),
        Step::Check("F2 the command line takes the bar's place", |c, _, _| {
            verdict(line(c).is_some(), format!("{:.0?}", line(c)))
        }),
        Step::Type("0,0,0"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Type("1000,0,0"),
        Step::Enter,
        Step::Wait(SOON),
        Step::Check(
            "F3 the line is drawn, and what was done is said",
            |c, _, checks| {
                let made = c.doc.state().objects.len() == checks.count + 1;
                verdict(
                    made && line(c).is_some(),
                    format!("made {made}, {:.0?}", line(c)),
                )
            },
        ),
        Step::Wait(TOLD),
        Step::Check("F4 then the command line goes again", |c, _, _| {
            verdict(line(c).is_none(), format!("{:.0?}", line(c)))
        }),
    ]
}

/// Shows the small bar, as a move of the pointer does.
fn wake() -> Step {
    Step::Do("move the pointer", |c, _, _| {
        c.wake_focus();
        Ok("awake".to_owned())
    })
}

fn undone_and_left() -> Vec<Step> {
    vec![
        Step::Command("Undo"),
        Step::Wait(TOLD),
        Step::Check("F5 undone without leaving", |c, _, checks| {
            let gone = c.doc.state().objects.len() == checks.count;
            verdict(gone && c.is_focused(), format!("undone {gone}"))
        }),
        Step::Do("forget the bar", |_, ui, _| {
            forget_bar(ui.ctx());
            Ok("forgotten".to_owned())
        }),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Check(
            "F6 Escape shows the small bar and never leaves",
            |c, ui, _| {
                let bar = bar(ui.ctx()).filter(|rect| rect.is_positive());
                verdict(bar.is_some() && c.is_focused(), format!("bar {bar:.0?}"))
            },
        ),
        Step::Do("F2 for the history", |c, _, _| {
            c.focus_history(None);
            Ok("open".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("history.png"),
        Step::Check("F7 the history is half the window tall", |c, _, _| {
            let tall = line(c).is_some_and(|rect| rect.height() >= c.window_rect.height() * 0.45);
            verdict(tall, format!("{:.0?}", line(c)))
        }),
        Step::Do("close it and wake the bar", |c, _, _| {
            c.focus_history(None);
            c.wake_focus();
            Ok("closed".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Click(Spot::Noted("focus", "done", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("left.png"),
        Step::Check("F8 Done brings everything back", |c, _, checks| {
            let shown = [
                Piece::CommandTabs,
                Piece::Properties,
                Piece::Aids,
                Piece::Corner,
            ];
            let back = shown.iter().all(|piece| c.drawn_of(*piece).is_some());
            let grid = c.shows_grid() == c.settings.grid;
            verdict(
                back && grid && !c.is_focused(),
                format!("back {back}, grid {grid}, selected {:?}", checks.ids),
            )
        }),
        Step::Check("F9 and the selection", |c, _, checks| {
            let same = c.doc.selection() == checks.ids;
            verdict(same, format!("{:?}", c.doc.selection()))
        }),
        Step::Do("in again, then ask for a panel", |c, _, _| {
            c.ask_focus(true);
            Ok("in".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Do("open Layers", |c, _, _| {
            c.open_piece(Piece::Layers);
            Ok("asked".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Check("F10 a panel asked for leaves the view", |c, _, _| {
            let shown = c.drawn_of(Piece::Layers);
            verdict(shown.is_some() && !c.is_focused(), format!("{shown:.0?}"))
        }),
    ]
}
