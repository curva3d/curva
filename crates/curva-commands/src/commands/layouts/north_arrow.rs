//! `NorthArrow`: a north arrow for a detail on a sheet. Pick a point in the detail it points for,
//! then where its base goes. Model north is turned to the way the detail looks, and the arrow
//! follows that look by itself.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::recipe::{Context, Made, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::sheet::{NorthArrow, detail_in, is_plan};

/// `NorthArrow`.
#[derive(Default)]
pub struct AddNorthArrow;

impl Recipe for AddNorthArrow {
    const NAME: &'static str = "northarrow";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // Both points are optional so that Enter reaches `make`, which says what is missing.
        let mut steps = vec![StepDef::point("prompt.northarrow.detail").optional()];
        if cx.values.first().and_then(Value::point).is_some() {
            steps.push(StepDef::point("prompt.northarrow.place").optional());
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(pick) = cx.values.first().and_then(Value::point) else {
            return Err(Message::new("error.northarrow_detail_missing"));
        };
        let Some(place) = cx.values.get(1).and_then(Value::point) else {
            return Err(Message::new("error.northarrow_place_missing"));
        };
        let Some(layout) = cx.doc.space() else {
            return Err(Message::new("error.northarrow_none"));
        };
        let Some((frame, _)) = cx.doc.detail_at(layout, [pick[0], pick[1]]) else {
            return Err(Message::new("error.northarrow_none"));
        };
        let Some(detail) = detail_in(cx.doc.state(), frame) else {
            return Err(Message::new("error.northarrow_none"));
        };
        if !is_plan(detail) {
            return Err(Message::new("error.northarrow_plan"));
        }
        let [x, y] = cx.plane();
        let arrow = NorthArrow {
            at: Text {
                content: String::new(),
                origin: place,
                x,
                y,
                height: usual_height(cx.doc),
                font: None,
                align: TextAlign::Left,
                style: cx.doc.current_annotation_style(),
                columns: Vec::new(),
                heading_rows: 0,
                total_rows: 0,
            },
            detail: frame,
        };
        Ok(Made {
            add: vec![Shape::Annotation(Annotation::NorthArrow(arrow))],
            message: Some(Message::new("done.northarrow")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::{Document, Shape};

    #[test]
    fn enter_without_a_point_says_which_point_is_missing() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", "Detail", "20,20", "220,160"]);
        let processor = run(&mut doc, &["NorthArrow", ""]);
        assert!(
            processor
                .log()
                .iter()
                .any(|line| line.contains("Pick the point in the detail")),
            "log: {:?}",
            processor.log()
        );
        assert!(
            doc.state()
                .objects
                .iter()
                .all(|o| !matches!(o.shape, Shape::Annotation(Annotation::NorthArrow(_))))
        );
    }

    #[test]
    fn a_north_arrow_belongs_to_the_detail_it_is_picked_in() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", "Detail", "20,20", "220,160"]);
        let frame = doc.state().layouts[0].details[0].frame;
        run(&mut doc, &["NorthArrow", "50,50", "200,30"]);
        let arrow = doc
            .state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::NorthArrow(a)) => Some(a.clone()),
                _ => None,
            })
            .expect("a north arrow");
        assert_eq!(arrow.detail, frame);
    }
}
