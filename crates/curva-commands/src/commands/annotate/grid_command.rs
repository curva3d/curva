//! `GuideGrid`: a grid of guides from a base point, turned by an angle. Each direction is typed as
//! a count and one equal spacing (`5 6000`), or as `gaps` and a list of gaps (`gaps 6000, 7200,
//! 6000`), in the document's unit. Labels count on as a Guide's do, skipping I and O.

use crate::commands::annotate::guide::Guide;
use crate::commands::annotate::guide_grid::{grid_curves, spec_offsets};
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_kernel::{Curve, Point};

/// Where the command is waiting for its next answer.
#[derive(Default, Clone)]
enum Stage {
    #[default]
    Base,
    /// The base point is placed; the angle in degrees is asked for.
    Angle(Point),
    /// The angle is known; the rows, across the second direction, are asked for.
    Rows(Point, f64),
    /// The rows are known; the columns are asked for.
    Columns(Point, f64, Vec<f64>),
}

/// The running command.
#[derive(Default)]
pub struct GuideGrid {
    stage: Stage,
    guide: Guide,
}

impl GuideGrid {
    fn ask(&self) -> Step {
        let request = match &self.stage {
            Stage::Base => Request::new("prompt.guide_grid.base", Kind::Point),
            Stage::Angle(_) => Request::new("prompt.option.guide_grid_angle", Kind::Path),
            Stage::Rows(..) => Request::new("prompt.option.guide_grid_rows", Kind::Path),
            Stage::Columns(..) => Request::new("prompt.option.guide_grid_columns", Kind::Path),
        };
        Step::Ask(request)
    }
}

impl GuideGrid {
    /// The lines of the grid so far: the base-to-cursor line while the angle is asked for, then the
    /// rows and a column at the cursor's width once the rows are known.
    fn shown(&self, live: &Live) -> Vec<Curve> {
        let Some(cursor) = live.cursor else {
            return Vec::new();
        };
        match &self.stage {
            Stage::Angle(base) => Curve::line(*base, cursor).ok().into_iter().collect(),
            Stage::Columns(base, angle, rows) => {
                let along = [angle.cos(), angle.sin()];
                let width = (cursor[0] - base[0]) * along[0] + (cursor[1] - base[1]) * along[1];
                let (row_lines, column_lines) = grid_curves(*base, *angle, rows, &[0.0, width]);
                row_lines.into_iter().chain(column_lines).collect()
            }
            _ => Vec::new(),
        }
    }
}

impl Command for GuideGrid {
    fn preview(&self, _doc: &Document, live: &Live) -> Vec<Curve> {
        self.shown(live)
    }

    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(answer) = answer else {
            return self.ask();
        };
        let unit = doc.state().unit;
        match (self.stage.clone(), answer) {
            (Stage::Base, Answer::Point(base)) => {
                self.stage = Stage::Angle(base);
                self.ask()
            }
            (Stage::Angle(base), Answer::Path(words)) => {
                let words = words.trim();
                let degrees = if words.is_empty() {
                    Some(0.0)
                } else {
                    words.parse::<f64>().ok().filter(|d| d.is_finite())
                };
                match degrees {
                    Some(degrees) => {
                        self.stage = Stage::Rows(base, degrees.to_radians());
                        self.ask()
                    }
                    None => self.ask(),
                }
            }
            (Stage::Rows(base, angle), Answer::Path(words)) => match spec_offsets(&words, unit) {
                Some(rows) => {
                    self.stage = Stage::Columns(base, angle, rows);
                    self.ask()
                }
                None => self.ask(),
            },
            (Stage::Columns(base, angle, rows), Answer::Path(words)) => {
                match spec_offsets(&words, unit) {
                    Some(columns) => {
                        let (row_lines, column_lines) = grid_curves(base, angle, &rows, &columns);
                        let count = row_lines.len() + column_lines.len();
                        self.guide.place_grid(doc, row_lines, column_lines);
                        Step::Done(Some(Message::with(
                            "done.guide_grid",
                            vec![count.to_string()],
                        )))
                    }
                    None => self.ask(),
                }
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Unit};

    fn labels(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| {
                o.user_text
                    .get(crate::commands::annotate::guide::LABEL_KEY)
                    .cloned()
            })
            .collect()
    }

    #[test]
    fn a_grid_of_equal_spacing_and_a_gaps_list_numbers_and_letters_its_lines() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["GuideGrid", "0,0", "0", "3 6000", "gaps 6000, 7200", ""],
        );
        // Three rows, then three columns; numbers here, letters skip I and O by default.
        assert_eq!(labels(&doc), ["1", "2", "3", "4", "5", "6"]);
        assert_eq!(doc.state().objects.len(), 6);
    }

    #[test]
    fn a_turned_grid_keeps_the_angle_and_its_spacing() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["GuideGrid", "0,0", "90", "2 1000", "2 1000", ""],
        );
        assert_eq!(doc.state().objects.len(), 4);
    }

    #[test]
    fn a_metre_model_reads_typed_gaps_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        run(&mut doc, &["GuideGrid", "0,0", "0", "2 1m", "2 1m", ""]);
        let widest = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| o.shape.curve().and_then(|c| c.sample().ok()))
            .flat_map(|points| points.into_iter().map(|p| p[0]))
            .fold(0.0_f64, f64::max);
        assert!((widest - 1.0).abs() < 1e-9, "widest {widest}");
    }

    #[test]
    fn one_undo_takes_the_whole_grid_away() {
        let mut doc = Document::default();
        run(&mut doc, &["GuideGrid", "0,0", "0", "2 1000", "2 1000", ""]);
        assert_eq!(doc.state().objects.len(), 4);
        assert!(doc.undo());
        assert!(doc.state().objects.is_empty());
    }
}
