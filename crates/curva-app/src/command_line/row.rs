//! The one row being typed in: the running command, what it asks, the options as buttons, then
//! cancel and done. A command's options go in the row when they fit beside the typing, and in rows
//! of their own above it when they do not, so they never crowd what is typed (#515).

use super::{COMMAND_KEYS, past, typed_lines};
use crate::ui_kit::{
    CONTROL_PAD, ITEM_GAP, OPTION_HEIGHT, OPTION_ROW, PAST_GAP, PAST_LINE, ROW, TYPING_ROOM,
};
use crate::*;

/// The command line's own state on screen.
#[derive(Default)]
pub(crate) struct CommandLook {
    pub(crate) past: past::Past,
    /// How many rows of their own the options took when last drawn.
    pub(crate) option_rows: usize,
    /// How tall a question too long for the row was when last drawn above it, or 0.
    pub(crate) asked: f32,
    /// The notices as last wrapped: how many there were, the rows they took together, and the
    /// most any one took; a notice longer than a row wraps over the rows it needs (#1783).
    pub(crate) notices_wrapped: (usize, usize, usize),
}

/// What was done in the row this frame.
#[derive(Default)]
struct Done {
    changed: bool,
    /// The suggested command clicked.
    matched: Option<&'static str>,
    option: Option<&'static str>,
    submit: bool,
    cancel: bool,
    fold: bool,
    /// What is asked, when it stands in the box typed into.
    asks: Option<String>,
}

/// Where the parts of the row go once its words are drawn: the options, in the row or above it,
/// and the box typed into.
struct Parts {
    /// The row's end, before its buttons.
    end: f32,
    /// Where the typing starts.
    typing: f32,
    /// Where the options in the row start, or `None` when they are above it.
    options: Option<f32>,
}

/// The parts of a row whose words end at `typing` and whose buttons start at `end`, for options
/// `along` wide side by side. `alone` when the row is all there is, so they cannot go above it.
fn parts(typing: f32, end: f32, along: f32, alone: bool) -> Parts {
    let beside = end - along - ITEM_GAP;
    let options = if along <= 0.0 {
        None
    } else if beside - typing >= TYPING_ROOM {
        Some(beside + ITEM_GAP)
    } else if alone {
        // Half the room each; the options scroll in theirs.
        Some((typing + TYPING_ROOM).max((typing + end) / 2.0))
    } else {
        None
    };
    Parts {
        end,
        typing,
        options,
    }
}

impl Curva {
    /// The command line: the past, the options that need rows of their own, and the row typed in
    /// along its bottom.
    pub(crate) fn command_piece(&mut self, ui: &mut egui::Ui) {
        self.notice_news(ui.ctx());
        let bar = ui.available_rect_before_wrap();
        let row = egui::Rect::from_min_max(egui::pos2(bar.min.x, bar.max.y - ROW), bar.max);
        let above = egui::Rect::from_min_max(bar.min, egui::pos2(bar.max.x, row.min.y - PAST_GAP));
        let alone = above.height() < PAST_LINE;
        // These keys must be taken before the text box, which would otherwise act on them.
        let filled = self.completion_keys(ui);
        self.take_typed_lines(ui);
        let mut done = Done::default();
        self.typing_row(ui, row, (above, alone), filled, &mut done);
        self.command_line_done(ui, done);
        ui.allocate_rect(bar, egui::Sense::hover());
        // Long jobs over the panel: a progress line and a chip that can stop them (#480).
        if self.command_jobs(ui, bar.expand(ui_kit::PAD)) {
            self.processor.stop_background(&mut self.doc);
        }
    }

    /// The frames with an Enter (or a line break pasted) are read here, in their order: each Enter
    /// answers the running command with the line before it, and the text after it starts the next
    /// line in the same frame. The caret is kept where the text field has it, and the field keeps
    /// its focus. Other frames are left to the text field.
    fn take_typed_lines(&mut self, ui: &egui::Ui) {
        let Some(field) = self.command_field else {
            return;
        };
        if !self.command_line_takes_keys(ui.ctx(), field)
            || !ui.input(|input| typed_lines::takes(&input.events))
        {
            return;
        }
        let state = egui::TextEdit::load_state(ui.ctx(), field).unwrap_or_default();
        let (start, end) = state.cursor.char_range().map_or_else(
            || {
                let n = self.typed.chars().count();
                (n, n)
            },
            |range| (range.primary.index.into(), range.secondary.index.into()),
        );
        let line = typed_lines::Line::new(&self.typed, start, end);
        let mut typing = None;
        ui.input_mut(|input| {
            typing = Some(typed_lines::read(&mut input.events, line));
        });
        let Some(typing) = typing else {
            return;
        };
        for line in typing.lines {
            self.typed = line;
            self.answer_line(None, true);
        }
        self.typed = typing.line.text.clone();
        let mut state = state;
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(typing.line.start),
                egui::text::CCursor::new(typing.line.end),
            )));
        state.store(ui.ctx(), field);
    }

    /// Carries out what was done in the row, and the keys that act without it.
    fn command_line_done(&mut self, ui: &egui::Ui, mut done: Done) {
        if let Some(name) = done.option {
            self.typed.clear();
            self.processor.submit(&mut self.doc, name);
        }
        done.submit |= self.other_enter();
        if done.changed && !done.submit {
            self.highlight = 0;
        }
        self.answer_line(done.matched, done.submit);
        if done.cancel {
            self.escape();
        }
        if done.fold && self.is_focused() {
            self.focus_history(Some(false));
        } else if done.fold {
            self.layout.command_folded = !self.layout.command_folded;
            self.save_layout();
        }
        self.command_keys(ui);
        let renames = self.frames.layouts_ui.takes_f2(ui.ctx());
        if !renames && ui.input(|input| input.key_pressed(egui::Key::F2)) {
            if self.is_focused() {
                self.focus_history(None);
            } else {
                self.layout = self.layout.stretched(self.window_rect);
                self.save_layout();
            }
        }
    }

    /// The words before the typing: the running command and what it asks, or how much is
    /// selected. Returns where they end, and what is asked when it does not fit beside the typing:
    /// it stands in the empty box instead.
    fn row_words(&self, ui: &egui::Ui, from: f32, middle: f32, end: f32) -> (f32, Option<String>) {
        let most = end - TYPING_ROOM;
        let at = |x: f32| egui::pos2(x, middle);
        let name = match self.processor.running() {
            Some(name) => name.to_owned(),
            None => match self.doc.selection().len() {
                0 => String::new(),
                count => self.text.render(&Message::with(
                    "ui.command.selected",
                    vec![count.to_string()],
                )),
            },
        };
        let mut x = from;
        if !name.is_empty() {
            x = ui_kit::typing_words(ui, &name, true, at(x), most) + ITEM_GAP;
        }
        let Some(question) = self.processor.question() else {
            return (x, None);
        };
        let font = egui::TextStyle::Body.resolve(ui.style());
        if x + ui_kit::text_width(ui, &question, &font) + ITEM_GAP > most {
            return (x, Some(question));
        }
        x = ui_kit::typing_words(ui, &question, false, at(x), most) + ITEM_GAP;
        (x, None)
    }

    /// Draws the row, with the past and the options above it in `above`, unless the row is `alone`.
    fn typing_row(
        &mut self,
        ui: &mut egui::Ui,
        row: egui::Rect,
        (above, alone): (egui::Rect, bool),
        filled: bool,
        done: &mut Done,
    ) {
        let middle = row.center().y;
        ui_kit::prompt_mark(ui, egui::pos2(row.min.x + CONTROL_PAD, middle));
        let end = self.row_buttons(ui, row, alone, done);
        let (typing, asks) =
            self.row_words(ui, row.min.x + 2.0 * CONTROL_PAD + ITEM_GAP, middle, end);
        let options = self.processor.options();
        let labels: Vec<&str> = options.iter().map(|(_, label)| label.as_str()).collect();
        let widths = ui_kit::option_widths(ui, &labels);
        let along = ui_kit::option_places(&widths, f32::INFINITY);
        let length = along
            .last()
            .zip(widths.last())
            .map_or(0.0, |((_, x), w)| x + w);
        let parts = parts(typing, end, length, alone);
        let field = egui::Rect::from_min_max(
            egui::pos2(parts.typing, row.min.y),
            egui::pos2(parts.options.unwrap_or(parts.end) - ITEM_GAP, row.max.y),
        );
        // Clear of the arrow in the corner, as the past is.
        let read = above.width() - ui_kit::BAR_INSET - ROW - ITEM_GAP;
        let (asks, long) = self.long_question(ui, asks, field.width(), read);
        let long = long.filter(|_| !alone);
        done.asks = asks.filter(|_| long.is_none());
        self.frames.command.option_rows = 0;
        let mut past = above;
        if let Some(from) = parts.options {
            let top = middle - OPTION_HEIGHT / 2.0;
            let place = egui::Rect::from_min_max(
                egui::pos2(from, top),
                egui::pos2(parts.end, top + OPTION_HEIGHT),
            );
            let size = egui::vec2(length, OPTION_HEIGHT);
            done.option = option_buttons(ui, place, size, &options, (&along, &widths));
        } else if !options.is_empty() {
            // Clear of the arrow in the corner too.
            let places = ui_kit::option_places(&widths, above.width() - ROW);
            let rows = places.last().map_or(0, |(row, _)| row + 1);
            self.frames.command.option_rows = rows;
            let height = rows as f32 * OPTION_ROW;
            let whole = egui::Rect::from_min_max(
                above.min,
                egui::pos2(above.max.x, row.min.y - ui_kit::CHIP_GAP),
            );
            let mut place = whole;
            place.min.y = (whole.max.y - height).max(whole.min.y);
            past.max.y = place.min.y - ui_kit::CHIP_GAP;
            let size = egui::vec2(above.width(), height);
            done.option = option_buttons(ui, place, size, &options, (&places, &widths));
        }
        if !alone {
            past.min.x += ui_kit::BAR_INSET;
            past.max.x = past.min.x + read;
            if let Some(question) = long {
                past.max.y = ui_kit::asked_above(ui, &question, past) - ui_kit::CHIP_GAP;
            }
            self.past(ui, past);
        }
        let list = if above.height() > ui_kit::COMMAND_HEIGHT {
            row.min.y
        } else {
            row.min.y.min(above.min.y) - ui_kit::PAD - ui_kit::CHIP_GAP
        };
        self.typing_field(ui, field, list, filled, done);
    }

    /// Where a question that does not fit before the typing goes: in the empty box, `field` wide,
    /// or, too long for that as well, on lines of its own above the row, `above` wide. While there
    /// is no room above, the box holds its end, as that is where the choices are. Returns what the
    /// box holds and what goes above.
    fn long_question(
        &mut self,
        ui: &egui::Ui,
        asks: Option<String>,
        field: f32,
        above: f32,
    ) -> (Option<String>, Option<String>) {
        self.frames.command.asked = 0.0;
        let Some(question) = asks else {
            return (None, None);
        };
        let font = egui::TextStyle::Body.resolve(ui.style());
        if ui_kit::text_width(ui, &question, &font) <= field {
            return (Some(question), None);
        }
        self.frames.command.asked = ui_kit::asked_height(ui, &question, above) + ui_kit::CHIP_GAP;
        let end = ends_within(&question, |words| {
            ui_kit::text_width(ui, words, &font) <= field
        });
        (Some(end), Some(question))
    }

    /// Cancel and done while a command runs, and the arrow that folds the past away or brings it
    /// back. Returns where they start.
    fn row_buttons(&self, ui: &egui::Ui, row: egui::Rect, alone: bool, done: &mut Done) -> f32 {
        let folded = self.layout.command_folded;
        let mut end = row.max.x;
        let arrow = if alone {
            let there = folded && !(self.notices.is_empty() && self.processor.history().is_empty());
            there.then(|| {
                let place = egui::Rect::from_min_max(egui::pos2(end - ROW, row.min.y), row.max);
                end -= ROW + ui_kit::CHIP_GAP;
                place
            })
        } else {
            // In the past's top corner, clear of the row.
            let top = ui.available_rect_before_wrap().right_top();
            Some(egui::Rect::from_min_size(
                top - egui::vec2(ROW, 0.0),
                egui::vec2(ROW, PAST_LINE),
            ))
        };
        if let Some(place) = arrow {
            let about = self.about(if folded {
                "ui.command.unfold"
            } else {
                "ui.command.fold"
            });
            ui_checks::note_spot(ui.ctx(), ("command line", "fold"), place);
            let towards = egui::vec2(0.0, if folded { -1.0 } else { 1.0 });
            let shown = ui_kit::mark_button(ui, place, "fold", about, true, |painter, at, line| {
                ui_kit::chevron(painter, at, towards, line);
            });
            done.fold = shown.clicked();
        }
        if self.processor.is_running() {
            let mut button = |name: &'static str| {
                let place = egui::Rect::from_min_max(egui::pos2(end - ROW, row.min.y), {
                    egui::pos2(end, row.max.y)
                });
                end -= ROW + ui_kit::CHIP_GAP;
                ui_checks::note_spot(ui.ctx(), ("command line", name), place);
                place
            };
            let mut about = self.about("ui.command.done");
            "Enter".clone_into(&mut about.keys);
            let place = button("done");
            let shown = ui_kit::row_button(ui, place, true, about, ui_kit::done_mark);
            done.submit = shown.clicked();
            let mut about = self.about("ui.command.cancel");
            "Esc".clone_into(&mut about.keys);
            let place = button("cancel");
            let shown = ui_kit::row_button(ui, place, false, about, ui_kit::stop_mark);
            done.cancel = shown.clicked();
        }
        end
    }

    /// The box typed into, with the rest of the word it would complete, and the list of matches
    /// above the panel, at `list`.
    fn typing_field(
        &mut self,
        ui: &mut egui::Ui,
        place: egui::Rect,
        list: f32,
        filled: bool,
        done: &mut Done,
    ) {
        // What to do is said only while nothing is asked. A new session says hello first, and a
        // plan that is still updating after an edit says so.
        let hint = if self.processor.is_running() {
            done.asks.take().unwrap_or_default()
        } else {
            let now = std::time::Instant::now();
            let key = if crate::held_preview::updating(&self.held_previews, now) {
                "ui.plan.updating"
            } else if self.processor.history().is_empty() {
                "ui.welcome"
            } else {
                "ui.command"
            };
            self.text.render(&Message::new(key))
        };
        let mut inside = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(place)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        // A fixed id: the option buttons beside the field come and go, and an id made from the
        // widgets before it would change with them, losing the focus and the keys typed straight
        // after Enter (#810).
        let output = ui_kit::bare_field(&mut self.typed, hint)
            .id_salt("command line field")
            .event_filter(COMMAND_KEYS)
            .desired_width(place.width())
            .show(&mut inside);
        self.command_field = Some(output.response.id);
        if self.command_line_takes_keys(ui.ctx(), output.response.id) {
            ui_kit::keep_keys(&output.response);
        }
        done.changed = output.response.changed();
        if filled {
            // Without this the cursor stays mid-word and the next key lands there.
            let mut state = output.state.clone();
            let end = egui::text::CCursor::new(self.typed.chars().count());
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(end)));
            state.store(ui.ctx(), output.response.id);
        }
        self.paint_remainder(&inside, &output);
        done.matched = self.match_list(ui, egui::pos2(place.min.x, list));
        done.submit |= !self.naming_layer && ui.input(|input| input.key_pressed(egui::Key::Enter));
    }
}

/// The last words of `question` that fit, after an ellipsis; all of it when it fits.
fn ends_within(question: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(question) {
        return question.to_owned();
    }
    let mut starts = question
        .match_indices(' ')
        .map(|(at, _)| format!("\u{2026}{}", &question[at..]));
    let last = question.rsplit(' ').next().unwrap_or_default();
    starts
        .find(|words| fits(words))
        .unwrap_or_else(|| last.to_owned())
}

/// The options as buttons in `place`, scrolling when they need more than it: a button answers as
/// typing its name would. Returns the one clicked.
fn option_buttons(
    ui: &mut egui::Ui,
    place: egui::Rect,
    size: egui::Vec2,
    options: &[(&'static str, String)],
    (places, widths): (&[(usize, f32)], &[f32]),
) -> Option<&'static str> {
    let mut clicked = None;
    ui_kit::scroll_in(ui, place, size, |ui, corner| {
        for (((name, label), place), width) in options.iter().zip(places).zip(widths) {
            let chip = ui_kit::option_chip(ui, corner, *place, *width, label);
            let chip = ui_kit::described(chip, || (*name).to_owned().into());
            if ui_checks::recording() {
                // The checks find a chip to click by its answer; nothing else reads this.
                let rect = chip.rect;
                ui.ctx().data_mut(|data| {
                    data.insert_temp(egui::Id::unique(("ui-checks-option", *name)), rect);
                });
            }
            if chip.clicked() {
                clicked = Some(*name);
            }
        }
    });
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A question cut short keeps its end, where the choices are.
    #[test]
    fn a_long_question_keeps_its_choices() {
        let question = "This file was changed. Save As, Overwrite or Cancel?";
        let fits = |most: usize| move |words: &str| words.chars().count() <= most;
        assert_eq!(ends_within(question, fits(60)), question);
        assert_eq!(
            ends_within(question, fits(31)),
            "\u{2026} Save As, Overwrite or Cancel?"
        );
        assert_eq!(ends_within(question, fits(3)), "Cancel?");
    }

    /// Options never crowd the typing: in the row when they fit, else above it (#515).
    #[test]
    fn options_leave_room_to_type() {
        let beside = parts(200.0, 500.0, 120.0, false);
        assert_eq!(beside.options, Some(380.0));
        let above = parts(200.0, 500.0, 260.0, false);
        assert_eq!(above.options, None);
        assert!(above.end - above.typing >= TYPING_ROOM);
        // Folded to the one row they scroll in what the typing leaves.
        let folded = parts(200.0, 500.0, 260.0, true);
        assert!(
            folded
                .options
                .is_some_and(|from| from - 200.0 >= TYPING_ROOM)
        );
    }
}
