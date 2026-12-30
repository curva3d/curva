//! The past above the row being typed in: the last three lines, or as many as the command line is
//! tall enough for (owner, 22 December 2026: "it should show the last three commands used, or last
//! three lines"). A notice longer than a row wraps over the rows it needs, so none of its text is
//! cut off (#1783).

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

/// Where the past's rows fall in `lines` rows of room, `back` rows scrolled back: the first row on
/// screen, and how many rows are blank above what shows. The newest row is the last shown.
fn window(count: usize, lines: usize, back: usize) -> (usize, usize) {
    let end = count.saturating_sub(back);
    let skip = end.saturating_sub(lines);
    (skip, lines - (end - skip))
}

impl Curva {
    /// How many past rows the command line shows at its standard height just now: those there are
    /// (a notice counting for the rows it wraps over), and room for the running command's options
    /// and for a question too long for the row.
    pub(crate) fn past_lines(&self) -> usize {
        let look = &self.frames.command;
        let (count, rows, longest) = look.notices_wrapped;
        let (rows, longest) = if count == self.notices.len() {
            (rows, longest)
        } else {
            let one = usize::from(!self.notices.is_empty());
            (self.notices.len(), one)
        };
        let there = rows + self.processor.history().len();
        let options = look.option_rows as f32 * ui_kit::OPTION_ROW;
        let lines = |height: f32| (height / PAST_LINE).ceil() as usize;
        let usual = there.max(lines(options)).min(PAST_LINES).max(longest);
        // What is asked is always read whole, so the panel grows for it.
        if look.asked > 0.0 {
            usual.max(lines(options + look.asked))
        } else {
            usual
        }
    }

    /// The past lines in `area`, the newest at its bottom. A click on a command's line runs it
    /// again; one on a notice does what the notice offers. A notice wraps over the rows it needs.
    pub(super) fn past(&mut self, ui: &mut egui::Ui, area: egui::Rect) {
        let lines = (area.height() / PAST_LINE + 0.01).floor() as usize;
        if lines == 0 {
            return;
        }
        let history: Vec<HistoryLine> = self.processor.history().into_iter().cloned().collect();
        let rows: Vec<usize> = self
            .notices
            .iter()
            .map(|notice| ui_kit::notice_rows(ui, &notice.text, area.width()))
            .collect();
        let notice_total: usize = rows.iter().sum();
        let longest = rows.iter().copied().max().unwrap_or(0);
        self.frames.command.notices_wrapped = (rows.len(), notice_total, longest);
        let count = notice_total + history.len();
        let over = ui.rect_contains_pointer(area);
        let wheel = ui.input(|input| input.smooth_scroll_delta.y);
        let past = &mut self.frames.command.past;
        past.follow(if over { wheel } else { 0.0 }, count, lines);
        let back = past.back;
        let (skip, blanks) = window(count, lines, back);
        let end = count.saturating_sub(back);
        let rolled = ui_kit::rolled(ui, count);
        let top = area.max.y - (lines - blanks) as f32 * PAST_LINE + rolled;
        let place = |row: isize| {
            let corner = egui::pos2(area.min.x, top + row as f32 * PAST_LINE);
            egui::Rect::from_min_size(corner, egui::vec2(area.width(), PAST_LINE))
        };
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
        ui.set_clip_rect(area.intersect(ui.clip_rect()));
        let mut row = 0;
        for (index, &takes) in rows.iter().enumerate() {
            let start = row;
            row += takes;
            if row <= skip || start >= end {
                continue;
            }
            let top = place(start as isize - skip as isize).min;
            let bottom = place(row as isize - skip as isize).min.y;
            let rect = egui::Rect::from_min_max(top, egui::pos2(area.max.x, bottom));
            let newest = back == 0 && history.is_empty() && index + 1 == rows.len();
            self.notice_line(&ui, rect, index, newest);
        }
        let first = skip.saturating_sub(notice_total);
        let last = end.saturating_sub(notice_total).min(history.len());
        let mut again = None;
        for index in first..last {
            let line = &history[index];
            let look = PastLook {
                head: &line.head,
                text: &line.text,
                newest: index + 1 == history.len(),
                error: line.error,
                acts: line.command.is_some(),
                glow: 0.0,
            };
            let rect = place((notice_total + index) as isize - skip as isize);
            if let Some(command) = line.command {
                ui_checks::note_spot(ui.ctx(), ("past line", command), rect);
            }
            let response = ui_kit::past_line(&ui, rect, notice_total + index, look);
            if response.clicked() {
                again = line.command;
            }
        }
        if let Some(command) = again {
            self.run_from_button(command);
        }
    }

    /// One of the command line's own lines, wrapped over the rows of `rect`, glowing softly at
    /// first.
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
        if ui_kit::notice_lines(ui, rect, index, look).clicked() {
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

    #[test]
    fn the_window_holds_the_newest_rows_with_the_blank_rows_above_them() {
        assert_eq!(window(2, 3, 0), (0, 1), "two rows in three");
        assert_eq!(window(3, 3, 0), (0, 0), "exactly full");
        assert_eq!(window(7, 3, 0), (4, 0), "the last three rows");
        assert_eq!(window(7, 3, 2), (2, 0), "two rows further back");
        assert_eq!(
            window(7, 3, 6),
            (0, 2),
            "the oldest row alone, low in the bar"
        );
        assert_eq!(window(0, 3, 0), (0, 3), "nothing said yet");
    }

    #[test]
    fn a_long_notice_wraps_onto_more_than_one_row_at_the_command_line_s_width() {
        let ctx = egui::Context::default();
        let line = Translations::english().render(&Message::new("ui.settings.damaged"));
        let mut rows = 0;
        let mut cut = true;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            rows = ui_kit::notice_rows(ui, &line, 520.0);
            let job = egui::text::LayoutJob::simple(
                line.clone(),
                ui_kit::small_font(),
                egui::Color32::WHITE,
                520.0,
            );
            cut = ui.fonts_mut(|fonts| fonts.layout_job(job)).elided;
        });
        output.textures_delta.clear();
        assert!(!cut, "the notice is wrapped, never cut off");
        assert!(
            (2..=PAST_LINES).contains(&rows),
            "the damaged-settings notice takes {rows} rows in the 560-wide command line"
        );
    }
}
