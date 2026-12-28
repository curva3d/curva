//! `NorthArrow`: a north arrow on a sheet, turned by the project's north and by the detail it sits beside. It is worked
//! out each time it is drawn, so it follows the `North` text and the detail's turn, as the scale bar follows the scale.

use crate::commands::annotate::text::usual_height;
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::sheet::NorthArrow as Arrow;
use curva_kernel::{Curve, Point};

/// The running command: asks where the arrow's base goes, on an open sheet.
#[derive(Default)]
pub struct NorthArrow;

/// The detail the arrow sits beside: the one on the open sheet whose frame's centre is nearest the point, if it has one.
fn nearest_detail(doc: &Document, at: Point) -> Option<u64> {
    let layout = doc.layout(doc.space()?)?;
    layout
        .details
        .iter()
        .filter_map(|d| {
            let object = doc.state().objects.iter().find(|o| o.id == d.frame)?;
            let (low, high) = object.shape.bounds()?;
            let centre = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
            let distance = (centre[0] - at[0]).powi(2) + (centre[1] - at[1]).powi(2);
            Some((distance, d.frame))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, frame)| frame)
}

impl NorthArrow {
    fn arrow(&self, doc: &Document, at: Point) -> Arrow {
        let [x, y] = doc.work_plane();
        Arrow {
            at: Text {
                columns: Vec::new(),
                heading_rows: 0,
                total_rows: 0,
                content: String::new(),
                origin: at,
                x,
                y,
                height: usual_height(doc),
                font: None,
                align: TextAlign::Left,
                style: doc.current_annotation_style(),
            },
            detail: nearest_detail(doc, at),
        }
    }
}

impl Command for NorthArrow {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if doc.space().is_none() {
            return Step::Failed(Message::new("error.sheet_only"));
        }
        match answer {
            None => Step::Ask(Request::new("prompt.northarrow.place", Kind::Point)),
            Some(Answer::Point(at)) => {
                let arrow = self.arrow(doc, at);
                doc.add_annotation(Annotation::NorthArrow(arrow));
                Step::Done(Some(Message::new("done.northarrow")))
            }
            Some(_) => unexpected(),
        }
    }

    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let Some(at) = live.cursor else {
            return Vec::new();
        };
        let arrow = Annotation::NorthArrow(self.arrow(doc, at));
        curva_document::shape::annotation_drawing_on_sheets(
            &arrow,
            doc.state(),
            doc.space(),
            &doc.sheets_as_drawn(),
        )
        .lines
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::{Document, Shape};

    #[test]
    fn a_north_arrow_is_placed_on_the_sheet() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        run(&mut doc, &["NorthArrow", "30,30"]);
        assert!(
            doc.state()
                .objects
                .iter()
                .any(|o| matches!(o.shape, Shape::Annotation(Annotation::NorthArrow(_))))
        );
    }

    #[test]
    fn a_north_arrow_needs_a_sheet() {
        let mut doc = Document::default();
        run(&mut doc, &["NorthArrow", "30,30"]);
        assert!(doc.state().objects.is_empty());
    }
}
