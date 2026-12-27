//! `Grid`: sets the file's grid snap step, the drawn grid's spacing and how often a major line
//! comes. A spacing of 0 puts the spacing back to automatic, spaced by how far away the view is.
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

const SNAP: &str = "Snap";
const SPACING: &str = "Spacing";
const MAJOR: &str = "MajorLines";

/// The running command: the option chosen, until its number is answered.
#[derive(Default)]
pub struct Grid {
    option: Option<&'static str>,
}

fn prompt_for(option: &str) -> &'static str {
    match option {
        SNAP => "prompt.grid.snap",
        SPACING => "prompt.grid.spacing",
        _ => "prompt.grid.major",
    }
}

impl Command for Grid {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(option) = self.option else {
            return match answer {
                None => Step::Ask(Request {
                    options: vec![SNAP, SPACING, MAJOR],
                    ..Request::new("prompt.grid.option", Kind::Choice)
                }),
                Some(Answer::Option(word @ (SNAP | SPACING | MAJOR))) => {
                    self.option = Some(word);
                    Step::Ask(Request::new(prompt_for(word), Kind::Number))
                }
                _ => unexpected(),
            };
        };
        let Some(Answer::Number(value)) = answer else {
            return unexpected();
        };
        let (snap, spacing, major) = {
            let state = doc.state();
            (state.grid_snap, state.grid_spacing, state.grid_major)
        };
        match option {
            SNAP if value > 0.0 => doc.set_grid(Some(value), spacing, major),
            // Zero gives the automatic spacing back.
            SPACING if value >= 0.0 => {
                doc.set_grid(snap, (value > 0.0).then_some(value), major);
            }
            MAJOR if (1.0..=1000.0).contains(&value) => {
                #[allow(clippy::cast_possible_truncation)] // Between 1 and 1000 here.
                let lines = value.round() as i32;
                doc.set_grid(snap, spacing, Some(lines));
            }
            _ => return Step::Failed(Message::new("error.bad_distance")),
        }
        Step::Done(Some(Message::with(
            "done.grid.set",
            vec![option.to_owned(), value.to_string()],
        )))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn the_snap_step_is_kept_in_the_file() {
        let mut doc = Document::default();
        run(&mut doc, &["grid", "snap", "250"]);
        assert_eq!(doc.state().grid_snap, Some(250.0));
    }

    #[test]
    fn a_spacing_of_zero_is_automatic_again() {
        let mut doc = Document::default();
        run(&mut doc, &["grid", "spacing", "500"]);
        assert_eq!(doc.state().grid_spacing, Some(500.0));
        run(&mut doc, &["grid", "spacing", "0"]);
        assert_eq!(doc.state().grid_spacing, None);
    }

    #[test]
    fn major_lines_are_a_whole_count() {
        let mut doc = Document::default();
        run(&mut doc, &["grid", "majorlines", "5"]);
        assert_eq!(doc.state().grid_major, Some(5));
    }
}
