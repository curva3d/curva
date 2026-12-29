//! The keys of one frame that finish a line, read in their order: each Enter answers the running
//! command with the line as it stands at that moment, and text typed after it starts the next
//! line in the same frame. Editing the line (typing at the caret, Backspace, Delete, a selection
//! replaced, a paste) is done here too, at the caret, so it is the same as the text field's.
//! A frame with no Enter and no line break in a paste is left to the text field as it was.

use crate::egui;

/// The line being typed: its text and the caret (`start`) with the other end of a selection
/// (`end`), as character positions.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line {
    pub(crate) text: String,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

impl Line {
    pub(crate) fn new(text: &str, start: usize, end: usize) -> Self {
        let len = text.chars().count();
        Self {
            text: text.to_owned(),
            start: start.min(len),
            end: end.min(len),
        }
    }

    /// Replaces the selection (or nothing, at the caret) with `inserted`.
    fn insert(&mut self, inserted: &str) {
        let (from, to) = self.selection();
        let mut chars: Vec<char> = self.text.chars().collect();
        chars.splice(from..to, inserted.chars());
        self.text = chars.into_iter().collect();
        let caret = from + inserted.chars().count();
        self.start = caret;
        self.end = caret;
    }

    /// Removes the selection, or the character before the caret.
    fn backspace(&mut self) {
        if self.start == self.end {
            if self.start == 0 {
                return;
            }
            self.start -= 1;
            self.end = self.start;
            self.delete_from(self.start, self.start + 1);
        } else {
            self.insert("");
        }
    }

    /// Removes the selection, or the character after the caret.
    fn delete(&mut self) {
        if self.start == self.end {
            self.delete_from(self.start, self.start + 1);
        } else {
            self.insert("");
        }
    }

    fn delete_from(&mut self, from: usize, to: usize) {
        let mut chars: Vec<char> = self.text.chars().collect();
        let to = to.min(chars.len());
        if from < to {
            chars.drain(from..to);
        }
        self.text = chars.into_iter().collect();
    }

    fn selection(&self) -> (usize, usize) {
        (self.start.min(self.end), self.start.max(self.end))
    }
}

/// What a frame's finishing keys did: the lines the Enters finished, in order, and the line left
/// being typed.
#[derive(Debug, PartialEq)]
pub(crate) struct Typing {
    pub(crate) lines: Vec<String>,
    pub(crate) line: Line,
}

/// Whether the frame has a key this reader takes: an Enter, or a paste with a line break.
pub(crate) fn takes(events: &[egui::Event]) -> bool {
    events.iter().any(|event| match event {
        egui::Event::Key {
            key: egui::Key::Enter,
            pressed: true,
            ..
        } => true,
        egui::Event::Paste(text) => text.contains('\n'),
        _ => false,
    })
}

/// Reads the frame's typing into `line`, in order, and removes the keys it took from `events`.
/// Text, Backspace, Delete, paste and Enter are taken; the rest stays for the text field.
pub(crate) fn read(events: &mut Vec<egui::Event>, mut line: Line) -> Typing {
    let mut lines = Vec::new();
    let mut kept = Vec::with_capacity(events.len());
    for event in events.drain(..) {
        match event {
            egui::Event::Text(text) => line.insert(&text),
            egui::Event::Paste(text) => {
                let mut parts = text.split('\n').peekable();
                while let Some(part) = parts.next() {
                    line.insert(part.trim_end_matches('\r'));
                    if parts.peek().is_some() {
                        lines.push(std::mem::take(&mut line.text));
                        line.start = 0;
                        line.end = 0;
                    }
                }
            }
            egui::Event::Key {
                key: egui::Key::Enter,
                pressed: true,
                ..
            } => {
                lines.push(std::mem::take(&mut line.text));
                line.start = 0;
                line.end = 0;
            }
            egui::Event::Key {
                key: egui::Key::Backspace,
                pressed: true,
                ..
            } => line.backspace(),
            egui::Event::Key {
                key: egui::Key::Delete,
                pressed: true,
                ..
            } => line.delete(),
            other => kept.push(other),
        }
    }
    *events = kept;
    Typing { lines, line }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> egui::Event {
        egui::Event::Text(s.to_owned())
    }

    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn at_end(text: &str) -> Line {
        let n = text.chars().count();
        Line::new(text, n, n)
    }

    #[test]
    fn two_lines_typed_with_their_enters_in_one_frame_are_both_taken() {
        let mut events = vec![
            text("0,0"),
            key(egui::Key::Enter),
            text("5,0"),
            key(egui::Key::Enter),
        ];
        let typing = read(&mut events, at_end(""));
        assert_eq!(typing.lines, ["0,0", "5,0"]);
        assert_eq!(typing.line.text, "");
        assert!(events.is_empty());
    }

    #[test]
    fn text_after_an_enter_in_the_same_frame_starts_the_next_line() {
        let mut events = vec![text("3000"), key(egui::Key::Enter), text("abc")];
        let typing = read(&mut events, at_end(""));
        assert_eq!(typing.lines, ["3000"]);
        assert_eq!(typing.line.text, "abc");
    }

    #[test]
    fn two_enters_finish_a_line_and_then_repeat_the_last_command() {
        // The second Enter is an empty line, which repeats the last command as it does today.
        let mut events = vec![key(egui::Key::Enter), key(egui::Key::Enter)];
        let typing = read(&mut events, at_end("3000"));
        assert_eq!(typing.lines, ["3000", ""]);
        assert_eq!(typing.line.text, "");
    }

    #[test]
    fn an_enter_then_escape_leaves_the_escape_for_the_frame() {
        let mut events = vec![key(egui::Key::Enter), key(egui::Key::Escape)];
        let typing = read(&mut events, at_end("abc"));
        assert_eq!(typing.lines, ["abc"]);
        assert!(matches!(
            events.as_slice(),
            [egui::Event::Key {
                key: egui::Key::Escape,
                ..
            }]
        ));
    }

    #[test]
    fn pasted_lines_each_finish_a_line_and_the_last_part_is_typed() {
        let typing = read(
            &mut vec![egui::Event::Paste("1,0\n2,0".to_owned())],
            at_end(""),
        );
        assert_eq!(typing.lines, ["1,0"]);
        assert_eq!(typing.line.text, "2,0");
        let typing = read(
            &mut vec![egui::Event::Paste("1,0\r\n2,0\n".to_owned())],
            at_end(""),
        );
        assert_eq!(typing.lines, ["1,0", "2,0"]);
        assert_eq!(typing.line.text, "");
    }

    #[test]
    fn typing_goes_in_at_the_caret_not_at_the_end() {
        // "1,000" with the caret after the "1": typing "2" with an Enter after makes "12,000"
        // and the line is finished with that text.
        let mut events = vec![text("2"), key(egui::Key::Enter)];
        let typing = read(&mut events, Line::new("1,000", 1, 1));
        assert_eq!(typing.lines, ["12,000"]);
    }

    #[test]
    fn backspace_and_delete_work_at_the_caret() {
        let mut events = vec![key(egui::Key::Backspace), key(egui::Key::Enter)];
        // Caret after the "5" of "12,500": Backspace removes the "5".
        let typing = read(&mut events, Line::new("12,500", 4, 4));
        assert_eq!(typing.lines, ["12,00"]);
        let mut events = vec![key(egui::Key::Delete), key(egui::Key::Enter)];
        // Caret before the "5": Delete removes the "5".
        let typing = read(&mut events, Line::new("12,500", 3, 3));
        assert_eq!(typing.lines, ["12,00"]);
    }

    #[test]
    fn a_selection_is_replaced_by_typing_and_removed_by_backspace() {
        let mut events = vec![text("7"), key(egui::Key::Enter)];
        let typing = read(&mut events, Line::new("1,000", 0, 5));
        assert_eq!(typing.lines, ["7"]);
        let mut events = vec![key(egui::Key::Backspace), key(egui::Key::Enter)];
        let typing = read(&mut events, Line::new("1,000", 2, 5));
        assert_eq!(typing.lines, ["1,"]);
    }

    #[test]
    fn a_paste_with_a_selection_replaces_it_and_its_lines_finish() {
        let mut events = vec![egui::Event::Paste("3,0\n".to_owned())];
        let typing = read(&mut events, Line::new("1,000", 0, 5));
        assert_eq!(typing.lines, ["3,0"]);
        assert_eq!(typing.line.text, "");
    }

    #[test]
    fn accented_letters_from_a_dead_key_or_an_input_method_are_text() {
        // é, ç and ã arrive as text events of their own; the caret counts characters, not bytes.
        let mut events = vec![text("é"), text("ç"), text("ã"), key(egui::Key::Enter)];
        let typing = read(&mut events, at_end("pa"));
        assert_eq!(typing.lines, ["paéçã"]);
    }

    #[test]
    fn keys_the_field_handles_are_left_for_it() {
        let mut events = vec![key(egui::Key::ArrowLeft), key(egui::Key::Tab)];
        let typing = read(&mut events, at_end("abc"));
        assert!(typing.lines.is_empty());
        assert_eq!(typing.line.text, "abc");
        assert_eq!(events.len(), 2);
    }

    #[test]
    fn a_frame_with_no_enter_or_line_break_is_not_taken() {
        assert!(!takes(&[text("0,0"), key(egui::Key::ArrowLeft)]));
        assert!(!takes(&[egui::Event::Paste("one line".to_owned())]));
        assert!(takes(&[text("0"), key(egui::Key::Enter)]));
        assert!(takes(&[egui::Event::Paste("a\nb".to_owned())]));
    }
}
