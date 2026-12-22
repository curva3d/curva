//! The past above the row being typed in: the last three lines, or as many as the command line is
//! tall enough for (owner, 22 December 2026: "it should show the last three commands used, or last
//! three lines").

use super::history_rows;
use crate::notices::NoticeAction;
use crate::ui_kit::{PAST_LINE, PAST_LINES, PastLook};
use crate::*;
use curva_commands::HistoryLine;

/// How far back the past is scrolled.
#[derive(Default)]
pub(crate) struct Past {
    /// Lines gone back, and the part of a line the wheel has turned beyond them.
    back: usize,
    turned: f32,
    /// How many lines there were, to go to the newest when another comes.
    count: usize,
}

impl Past {
    /// Goes back or forth with the wheel, of `count` lines with `room` of them in sight, and to the
    /// newest when a line has come.
    fn follow(&mut self, wheel: f32, count: usize, room: usize) {
        if count != self.count {
            *self = Self {
                count,
                ..Self::default()
            };
        }
        self.turned += wheel;
        let lines = (self.turned / PAST_LINE).trunc();
        self.turned -= lines * PAST_LINE;
        let most = count.saturating_sub(room) as f32;
        self.back = (self.back as f32 + lines).clamp(0.0, most) as usize;
    }
}

impl Curva {
    /// How many past lines the command line shows at its standard height just now: those there
    /// are, and room for the running command's options and for a question too long for the row.
    pub(crate) fn past_lines(&self) -> usize {
        let there = self.notices.len() + self.processor.history().len();
        let look = &self.frames.command;
        let options = look.option_rows as f32 * ui_kit::OPTION_ROW;
        let lines = |height: f32| (height / PAST_LINE).ceil() as usize;
        let usual = there.max(lines(options)).min(PAST_LINES);
        // What is asked is always read whole, so the panel grows for it.
        if look.asked > 0.0 {
            usual.max(lines(options + look.asked))
        } else {
            usual
        }
    }

    /// The past lines in `area`, the newest at its bottom. A click on a command's line runs it
    /// again; one on a notice does what the notice offers.
    pub(super) fn past(&mut self, ui: &mut egui::Ui, area: egui::Rect) {
        let lines = (area.height() / PAST_LINE + 0.01).floor() as usize;
        if lines == 0 {
            return;
        }
        let history: Vec<HistoryLine> = self.processor.history().into_iter().cloned().collect();
        let count = self.notices.len() + history.len();
        let over = ui.rect_contains_pointer(area);
        let wheel = ui.input(|input| input.smooth_scroll_delta.y);
        let past = &mut self.frames.command.past;
        past.follow(if over { wheel } else { 0.0 }, count, lines);
        let back = past.back;
        let notices = self
            .notices
            .len()
            .saturating_sub(back.saturating_sub(history.len()));
        let until = &history[..history.len().saturating_sub(back)];
        let (blanks, skip, shown) = history_rows(until, notices, lines);
        let rolled = ui_kit::rolled(ui, count);
        let top = area.max.y - (lines - blanks) as f32 * PAST_LINE + rolled;
        let place = |row: usize| {
            let corner = egui::pos2(area.min.x, top + row as f32 * PAST_LINE);
            egui::Rect::from_min_size(corner, egui::vec2(area.width(), PAST_LINE))
        };
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
        ui.set_clip_rect(area.intersect(ui.clip_rect()));
        let newest = count - back.min(count);
        for (row, index) in (skip..notices).enumerate() {
            self.notice_line(&ui, place(row), index, back == 0 && index + 1 == newest);
        }
        let first = until.len() - shown.len();
        let mut again = None;
        for (offset, line) in shown.iter().enumerate() {
            let index = first + offset;
            let look = PastLook {
                head: &line.head,
                text: &line.text,
                newest: index + 1 == history.len(),
                error: line.error,
                acts: line.command.is_some(),
                glow: 0.0,
            };
            let rect = place(notices - skip + offset);
            if let Some(command) = line.command {
                ui_checks::note_spot(ui.ctx(), ("past line", command), rect);
            }
            let response = ui_kit::past_line(&ui, rect, notices + index, look);
            if response.clicked() {
                again = line.command;
            }
        }
        if let Some(command) = again {
            self.run_from_button(command);
        }
    }

    /// One of the command line's own lines, glowing softly at first.
    fn notice_line(&mut self, ui: &egui::Ui, rect: egui::Rect, index: usize, newest: bool) {
        let now = ui.input(|input| input.time);
        let notice = &mut self.notices[index];
        let born = *notice.born.get_or_insert(now);
        let glow = (1.0 - (now - born) as f32 / NOTICE_GLOW).clamp(0.0, 1.0);
        if glow > 0.0 {
            ui.ctx().request_repaint();
        }
        let look = PastLook {
            text: &notice.text,
            newest: newest || notice.action != NoticeAction::None,
            acts: notice.action != NoticeAction::None,
            glow,
            ..PastLook::default()
        };
        if ui_kit::past_line(ui, rect, index, look).clicked() {
            self.notice_clicked(ui.ctx(), index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_goes_back_through_the_past_and_a_new_line_returns_to_the_newest() {
        let mut past = Past::default();
        past.follow(0.0, 10, 3);
        assert_eq!(past.back, 0);
        past.follow(2.5 * PAST_LINE, 10, 3);
        assert_eq!(past.back, 2, "whole lines");
        past.follow(0.5 * PAST_LINE, 10, 3);
        assert_eq!(past.back, 3, "the rest is kept");
        past.follow(100.0 * PAST_LINE, 10, 3);
        assert_eq!(past.back, 7, "no further than the oldest");
        past.follow(0.0, 11, 3);
        assert_eq!(past.back, 0, "a new line shows");
        past.follow(-100.0 * PAST_LINE, 11, 3);
        assert_eq!(past.back, 0);
    }
}
