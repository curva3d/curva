//! Macros as text: several commands or answers typed or pasted at once, as in Rhino's macros. The
//! words `Enter` and `Pause` are steps of their own, a line starting with `-` runs a command with
//! no dialog, and a line starting with `'` runs a transparent command inside a running one. Lines
//! are split at those words only; the rest of each line is left as typed. Plain functions: the
//! processor runs the steps and stops at the first refused answer.

/// One step of a macro.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// A line as the command line takes it: a command, or an answer.
    Line(String),
    /// Enter, an empty answer.
    Enter,
    /// Pause, to wait for a pick.
    Pause,
    /// A command run without its dialog, from a line starting with `-`.
    NoDialog(String),
    /// A transparent command, from a line starting with `'`.
    Transparent(String),
}

/// The steps of a macro text, in order. Empty lines are left out.
#[must_use]
pub fn steps(text: &str) -> Vec<Step> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut words: Vec<&str> = Vec::new();
        for word in line.split_whitespace() {
            if word.eq_ignore_ascii_case("enter") || word.eq_ignore_ascii_case("pause") {
                flush(&mut words, &mut out);
                out.push(if word.eq_ignore_ascii_case("enter") {
                    Step::Enter
                } else {
                    Step::Pause
                });
            } else {
                words.push(word);
            }
        }
        flush(&mut words, &mut out);
    }
    out
}

/// Turns the words collected so far into one step, and empties them.
fn flush(words: &mut Vec<&str>, out: &mut Vec<Step>) {
    if words.is_empty() {
        return;
    }
    let line = words.join(" ");
    words.clear();
    out.push(match line.strip_prefix('-') {
        Some(rest) => Step::NoDialog(rest.to_owned()),
        None => match line.strip_prefix('\'') {
            Some(rest) => Step::Transparent(rest.to_owned()),
            None => Step::Line(line),
        },
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> Step {
        Step::Line(text.to_owned())
    }

    #[test]
    fn a_line_of_several_answers_stays_one_step() {
        assert_eq!(steps("Box 0,0 5,5 3"), [line("Box 0,0 5,5 3")]);
    }

    #[test]
    fn enter_and_pause_are_steps_of_their_own() {
        assert_eq!(
            steps("Line 0,0 Enter 1,0\nPause\nenter"),
            [
                line("Line 0,0"),
                Step::Enter,
                line("1,0"),
                Step::Pause,
                Step::Enter
            ]
        );
    }

    #[test]
    fn a_dash_runs_without_a_dialog_and_an_apostrophe_transparently() {
        assert_eq!(
            steps("-Box\n'Zoom"),
            [
                Step::NoDialog("Box".to_owned()),
                Step::Transparent("Zoom".to_owned())
            ]
        );
    }

    #[test]
    fn empty_lines_are_left_out() {
        assert_eq!(steps("\n  \nCircle\n"), [line("Circle")]);
        assert!(steps("").is_empty());
    }
}
