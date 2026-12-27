//! The command line's checks: its three lines, folding, its full height, running a line again, and
//! cancel and done; and that nothing moves when a drawing aid is switched.

use super::*;
use crate::ui_kit::{BAR_HEIGHT, COMMAND_HEIGHT};

const LINE: Spot = Spot::Noted("past line", "Line", 0.0, 0.0);
const FOLD: Spot = Spot::Noted("command line", "fold", 0.0, 0.0);

/// A line drawn, run again from the past, answered with done and left with cancel; the panel
/// folded, back, and at its full height.
pub(super) fn command_line() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Command("Line"),
        Step::Command("0,0"),
        Step::Wait(SETTLE),
        Step::Picture("answers.png"),
        Step::Check("L1 the answer given shows while the command runs", answered),
        Step::Command("4,0"),
        Step::Command("ZoomExtents"),
        Step::Command("ZoomExtents"),
        Step::Wait(SETTLE),
        Step::Check("L2 three past lines, and no taller", three_lines),
        Step::Click(LINE, false),
        Step::Wait(4),
        Step::Check("L3 a click on a past line runs it again", line_runs),
        Step::Type("1,1"),
        Step::Click(Spot::Noted("command line", "done", 0.0, 0.0), false),
        Step::Wait(4),
        Step::Check("L4 done gives the answer typed, as Enter does", answered),
        Step::Click(Spot::Noted("command line", "cancel", 0.0, 0.0), false),
        Step::Wait(4),
        Step::Check("L5 cancel leaves the command, as Escape does", idle),
        Step::Click(FOLD, false),
        Step::Wait(SETTLE),
        Step::Check("L6 folded to the one row", |c, _, _| height(c, BAR_HEIGHT)),
        Step::Picture("folded.png"),
        Step::Click(FOLD, false),
        Step::Wait(SETTLE),
        Step::Check("L7 and back", three_lines),
        Step::Do("press F2", press_f2),
        Step::Wait(SETTLE),
        Step::Check(
            "L8 F2 gives the full height, clear of the other panels",
            tall,
        ),
        Step::Picture("tall.png"),
        Step::Do("press F2", press_f2),
        Step::Wait(SETTLE),
        Step::Check("L9 F2 again gives three lines", three_lines),
    ];
    steps.extend(aids());
    steps
}

/// The object snaps opened from their chip, and the bar's place before and after.
fn aids() -> Vec<Step> {
    vec![
        Step::Do("note the bars", |c, _, run| {
            run.numbers = bars(c)?;
            Ok(format!("{:?}", run.numbers))
        }),
        Step::Do("turn every aid over", |c, _, _| {
            for on in [
                &mut c.ortho,
                &mut c.grid_snap,
                &mut c.gumball_on,
                &mut c.planar,
                &mut c.snaps.on,
            ] {
                *on = !*on;
            }
            Ok("turned over".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Check("L10 nothing moves when an aid is switched", |c, _, run| {
            let now = bars(c)?;
            verdict(
                now == run.numbers,
                format!("{:?} then {now:?}", run.numbers),
            )
        }),
        Step::Click(Spot::Noted("aid", "snaps", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("snaps.png"),
        Step::Escape,
        Step::Click(Spot::Noted("status", "layer", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("layers.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

fn press_f2(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let _ = c;
    run.key(egui::Key::F2);
    Ok("F2".to_owned())
}

/// The left and right edges of the bars at the bottom's two ends.
fn bars(c: &Curva) -> Result<Vec<f64>, String> {
    let mut edges = Vec::new();
    for piece in [layout::Piece::Status, layout::Piece::Aids] {
        let rect = c
            .drawn_of(piece)
            .ok_or_else(|| format!("{piece:?} is not drawn"))?;
        edges.extend([f64::from(rect.min.x), f64::from(rect.max.x)]);
    }
    Ok(edges)
}

fn drawn(c: &Curva) -> Result<egui::Rect, String> {
    c.drawn_of(layout::Piece::Command)
        .ok_or_else(|| "the command line is not drawn".to_owned())
}

fn height(c: &Curva, wanted: f32) -> Result<String, String> {
    let height = drawn(c)?.height();
    verdict(
        (height - wanted).abs() < 1.0,
        format!("{height} tall, wanted {wanted}"),
    )
}

fn three_lines(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    height(c, COMMAND_HEIGHT)
}

fn tall(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let rect = drawn(c)?;
    let others = [
        layout::Piece::CommandTabs,
        layout::Piece::Layers,
        layout::Piece::Status,
        layout::Piece::Aids,
    ];
    let over = others
        .iter()
        .find(|piece| c.drawn_of(**piece).is_some_and(|r| r.intersects(rect)));
    // Up to the room of the open views' tabs under the command bar.
    let bar = c
        .drawn_of(layout::Piece::CommandTabs)
        .ok_or("no command bar")?;
    let top = bar.max.y + layout::GAP + layout::VIEW_TABS_HEIGHT + layout::VIEW_TABS_GAP;
    verdict(
        (rect.min.y - top).abs() < 1.0 && over.is_none(),
        format!("{rect:?}, over {over:?}"),
    )
}

fn answered(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let history = c.processor.history();
    let last = history.last().map(|line| (*line).clone());
    verdict(
        c.processor.running() == Some("Line")
            && last.as_ref().is_some_and(|line| line.command.is_none()),
        format!("running {:?}, last line {last:?}", c.processor.running()),
    )
}

fn line_runs(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let running = c.processor.running();
    verdict(running == Some("Line"), format!("running {running:?}"))
}

fn idle(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let running = c.processor.running();
    verdict(running.is_none(), format!("running {running:?}"))
}
