//! The keys of one frame, read in their order: text, Backspace, paste and Enter each act on the
//! line as it stands at that moment. A frame with "0,0", Enter, "5,0", Enter gives two lines, and
//! text after an Enter in the same frame starts the next line, so fast typing loses nothing.

use crate::egui;

/// Reads the frame's typed keys into `typed`, in order, and returns the lines an Enter finished
/// (the one before each Enter, which may be empty). What is left after the last Enter stays in
/// `typed`. Keys that are not typing (Escape, arrows, releases) stay in `events` for the rest of
/// the frame.
pub(crate) fn read_lines(events: &mut Vec<egui::Event>, typed: &mut String) -> Vec<String> {
    let mut lines = Vec::new();
    let mut kept = Vec::with_capacity(events.len());
    for event in events.drain(..) {
        match event {
            egui::Event::Text(text) => typed.push_str(&text),
            egui::Event::Paste(text) => paste(&text, typed, &mut lines),
            egui::Event::Key {
                key: egui::Key::Enter,
                pressed: true,
                ..
            } => lines.push(std::mem::take(typed)),
            egui::Event::Key {
                key: egui::Key::Backspace,
                pressed: true,
                ..
            } => {
                typed.pop();
            }
            other => kept.push(other),
        }
    }
    *events = kept;
    lines
}

/// Pasted text: each line break finishes a line (a Windows break's return is dropped); the last
/// part stays as the line being typed.
fn paste(text: &str, typed: &mut String, lines: &mut Vec<String>) {
    let mut parts = text.split('\n').peekable();
    while let Some(part) = parts.next() {
        typed.push_str(part.trim_end_matches('\r'));
        if parts.peek().is_some() {
            lines.push(std::mem::take(typed));
        }
    }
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

    #[test]
    fn two_lines_typed_with_their_enters_in_one_frame_are_both_taken() {
        let mut typed = String::new();
        let mut events = vec![
            text("0,0"),
            key(egui::Key::Enter),
            text("5,0"),
            key(egui::Key::Enter),
        ];
        assert_eq!(read_lines(&mut events, &mut typed), ["0,0", "5,0"]);
        assert_eq!(typed, "");
        assert!(events.is_empty());
    }

    #[test]
    fn text_after_an_enter_in_the_same_frame_starts_the_next_line() {
        let mut typed = String::new();
        let mut events = vec![text("3000"), key(egui::Key::Enter), text("abc")];
        assert_eq!(read_lines(&mut events, &mut typed), ["3000"]);
        assert_eq!(typed, "abc");
    }

    #[test]
    fn two_enters_finish_a_line_and_then_repeat_the_last_command() {
        // The second Enter is an empty line, which repeats the last command as it does today.
        let mut typed = "3000".to_owned();
        let mut events = vec![key(egui::Key::Enter), key(egui::Key::Enter)];
        assert_eq!(read_lines(&mut events, &mut typed), ["3000", ""]);
        assert_eq!(typed, "");
    }

    #[test]
    fn an_enter_then_escape_leaves_the_escape_for_the_frame() {
        let mut typed = "abc".to_owned();
        let mut events = vec![key(egui::Key::Enter), key(egui::Key::Escape)];
        assert_eq!(read_lines(&mut events, &mut typed), ["abc"]);
        assert_eq!(events.len(), 1);
        assert!(matches!(
            events[0],
            egui::Event::Key {
                key: egui::Key::Escape,
                ..
            }
        ));
    }

    #[test]
    fn pasted_lines_each_finish_a_line_and_the_last_part_is_typed() {
        let mut typed = String::new();
        let mut events = vec![egui::Event::Paste("1,0\n2,0".to_owned())];
        assert_eq!(read_lines(&mut events, &mut typed), ["1,0"]);
        assert_eq!(typed, "2,0");
        let mut events = vec![egui::Event::Paste("1,0\r\n2,0\n".to_owned())];
        let mut typed = String::new();
        assert_eq!(read_lines(&mut events, &mut typed), ["1,0", "2,0"]);
        assert_eq!(typed, "");
    }

    #[test]
    fn backspace_takes_back_the_last_letter_before_the_next_one() {
        let mut typed = String::new();
        let mut events = vec![text("12"), key(egui::Key::Backspace), text("5")];
        assert!(read_lines(&mut events, &mut typed).is_empty());
        assert_eq!(typed, "15");
    }
}
