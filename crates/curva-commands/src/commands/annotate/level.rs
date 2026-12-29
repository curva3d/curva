//! `LevelMark`: pick points, and each gets a level mark that writes its height above the project
//! zero, with its sign (`+` above, `-` below), in the model's unit. The height is the point's own
//! Z, so a mark tied to an object follows the object when it moves; one mark after another until
//! Enter.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_document::annotation::{Annotation, LevelMark};

/// The running command.
#[derive(Default)]
pub struct Level {
    placed: usize,
}

impl Level {
    fn ask(&self) -> Step {
        Step::Ask(Request {
            allow_empty: self.placed > 0,
            ..Request::new("prompt.levelmark.point", Kind::Point)
        })
    }

    fn done(&self) -> Step {
        Step::Done(Some(Message::with(
            "done.levelmark",
            vec![self.placed.to_string()],
        )))
    }
}

impl Command for Level {
    /// The mark at the cursor, as it would be placed there, with its height.
    fn preview(&self, doc: &Document, live: &Live) -> Vec<curva_kernel::Curve> {
        let Some(at) = live.cursor else {
            return Vec::new();
        };
        let [x, y] = doc.work_plane();
        let style = doc.current_annotation_style();
        let mark = Annotation::Level(LevelMark {
            point: at,
            x,
            y,
            style,
        });
        curva_document::shape::annotation_drawing(&mark, doc.state(), doc.space()).lines
    }

    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => self.ask(),
            Some(Answer::Point(at)) => {
                let [x, y] = doc.work_plane();
                let tie = doc.pick_tie_at(at);
                let style = doc.current_annotation_style();
                let id = doc.add_annotation(Annotation::Level(LevelMark {
                    point: at,
                    x,
                    y,
                    style,
                }));
                doc.set_ties(id, vec![tie]);
                self.placed += 1;
                self.ask()
            }
            Some(Answer::Empty) if self.placed > 0 => self.done(),
            Some(_) => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::{Document, Shape};

    #[test]
    fn a_level_mark_reads_the_height_of_the_picked_point() {
        let mut doc = Document::default();
        run(&mut doc, &["LevelMark", "3000,0,3000", ""]);
        let Shape::Annotation(Annotation::Level(level)) = &doc.state().objects[0].shape else {
            panic!("not a level mark");
        };
        assert_eq!(level.point, [3000.0, 0.0, 3000.0]);
        assert!((level.height() - 3000.0).abs() < 1e-12);
    }

    #[test]
    fn the_preview_shows_the_mark_at_the_cursor_and_places_nothing() {
        let mut doc = Document::default();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "LevelMark");
        let shown = processor.preview(&doc, Some([3000.0, 0.0, 3000.0]), "");
        assert!(!shown.is_empty(), "the mark at the cursor shows");
        assert!(doc.state().objects.is_empty(), "a preview places nothing");
    }
}
