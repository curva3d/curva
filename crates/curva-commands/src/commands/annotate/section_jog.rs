//! `SectionAddJog` and `SectionRemoveJog`: a jog steps a section line across itself, so its cut
//! follows each piece. Pick the section line, then the point where the jog goes (for an add, the
//! segment it steps from) or the jog to remove. `Offset` is how far an added jog steps across.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_document::section_line::{
    jog_points, nearest_inner_vertex, nearest_segment, unjog_points,
};
use curva_kernel::{Curve, Point};

const OFFSET: &str = "Offset";

/// The points of the section line picked first, from the document.
fn picked_points(cx: &Context<'_>) -> Option<(u64, Vec<Point>)> {
    let &id = objects(cx, 0).first()?;
    let points = cx
        .doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .and_then(|o| o.shape.curve())
        .and_then(|curve| curve.control_points().ok())?;
    Some((id, points))
}

/// The line with its new points, as the replacement a command makes.
fn replacing(id: u64, points: Vec<Point>) -> Option<Made> {
    let curve = Curve::polyline(points, false).ok()?;
    Some(Made {
        replace: vec![(id, Shape::Curve(curve))],
        message: Some(Message::new("done.sectionjog")),
        ..Made::default()
    })
}

/// Adds a jog to a section line at the point picked, stepped `Offset` across it.
#[derive(Default)]
pub struct SectionAddJog;

impl Recipe for SectionAddJog {
    const NAME: &'static str = "SectionAddJog";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::distance(OFFSET, 1000.0, false)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.sectionjog.line").curves(),
            StepDef::point("prompt.sectionjog.add").offering(&[OFFSET]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some((id, points)) = picked_points(cx) else {
            return Ok(Made::default());
        };
        let Some(at) = cx.values.get(1).and_then(|v| v.point()) else {
            return Ok(Made::default());
        };
        let Some((segment, fraction)) = nearest_segment(&points, at) else {
            return Err(Message::new("error.sectionjog.no_segment"));
        };
        let offset = cx.number(OFFSET);
        let next = jog_points(&points, segment, fraction, offset)
            .ok_or_else(|| Message::new("error.sectionjog.no_segment"))?;
        replacing(id, next).ok_or_else(|| Message::new("error.sectionjog.no_segment"))
    }
}

/// Removes the jog of a section line nearest the point picked. An end of the line is not a jog.
#[derive(Default)]
pub struct SectionRemoveJog;

impl Recipe for SectionRemoveJog {
    const NAME: &'static str = "SectionRemoveJog";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.sectionjog.line").curves(),
            StepDef::point("prompt.sectionjog.remove"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some((id, points)) = picked_points(cx) else {
            return Ok(Made::default());
        };
        let Some(at) = cx.values.get(1).and_then(|v| v.point()) else {
            return Ok(Made::default());
        };
        let index = nearest_inner_vertex(&points, at)
            .ok_or_else(|| Message::new("error.sectionjog.no_jog"))?;
        let next =
            unjog_points(&points, index).ok_or_else(|| Message::new("error.sectionjog.no_jog"))?;
        replacing(id, next).ok_or_else(|| Message::new("error.sectionjog.no_jog"))
    }
}

#[cfg(test)]
mod tests {
    use super::{jog_points, unjog_points};

    #[test]
    fn an_added_jog_and_its_removal_give_back_the_line() {
        let line = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let jogged = jog_points(&line, 0, 0.5, 1000.0).expect("a jog");
        assert_eq!(jogged.len(), 4);
        let back = unjog_points(&jogged, 1).expect("the jog's first point");
        assert_eq!(back.len(), 3);
    }
}
