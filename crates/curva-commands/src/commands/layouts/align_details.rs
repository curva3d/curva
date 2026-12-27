//! `AlignDetails`: lines a point in one sheet detail up with a point in another on the same sheet. The
//! first point picks the detail that stays; the second picks the detail that moves. Typed `Horizontal`,
//! `Vertical` or `Both` moves it along that axis only; otherwise the nearer axis moves. One undo step.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::layouts::Alignment;

const HORIZONTAL: &str = "Horizontal";
const VERTICAL: &str = "Vertical";
const BOTH: &str = "Both";

/// The running command: the way it moves, and the first point with the detail it is on.
#[derive(Default)]
pub struct AlignDetails {
    mode: Option<Alignment>,
    first: Option<(u64, [f64; 2])>,
}

impl Command for AlignDetails {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(sheet) = doc.space() else {
            return Step::Failed(Message::new("error.detail_no_layout"));
        };
        match (self.first, answer) {
            (None, None) => Step::Failed(Message::new("error.align_need_point")),
            (None, Some(Answer::Option(word))) if self.mode.is_none() => match mode_named(word) {
                Some(mode) => {
                    self.mode = Some(mode);
                    self.ask_first()
                }
                None => unexpected(),
            },
            (None, Some(Answer::Point(p))) => {
                let at = [p[0], p[1]];
                match detail_at(doc, sheet, at) {
                    Some(frame) => {
                        self.first = Some((frame, at));
                        Step::Ask(Request::new("prompt.align.second", Kind::Point))
                    }
                    None => Step::Failed(Message::new("error.align_no_detail")),
                }
            }
            (None, _) => self.ask_first(),
            (Some(_), None) => Step::Failed(Message::new("error.align_need_point")),
            (Some((fixed, fixed_at)), Some(Answer::Point(p))) => {
                let at = [p[0], p[1]];
                let Some(moving) = detail_at(doc, sheet, at) else {
                    return Step::Failed(Message::new("error.align_no_detail"));
                };
                if moving == fixed {
                    return Step::Failed(Message::new("error.align_same_detail"));
                }
                let mode = self.mode.unwrap_or(Alignment::Nearer);
                match doc.align_details(moving, at, fixed, fixed_at, mode) {
                    Some(_) => Step::Done(Some(Message::new("done.align_details"))),
                    None => Step::Failed(Message::new("error.align_no_detail")),
                }
            }
            (Some(_), _) => unexpected(),
        }
    }
}

impl AlignDetails {
    /// Asks for the first point, with the three ways it can move offered as options.
    fn ask_first(&self) -> Step {
        Step::Ask(Request {
            options: vec![HORIZONTAL, VERTICAL, BOTH],
            option_labels: Vec::new(),
            ..Request::new("prompt.align.first", Kind::Point)
        })
    }
}

/// The way a typed option moves the detail, if it is one of the three.
fn mode_named(word: &str) -> Option<Alignment> {
    match word {
        HORIZONTAL => Some(Alignment::Horizontal),
        VERTICAL => Some(Alignment::Vertical),
        BOTH => Some(Alignment::Both),
        _ => None,
    }
}

/// The detail on `sheet` whose frame holds `at`, by its frame.
fn detail_at(doc: &Document, sheet: u64, at: [f64; 2]) -> Option<u64> {
    doc.details_on(sheet)
        .into_iter()
        .find(|(_, [low, high])| {
            at[0] >= low[0] && at[0] <= high[0] && at[1] >= low[1] && at[1] <= high[1]
        })
        .map(|(detail, _)| detail.frame)
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::layouts::{Detail, paper_size};
    use curva_kernel::Curve;

    fn rectangle(x: f64, y: f64) -> Curve {
        Curve::polyline(
            vec![
                [x, y, 0.0],
                [x + 100.0, y, 0.0],
                [x + 100.0, y + 50.0, 0.0],
                [x, y + 50.0, 0.0],
            ],
            true,
        )
        .unwrap()
    }

    /// An A3 sheet with two details: one at (20, 30) and one at (200, 90), both 100 by 50.
    fn sheet_with_two_details() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let a = doc.add(rectangle(20.0, 30.0));
        let b = doc.add(rectangle(200.0, 90.0));
        for frame in [a, b] {
            doc.add_detail(
                sheet,
                Detail {
                    frame,
                    projection: "Top".to_owned(),
                    target: [0.0; 3],
                    distance: 40.0,
                    scale: Some(0.02),
                    display: "Wireframe".to_owned(),
                    locked: false,
                    hidden_layers: Vec::new(),
                    look: None,
                },
            );
        }
        (doc, sheet, a, b)
    }

    fn low_corner(doc: &Document, sheet: u64, frame: u64) -> [f64; 2] {
        doc.details_on(sheet)
            .into_iter()
            .find(|(d, _)| d.frame == frame)
            .map(|(_, [low, _])| low)
            .unwrap()
    }

    #[test]
    fn a_typed_both_lines_the_second_detail_up_with_the_first() {
        let (mut doc, sheet, _, b) = sheet_with_two_details();
        // The first point is the lower left corner of detail A, and the second is a point inside detail B.
        run(&mut doc, &["AlignDetails", "Both", "20,30", "200,100"]);
        assert_eq!(low_corner(&doc, sheet, b), [20.0, 20.0]);
    }

    #[test]
    fn a_point_off_every_detail_or_on_the_same_one_changes_nothing() {
        let (mut doc, sheet, _, b) = sheet_with_two_details();
        run(&mut doc, &["AlignDetails", "Both", "500,500"]);
        run(&mut doc, &["AlignDetails", "Both", "20,30", "25,35"]);
        assert_eq!(low_corner(&doc, sheet, b), [200.0, 90.0]);
    }
}
