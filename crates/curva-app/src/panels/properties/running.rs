//! While a command runs, Properties shows its settings (plan step 7): the same options the command
//! line keeps, each value alone in a row of its own, then Cancel and Done. The panel comes to the
//! front of its tabs for it, and the tab that was there comes back when the command ends.

use crate::layout::{PanelId, Piece};
use crate::*;

/// The command whose settings Properties shows, and the tab it came in front of.
#[derive(Default)]
pub(crate) struct Brought {
    command: Option<&'static str>,
    before: Option<(PanelId, Piece)>,
    /// Which sides were folded, when Properties came out of one for the command.
    slid_out: Option<layout::Folds>,
}

/// One of the running command's options.
#[derive(Debug, PartialEq)]
enum Setting<'a> {
    /// Yes or No.
    Switch(bool),
    /// A number to type over.
    Number(&'a str),
    /// Anything else with a value: clicking asks for another.
    Choice(&'a str),
    /// Something to do rather than a value, such as `Undo`.
    Action,
}

/// What sort of option `label` shows, as "Height=3000", "Cap=Yes" or "Close" do.
fn setting(label: &str) -> Setting<'_> {
    match label.split_once('=').map(|(_, value)| value.trim()) {
        None => Setting::Action,
        Some("Yes") => Setting::Switch(true),
        Some("No") => Setting::Switch(false),
        Some(value) if value.parse::<f64>().is_ok() => Setting::Number(value),
        Some(value) => Setting::Choice(value),
    }
}

/// An option's name as words: "BaseOffset" is "Base offset".
fn in_words(name: &str) -> String {
    let mut words = String::new();
    let mut before = ' ';
    let mut letters = name.chars().peekable();
    while let Some(letter) = letters.next() {
        let starts_word = letter.is_uppercase()
            && (before.is_lowercase() || before.is_numeric())
            && letters.peek().is_some_and(|next| next.is_lowercase());
        if starts_word {
            words.push(' ');
            words.extend(letter.to_lowercase());
        } else {
            words.push(letter);
        }
        before = letter;
    }
    words
}

impl Curva {
    /// Whether Properties shows the running command's settings.
    pub(super) fn shows_command_settings(&self) -> bool {
        self.frames.brought.command.is_some()
    }

    /// Brings Properties to the front of its tabs once the running command offers settings, and
    /// the tab that was there back when the command ends, unless another was chosen meanwhile.
    pub(crate) fn follow_command_settings(&mut self) {
        let running = self.processor.running();
        let shown = self.frames.brought.command;
        if running.is_none() || (shown.is_some() && shown != running) {
            let brought = std::mem::take(&mut self.frames.brought);
            if let Some((panel, piece)) = brought.before
                && self.front_of(panel) == Some(Piece::Properties)
            {
                self.bring_to_front(panel, piece);
            }
            if let Some(folds) = brought.slid_out
                && self.layout.is_out_of_strip(Piece::Properties)
            {
                self.layout.folds = folds;
            }
        }
        let has_settings = || {
            let options = self.processor.options();
            options.iter().any(|(_, label)| label.contains('='))
        };
        if running.is_none() || self.frames.brought.command.is_some() || !has_settings() {
            return;
        }
        let panel = self.layout.panel_of(Piece::Properties);
        let front = panel.and_then(|panel| Some((panel, self.front_of(panel)?)));
        self.frames.brought = Brought {
            command: running,
            before: front.filter(|(_, piece)| *piece != Piece::Properties),
            slid_out: None,
        };
        if let Some(panel) = panel {
            if self
                .layout
                .place(panel)
                .is_some_and(|place| self.layout.is_tucked(place))
            {
                self.frames.brought.slid_out = Some(self.layout.folds);
                self.layout = self.layout.with_opened(Piece::Properties);
            }
            self.bring_to_front(panel, Piece::Properties);
        }
    }

    fn front_of(&self, panel: PanelId) -> Option<Piece> {
        self.layout.place(panel).map(layout::Place::showing)
    }

    fn bring_to_front(&mut self, panel: PanelId, piece: Piece) {
        let place = self.layout.place(panel);
        let index = place.and_then(|place| place.pieces.iter().position(|p| *p == piece));
        if let Some(index) = index {
            self.layout = self.layout.with_active(panel, index);
        }
    }

    /// The running command's options, each a row with its value alone, then those that do
    /// something, then Cancel and Done. Each answers as the command line's do.
    pub(super) fn command_settings(&mut self, ui: &mut egui::Ui) {
        let command = self.frames.brought.command.unwrap_or_default();
        ui_kit::panel_title(ui, &in_words(command), "");
        let mut answer = None;
        let options = self.processor.options();
        for (name, label) in &options {
            let words = in_words(name);
            match setting(label) {
                Setting::Switch(mut on) => {
                    if self.switch_row(ui, &words, &mut on) {
                        answer = Some((*name).to_owned());
                    }
                }
                Setting::Number(value) => {
                    let key = ui.scope_id().with(("command setting", command, *name));
                    let typed =
                        ui_kit::field_row(ui, &words, |ui| ui_kit::typed_value(ui, key, value));
                    answer = typed.map(|typed| format!("{name}={typed}")).or(answer);
                }
                Setting::Choice(value) => {
                    if ui_kit::asking_row(ui, &words, value).clicked() {
                        answer = Some((*name).to_owned());
                    }
                }
                Setting::Action => {}
            }
        }
        let actions: Vec<_> = options
            .iter()
            .filter(|(_, label)| setting(label) == Setting::Action)
            .collect();
        if !actions.is_empty() {
            let words: Vec<String> = actions.iter().map(|(_, label)| in_words(label)).collect();
            let clicked = ui_kit::kind_chips(ui, &words);
            answer = clicked.map(|index| actions[index].0.to_owned()).or(answer);
        }
        let names = ["ui.command.cancel", "ui.command.done"]
            .map(|key| self.text.render(&Message::new(key)));
        let clicked = ui_kit::foot_buttons(ui, names.each_ref().map(String::as_str), true);
        if let Some(answer) = answer {
            self.typed.clear();
            self.processor.submit(&mut self.doc, &answer);
        }
        match clicked {
            Some(0) => self.escape(),
            // As Enter does in the command line, with what is typed there.
            Some(_) => self.enter_requested = true,
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_option_is_shown_by_what_its_value_is() {
        assert_eq!(setting("Cap=Yes"), Setting::Switch(true));
        assert_eq!(setting("Cap=No"), Setting::Switch(false));
        assert_eq!(setting("Height=3000"), Setting::Number("3000"));
        assert_eq!(setting("Align=Centre"), Setting::Choice("Centre"));
        assert_eq!(setting("Undo"), Setting::Action);
    }

    #[test]
    fn an_options_name_reads_as_words() {
        assert_eq!(in_words("BaseOffset"), "Base offset");
        assert_eq!(in_words("Height"), "Height");
        assert_eq!(in_words("Make2D"), "Make2D");
        assert_eq!(in_words("BothSides"), "Both sides");
        assert_eq!(in_words("OnSrf"), "On srf");
    }
}
