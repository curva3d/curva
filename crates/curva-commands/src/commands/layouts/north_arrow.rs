//! `NorthArrow`: a north arrow for a detail on a sheet. Pick a point in the detail it points for,
//! then where its base goes. Model north is turned to the way the detail looks, and the arrow
//! follows that look by itself.

use super::line_up_details::detail_at;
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
        let mut steps = vec![StepDef::point("prompt.northarrow.detail")];
        if !cx.values.is_empty() {
            steps.push(StepDef::point("prompt.northarrow.place"));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(pick), Some(place)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
        ) else {
            return Ok(Made::default());
        };
        let Some((_, frame, _)) = detail_at(cx.doc, pick) else {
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

    #[test]
    fn a_north_arrow_is_refused_on_a_section() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", "Detail", "20,20", "220,160"]);
        let frame = doc.state().layouts[0].details[0].frame;
        doc.change_detail(frame, |d| d.projection = "Front".to_owned());
        run(&mut doc, &["NorthArrow", "50,50", "200,30"]);
        let placed = doc
            .state()
            .objects
            .iter()
            .any(|o| matches!(&o.shape, Shape::Annotation(Annotation::NorthArrow(_))));
        assert!(!placed, "a section takes no north arrow");
    }
}
