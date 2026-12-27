//! The command line: typing, completions and the keys it acts on. The row typed in is in `row`,
//! the past above it in `past`.

use crate::keymap::{self, Action};
use crate::*;
use curva_commands::aliases::Aliases;

mod past;
pub(crate) mod recall;
mod row;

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
            curva_commands::commands::ranked(
                &self.typed,
                top_bar::search::matches(&self.typed),
                self.processor.uses(),
            )
        }
    }

    /// Moves the highlight with the arrow keys and fills in with Tab. Returns whether it filled.
    pub(crate) fn completion_keys(&mut self, ui: &egui::Ui) -> bool {
        if self.listed_matches().is_empty() && self.history_keys(ui) {
            return false;
        }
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
        )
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

    /// Runs the steps of a macro text in turn: lines as typed, Enter as an empty answer. Pause stops the
    /// macro for now, and nothing stops at a refused answer: that is still to do.
    fn run_macro(&mut self, text: &str) {
        for step in curva_commands::macro_text::steps(text) {
            match step {
                curva_commands::macro_text::Step::Line(line)
                | curva_commands::macro_text::Step::NoDialog(line)
                | curva_commands::macro_text::Step::Transparent(line) => self.submit_line(&line),
                curva_commands::macro_text::Step::Enter => self.submit_line(""),
                // A pause is not run yet: the rest of the macro stops here, rather than feeding its lines as answers.
                curva_commands::macro_text::Step::Pause => break,
            }
        }
    }

    /// Hands a typed line to the running command, with where the pointer aims, so a typed amount
    /// can go on the side the pointer is on.
    fn submit_line(&mut self, line: &str) {
        self.processor.submit_at(&mut self.doc, line, self.last_aim);
    }

    /// Answers the running command with the match clicked, or with the line typed when Enter
    /// came.
    fn answer_line(&mut self, clicked: Option<&'static str>, submit: bool) {
        if let Some(name) = clicked {
            self.typed.clear();
            self.highlight = 0;
            self.processor.submit(&mut self.doc, name);
        } else if submit {
            // An alias typed with nothing running runs its expansion, before any completion.
            let alias = Aliases::from_map(&self.settings.aliases)
                .expand(&self.typed)
                .map(str::to_owned);
            if let Some(text) = alias
                && !self.processor.is_running()
            {
                self.typed.clear();
                self.highlight = 0;
                self.run_macro(&text);
                return;
            }
            let line = self.processor.autofilled(&self.typed, self.highlight);
            self.remember_line(&line);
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

    /// Up and Down step back and forward through the lines typed, when no completion is listed.
    /// Returns whether a key was taken.
    fn history_keys(&mut self, ui: &egui::Ui) -> bool {
        let (older, newer) = ui.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            )
        });
        if older && let Some(line) = self.recall.older() {
            self.typed = line.to_owned();
        }
        if newer && let Some(line) = self.recall.newer() {
            self.typed = line.to_owned();
        }
        older || newer
    }

    /// Keeps a line submitted on the command line for Up, Down and F2, and saves the history with
    /// the settings. Only lines typed here come in, never text from another field.
    fn remember_line(&mut self, line: &str) {
        if self.recall.push(line) {
            self.settings.recent_lines = self.recall.lines().to_vec();
            self.save_settings();
        }
    }

    /// The F2 window: every line kept, newest first, each with a button that copies it.
    pub(crate) fn history_window(&mut self, ctx: &egui::Context) {
        let lines: Vec<String> = self.recall.lines().iter().rev().cloned().collect();
        let mut open = self.history_open;
        let mut copied = None;
        egui::Window::new("Command history")
            .open(&mut open)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for line in &lines {
                        ui.horizontal(|ui| {
                            ui.monospace(line);
                            if ui.small_button("Copy").clicked() {
                                copied = Some(line.clone());
                            }
                        });
                    }
                });
            });
        self.history_open = open;
        if let Some(line) = copied {
            ctx.copy_text(line);
        }
    }

    /// What Escape and the row's cancel button do: what was typed goes first. With nothing typed,
    /// the running command ends; with nothing running and nothing typed the selection is cleared.
    fn escape(&mut self) {
        // What is typed goes first, as in Rhino: only with nothing typed does Escape end the command.
        if !self.typed.is_empty() {
            self.typed.clear();
            self.highlight = 0;
            return;
        }
        if !self.processor.is_running() {
            self.select_nothing();
        }
        self.processor.cancel(&mut self.doc);
    }

    /// Escape cancels the running command; the Points on, Points off and Delete keys run their
    /// commands when nothing is running and nothing is typed ([`key_command`]). Their keys come
    /// from the active profile, and none runs while the Settings tab waits for a key to set.
    fn command_keys(&mut self, ui: &egui::Ui) {
        if self.settings_ui.capturing.is_some() {
            return;
        }
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.escape();
        }
        if ui.input(|input| input.key_pressed(egui::Key::F2)) {
            self.history_open = !self.history_open;
        }
        let keys = &self.settings.keys;
        let delete = !self.naming_layer
            && !self.searching(ui.ctx())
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
        for action in points.into_iter().chain(delete.then_some(Action::Delete)) {
            // Read in turn, as hiding the control points lets go of those picked.
            let points_picked = !self.doc.grip_selection().is_empty();
            if let Some(name) = key_command(action, points_picked) {
                self.processor.submit(&mut self.doc, name);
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
