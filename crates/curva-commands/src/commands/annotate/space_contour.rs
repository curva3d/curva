//! `SpaceSetContour`: a closed curve picked becomes the outline of a room picked (a space made earlier). The room keeps
//! its label and its holes; its area follows the curve. A curve that is not closed, or whose outline would cross
//! itself, is refused with its reason and the room keeps its last outline.

use crate::Message;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::space_edit::{crosses, holes_fit};

/// The recipe.
#[derive(Default)]
pub struct SpaceSetContour;

impl Recipe for SpaceSetContour {
    const NAME: &'static str = "spacesetcontour";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.spacecontour.room")];
        if !cx.values.is_empty() {
            steps.push(StepDef::objects("prompt.spacecontour.curve"));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(rooms)), Some(Value::Objects(curves))) =
            (cx.values.first(), cx.values.get(1))
        else {
            return Ok(Made::default());
        };
        let mut made = Made::default();
        let Some(room) = rooms
            .iter()
            .copied()
            .find(|id| cx.doc.room_outline(*id).is_some())
        else {
            made.message = Some(Message::new("warn.room.no_outline"));
            return Ok(made);
        };
        let Some(curve) = curves.first().copied() else {
            return Ok(made);
        };
        let closed = cx
            .doc
            .state()
            .object(curve)
            .and_then(|o| o.shape.curve())
            .and_then(|c| c.is_closed().ok())
            == Some(true);
        if !closed {
            made.message = Some(Message::new("warn.room.not_closed"));
            return Ok(made);
        }
        let mut points = cx
            .doc
            .state()
            .object(curve)
            .and_then(|o| o.shape.curve())
            .and_then(|c| c.sample().ok())
            .unwrap_or_default();
        let reach = curva_document::follows_walls::reach_for(cx.doc.state().unit.millimetres());
        curva_document::space_edit::without_closing_point(&mut points, reach);
        if !holes_fit(&points, &cx.doc.holes_of_room(room)) {
            made.message = Some(Message::new("warn.room.hole_out"));
            return Ok(made);
        }
        if crosses(&points) {
            made.message = Some(Message::new("warn.room.crosses"));
            return Ok(made);
        }
        made.edits.push(Edit::RoomContour(room, curve));
        Ok(made)
    }
}
