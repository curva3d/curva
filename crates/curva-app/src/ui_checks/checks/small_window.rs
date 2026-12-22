//! The smallest window Curva opens in, 1280 by 680: the bars stand side by side and whole, and the
//! AI Assistant keeps its foot, scrolling what is over it.

use super::*;
use layout::Piece;

pub(super) fn small_window() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("make the window 1280 by 680", |_, ui, _| {
            let size = egui::ViewportCommand::InnerSize(egui::vec2(1280.0, 680.0));
            ui.ctx().send_viewport_cmd(size);
            Ok("asked".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Check("N1 the bars are whole and apart", |c, ui, _| {
            let window = ui.ctx().content_rect();
            let bars = [Piece::Status, Piece::Command, Piece::Aids, Piece::Corner];
            let bars: Vec<egui::Rect> = bars.iter().filter_map(|bar| c.drawn_of(*bar)).collect();
            let inside = bars.iter().all(|bar| window.contains_rect(*bar));
            let apart = bars.windows(2).all(|two| two[0].right() <= two[1].left());
            let low = window.height() < 700.0;
            verdict(
                bars.len() == 4 && inside && apart && low,
                format!("{bars:?} in {window:?}"),
            )
        }),
        Step::Click(Spot::Noted("aid", "snaps", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("small-snaps.png"),
        Step::Escape,
        Step::Do("open the assistant", |c, _, _| {
            c.open_piece(Piece::Agent);
            Ok("open".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Check("N2 its foot shows while it connects", foot_whole),
        Step::Picture("small-assistant.png"),
        Step::Do("a long conversation", |c, _, _| {
            c.settings.assistant.connected = true;
            for number in 0..40 {
                let line = format!("Line {number} of the conversation");
                let lines = &mut c.assistant.assistant_lines;
                lines.push(assistant::Line::Assistant(line));
            }
            Ok("40 lines".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Check("N3 and under a long conversation", foot_whole),
        Step::Check("N4 the view tabs stay in sight", |c, _, _| {
            let panel = c.drawn_of(Piece::Agent).ok_or("no assistant")?;
            let corner = c.drawn_of(Piece::Corner).ok_or("no corner")?;
            verdict(panel.bottom() < corner.top() - 40.0, format!("{panel:?}"))
        }),
        Step::Picture("small-conversation.png"),
    ]
}

/// The assistant's foot is inside its panel.
fn foot_whole(c: &mut Curva, ui: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let panel = c.drawn_of(Piece::Agent).ok_or("no assistant")?;
    let foot = ui_checks::spot_rect(ui.ctx(), ("assistant", "foot")).ok_or("no foot")?;
    verdict(panel.contains_rect(foot), format!("{foot:?} in {panel:?}"))
}
