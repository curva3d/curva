//! The command line: typing, completions and the keys it acts on. The row typed in is in `row`,
//! the past above it in `past`.

use crate::keymap::{self, Action};
use crate::*;

mod past;
mod row;
mod typed_lines;

pub(crate) use row::CommandLook;

/// The keys the command line keeps for itself while it has the keyboard (#487): the arrows choose
/// among completions and move the cursor, and Tab completes. Without this the up and down arrows
/// moved the keyboard to the snaps bar below, and the next Enter ticked a snap instead of running
/// the command.
const COMMAND_KEYS: egui::EventFilter = egui::EventFilter {
    tab: true,
    horizontal_arrows: true,
    vertical_arrows: true,
    escape: true,
};

/// Whether the highlighted suggestion is not the one the list last followed, remembering it: the
/// list scrolls to it only then (#517).
fn highlight_moved(ui: &egui::Ui, highlight: usize) -> bool {
    let id = egui::Id::NULL.with("command suggestions followed");
    ui.data_mut(|data| {
        let before = data.get_temp::<usize>(id);
        data.insert_temp(id, highlight);
        before != Some(highlight)
    })
}

/// Whether a text box other than the command line has the keyboard, such as the gumball's angle box:
/// the command line then leaves it there rather than taking it back each frame (#511). A box that
/// closes loses the keyboard with it, and the command line takes it back.
fn another_text_box_has_keys(ctx: &egui::Context, command_line: egui::Id) -> bool {
    ctx.text_edit_focused()
        && ctx
            .memory(|m| m.focused())
            .is_some_and(|f| f != command_line)
}

/// Whether a dialog is asking something: the keys are its own then, so the command line gives them
/// up, and Return answers the dialog without also running a command.
pub(crate) fn dialog_has_keys(ctx: &egui::Context, command_line: Option<egui::Id>) -> bool {
    let asked = ctx.memory(|memory| memory.top_modal_layer().is_some());
    if let Some(field) = command_line.filter(|_| asked) {
        ctx.memory_mut(|memory| memory.surrender_focus(field));
    }
    asked
}

/// Whether Tab runs SubDDisplayToggle, as in Rhino 8: only with nothing typed and no command
/// running, as Tab completes a command name being typed and has its own meaning inside a command.
fn tab_toggles_subds(typed: &str, running: bool) -> bool {
    typed.trim().is_empty() && !running
}

/// The rows of the log to show, newest last. Always the same number, one line each, so that a
/// new message never changes the height of the panel and moves the viewport.
#[cfg(test)]
pub(crate) fn log_rows(log: &[String]) -> Vec<&str> {
    let (blanks, _, shown) = history_rows(log, 0, LOG_LINES);
    std::iter::repeat_n(" ", blanks)
        .chain(shown.iter().map(String::as_str))
        .collect()
}

/// How many history lines `line` points tall fit in `room`: at least one.
#[cfg(test)]
pub(crate) fn history_lines(room: f32, line: f32) -> usize {
    ((room / line).floor() as usize).max(1)
}

/// How the command bar's rows are shared between its own lines (`notices` of them) and the
/// history: blank rows first, how many of its own lines to leave out (the oldest), and the history
/// lines shown. Together they fill `lines` rows, the oldest going as new ones come; the bar shows
/// as many as its height holds (owner, 22 November 2026: making it taller shows more of the past).
#[cfg(test)]
pub(crate) fn history_rows<T>(log: &[T], notices: usize, lines: usize) -> (usize, usize, &[T]) {
    let total = notices + log.len();
    let skip = total.saturating_sub(lines);
    let blanks = lines.saturating_sub(total);
    let log_skip = skip.saturating_sub(notices);
    (blanks, skip.min(notices), &log[log_skip.min(log.len())..])
}

impl Curva {
    /// The commands to offer for what has been typed. None while a command is asking for input.
    pub(crate) fn listed_matches(&self) -> Vec<&'static str> {
        if self.processor.is_running() {
            Vec::new()
        } else {
            top_bar::search::matches(&self.typed)
        }
    }

    /// Moves the highlight with the arrow keys and fills in with Tab. Returns whether it filled.
    pub(crate) fn completion_keys(&mut self, ui: &egui::Ui) -> bool {
        let matches = self.listed_matches();
        let listed = !matches.is_empty();
        let (tab, down, up) = ui.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::Tab),
                listed && input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                listed && input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            )
        });
        if down {
            self.highlight = (self.highlight + 1) % matches.len();
        }
        if up {
            self.highlight = (self.highlight + matches.len() - 1) % matches.len();
        }
        // With nothing typed and no command running, Tab switches every SubD between smooth and
        // flat, as in Rhino 8 (SubDDisplayToggle); inside a command it keeps its own meaning.
        if tab && tab_toggles_subds(&self.typed, self.processor.is_running()) {
            self.run_from_button("subddisplaytoggle");
            return false;
        }
        if tab && let Some(name) = matches.get(self.highlight) {
            (*name).clone_into(&mut self.typed);
            self.highlight = 0;
            return true;
        }
        false
    }

    /// Greys in the rest of the highlighted command after what has been typed.
    pub(crate) fn paint_remainder(&self, ui: &egui::Ui, output: &egui::text_edit::TextEditOutput) {
        let Some(name) = self.listed_matches().get(self.highlight).copied() else {
            return;
        };
        let typed = self.typed.len();
        let continues = name
            .get(..typed)
            .is_some_and(|start| start.eq_ignore_ascii_case(&self.typed));
        if continues {
            ui_kit::typed_remainder(ui, output, &name[typed..]);
        }
    }

    /// The list of possible commands, floating above the command line. Returns any clicked.
    pub(crate) fn match_list(&self, ui: &egui::Ui, above: egui::Pos2) -> Option<&'static str> {
        let matches = self.listed_matches();
        if matches.is_empty() {
            return None;
        }
        // It follows the highlight only when the arrows move it, so the wheel can scroll the list
        // freely (#517: it jumped back to the highlight every frame).
        let follow = highlight_moved(ui, self.highlight);
        ui_kit::suggestions(
            ui,
            "command matches",
            above,
            &matches,
            (self.highlight, follow),
            |name| self.about_command(ui.ctx(), name),
            |name| self.kind_of_command(name),
        )
    }

    /// The tab command `name` stands in, as the lists of commands show at the end of its row.
    fn kind_of_command(&self, name: &str) -> String {
        command_bar::tab_name(name)
            .map_or_else(String::new, |tab| self.text.render(&Message::new(tab)))
    }

    /// Whether the command line takes the keyboard back this frame: not while a layer is being
    /// named, the gumball's value box is open, or another text box has it (#511).
    fn command_line_takes_keys(&self, ctx: &egui::Context, command_line: egui::Id) -> bool {
        !self.naming_layer
            && self.gumball_state.gumball_typing.is_none()
            && !another_text_box_has_keys(ctx, command_line)
    }

    /// Whether Enter came another way than its key: Space, which runs the command as in Rhino
    /// (except where a file name may contain one), or a right-click in a viewport, which ends a
    /// step or repeats the last command (#697).
    fn other_enter(&mut self) -> bool {
        // Words being typed where a pick may be given instead, such as a group's name, keep
        // their spaces too.
        let words = !self.typed.trim().is_empty();
        let wants_path = self
            .processor
            .current_request()
            .is_some_and(|request| request.kind == Kind::Path || (request.typed_words && words));
        let space = !wants_path && self.typed.ends_with(' ');
        if space {
            self.typed.pop();
        }
        std::mem::take(&mut self.enter_requested) || space
    }

    /// Keys go to the command line unless another text box has them. A toggle or button clicked
    /// last holds the focus too, and it took Space and the letters typed (owner, 22 November
    /// 2026), so the command line takes the focus back before anything sees this frame's keys.
    /// While a dialog asks something they are the dialog's, so Return does not also run a command.
    pub(crate) fn keys_to_command_line(&mut self, ctx: &egui::Context) {
        // A grip or gumball being dragged or typed over, or a gumball value box open, owns the keys.
        self.frames.grip_owns_keys = self.frames.grip_dragging()
            || self.gumball_state.gumball_typing.is_some()
            || self.gumball_state.gumball_drag.is_some();
        let focused = ctx.memory(|memory| memory.focused());
        let another = ctx.text_edit_focused() && focused != self.command_field;
        // While a grip is dragged or typed over, Enter is the grip's too, not a command repeated.
        self.naming_layer = command_line::dialog_has_keys(ctx, self.command_field)
            || another
            || self.frames.grip_owns_keys;
        let Some(field) = self.command_field else {
            return;
        };
        // A grip being dragged or typed over takes the digits and Escape, so the field lets go of them.
        if self.frames.grip_owns_keys {
            if focused == Some(field) {
                ctx.memory_mut(|memory| memory.surrender_focus(field));
            }
        } else if !self.naming_layer
            && focused != Some(field)
            && self.gumball_state.gumball_typing.is_none()
        {
            ctx.memory_mut(|memory| memory.request_focus(field));
        }
    }

    /// Hands a typed line to the running command, with where the pointer aims, so a typed amount
    /// can go on the side the pointer is on.
    fn submit_line(&mut self, line: &str) {
        self.processor
            .submit_interactive_at(&mut self.doc, line, self.last_aim);
    }

    /// Answers the running command with the match clicked, or with the line typed when Enter
    /// came.
    fn answer_line(&mut self, clicked: Option<&'static str>, submit: bool) {
        if let Some(name) = clicked {
            self.typed.clear();
            self.highlight = 0;
            self.processor
                .submit_interactive_at(&mut self.doc, name, None);
        } else if submit {
            let line = self.processor.autofilled(&self.typed, self.highlight);
            self.typed.clear();
            self.highlight = 0;
            // With a distance or angle held, Enter places the point where the pointer aims.
            match self.last_aim {
                Some(at) if line.is_empty() && self.processor.lock().is_set() => {
                    self.processor.click(&mut self.doc, at);
                }
                _ => self.submit_line(&line),
            }
        }
    }

    /// What Escape and the row's cancel button do: the running command ends, and what was typed
    /// goes. With nothing running and nothing typed the selection is cleared.
    pub(crate) fn escape(&mut self) {
        if !self.processor.is_running() && self.typed.is_empty() {
            if self.doc.selection().is_empty() {
                self.wake_focus();
            }
            self.select_nothing();
        }
        self.typed.clear();
        self.highlight = 0;
        self.processor.escape(&mut self.doc);
    }

    /// Escape cancels the running command; the Points on, Points off and Delete keys run their
    /// commands when nothing is running and nothing is typed ([`key_command`]). Their keys come
    /// from the active profile, and none runs while the Settings tab waits for a key to set.
    fn command_keys(&mut self, ui: &egui::Ui) {
        if self.settings_ui.capturing.is_some() {
            return;
        }
        // A text field other than the command line has the keyboard (a layer or layout being renamed):
        // its Escape leaves the name, and must not also clear the selection or end a command.
        let typing_elsewhere = ui.ctx().text_edit_focused()
            && ui.ctx().memory(|memory| memory.focused()) != self.command_field;
        // A grip being dragged takes its own Escape, which cancels the drag and keeps the selection.
        if !typing_elsewhere
            && !self.frames.grip_owns_keys
            && ui.input(|input| input.key_pressed(egui::Key::Escape))
        {
            self.escape();
        }
        let keys = &self.settings.keys;
        let delete = !self.naming_layer
            && !self.searching(ui.ctx())
            && !crate::outline_handles::corner_pick_holds_delete(ui.ctx(), &self.doc.selection())
            && ui.input(|input| {
                keymap::pressed(input, &keymap::shortcuts_for(keys, Action::Delete))
            });
        if !self.typed.is_empty() || self.processor.is_running() {
            return;
        }
        // Points on before points off, should both be pressed at once.
        let points = [Action::PointsOn, Action::PointsOff]
            .into_iter()
            .find(|&action| {
                ui.input(|input| keymap::pressed(input, &keymap::shortcuts_for(keys, action)))
            });
        // In another field Ctrl+H and the like are that field's own.
        let elsewhere = ui
            .ctx()
            .memory(|memory| memory.focused())
            .is_some_and(|field| Some(field) != self.command_field);
        // Show before Hide, as the fuller keys also match the plainer ones.
        let selected = [
            Action::Show,
            Action::Hide,
            Action::Unlock,
            Action::Lock,
            Action::ZoomExtents,
            Action::Properties,
        ]
        .into_iter()
        .filter(|_| !elsewhere)
        .find(|&action| {
            ui.input(|input| keymap::pressed(input, &keymap::shortcuts_for(keys, action)))
        });
        if selected == Some(Action::Properties) {
            self.open_piece(layout::Piece::Properties);
        }
        for action in points
            .into_iter()
            .chain(selected)
            .chain(delete.then_some(Action::Delete))
        {
            // Read in turn, as hiding the control points lets go of those picked.
            let points_picked = !self.doc.grip_selection().is_empty();
            if let Some(name) = key_command(action, points_picked) {
                self.processor
                    .submit_interactive_at(&mut self.doc, name, None);
            }
        }
    }
}

/// What an action runs when no command is running and nothing is typed: Points on and Points off
/// show and hide control points, as in Rhino, and Delete takes away the control points picked, or
/// else the objects selected.
fn key_command(action: Action, points_picked: bool) -> Option<&'static str> {
    match action {
        Action::PointsOn => Some("pointson"),
        Action::PointsOff => Some("pointsoff"),
        Action::Delete if points_picked => Some("removecontrolpoint"),
        Action::Delete => Some("delete"),
        Action::Hide => Some("hide"),
        Action::Show => Some("show"),
        Action::Lock => Some("lock"),
        Action::Unlock => Some("unlock"),
        Action::ZoomExtents => Some("zoomextents"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_run_their_commands_as_in_rhino() {
        assert_eq!(key_command(Action::PointsOn, false), Some("pointson"));
        assert_eq!(key_command(Action::PointsOff, true), Some("pointsoff"));
        // Delete takes away the control points picked, or else the objects selected.
        assert_eq!(
            key_command(Action::Delete, true),
            Some("removecontrolpoint")
        );
        assert_eq!(key_command(Action::Delete, false), Some("delete"));
        assert_eq!(key_command(Action::Undo, false), None);
    }

    #[test]
    fn the_suggestions_follow_the_highlight_only_when_it_moves() {
        let ctx = egui::Context::default();
        let mut moved = Vec::new();
        for highlight in [0, 0, 2, 2] {
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                moved.push(highlight_moved(ui, highlight));
            });
            output.drop_without_applying_deltas();
        }
        assert_eq!(moved, [true, false, true, false]);
    }

    #[test]
    fn another_text_box_keeps_the_keyboard_once_it_has_it() {
        let ctx = egui::Context::default();
        let mut angle = String::new();
        let mut boxed = None;
        for _ in 0..2 {
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let field = ui.add(ui_kit::field(&mut angle));
                field.request_focus();
                boxed = Some(field.id);
            });
            output.drop_without_applying_deltas();
        }
        let command_line = egui::Id::NULL.with("command line");
        assert!(another_text_box_has_keys(&ctx, command_line));
        assert!(
            !another_text_box_has_keys(&ctx, boxed.unwrap()),
            "not when it is the command line"
        );
    }

    #[test]
    fn return_answers_a_dialog_and_not_the_command_line_behind_it() {
        let ctx = egui::Context::default();
        let mut typed = String::new();
        let mut frame = |asks: bool, keys: Vec<egui::Event>| {
            let input = egui::RawInput {
                events: keys,
                ..Default::default()
            };
            let (mut has_keys, mut answer) = (false, None);
            let output = ctx.run_ui(input, |ui| {
                let command_line = egui::Id::NULL.with("command line");
                has_keys = dialog_has_keys(ui.ctx(), Some(command_line));
                let field = ui.add(egui::TextEdit::singleline(&mut typed).id(command_line));
                if !has_keys {
                    field.request_focus();
                }
                if asks {
                    let choices = [ui_kit::main_choice("Save".to_owned())];
                    answer = ui_kit::dialog(ui.ctx(), "asks", "Save?", &choices, |_| {});
                }
            });
            output.drop_without_applying_deltas();
            (has_keys, answer)
        };
        assert_eq!(frame(false, Vec::new()), (false, None));
        frame(true, Vec::new());
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert_eq!(frame(true, vec![enter]), (true, Some(0)));
        frame(false, Vec::new());
        assert_eq!(frame(false, Vec::new()), (false, None), "it has them back");
    }

    #[test]
    fn tab_toggles_subds_only_when_idle_with_nothing_typed() {
        assert!(tab_toggles_subds("", false));
        assert!(!tab_toggles_subds("li", false), "completes the name");
        assert!(
            !tab_toggles_subds("", true),
            "keeps its meaning in a command"
        );
    }

    #[test]
    fn the_command_line_keeps_the_arrows_tab_and_escape() {
        for key in [
            egui::Key::ArrowUp,
            egui::Key::ArrowDown,
            egui::Key::ArrowLeft,
            egui::Key::ArrowRight,
            egui::Key::Tab,
            egui::Key::Escape,
        ] {
            let event = egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            assert!(COMMAND_KEYS.matches(&event), "{key:?}");
        }
    }

    fn messages(count: usize) -> Vec<String> {
        (0..count).map(|index| format!("message {index}")).collect()
    }

    #[test]
    fn the_log_takes_the_same_space_however_long_it_is() {
        for count in [0, 1, LOG_LINES, LOG_LINES + 7] {
            assert_eq!(log_rows(&messages(count)).len(), LOG_LINES);
        }
    }

    #[test]
    fn the_log_shows_the_newest_messages_last() {
        let log = messages(LOG_LINES + 2);
        let rows = log_rows(&log);
        assert_eq!(rows[LOG_LINES - 1], log[LOG_LINES + 1]);
        assert_eq!(rows[0], log[2]);
    }

    /// A taller bar shows more of the past and a shorter one less, never none (owner,
    /// 22 November 2026).
    #[test]
    fn the_bar_shows_as_many_lines_as_its_height_holds() {
        assert_eq!(history_lines(63.0, 21.0), 3);
        assert_eq!(history_lines(150.0, 21.0), 7);
        assert_eq!(history_lines(5.0, 21.0), 1);
        let log = messages(10);
        let (blanks, _, shown) = history_rows(&log, 0, 7);
        assert_eq!((blanks, shown.len()), (0, 7));
        assert_eq!(shown[6], log[9]);
    }

    #[test]
    fn a_short_log_is_padded_above_its_messages() {
        let log = messages(1);
        let rows = log_rows(&log);
        assert_eq!(rows[LOG_LINES - 1], "message 0");
        assert_eq!(rows[0], " ");
    }
}
