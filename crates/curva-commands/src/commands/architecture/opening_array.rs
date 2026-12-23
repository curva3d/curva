//! The `OpeningArray` command: copies of a door, window or opening along its own wall (VisualARQ
//! description 24). Copies that would not fit in the wall are left out and counted.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, Recipe, StepDef, Value};
use curva_architecture::builder::wall_near;
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Shape;
use curva_document::opo::{Host, PATH};
use curva_kernel::Point;

/// The length of a wall's path, in the model's unit.
fn length(cx: &Context<'_>, wall: u64) -> Option<f64> {
    let path: &Vec<Point> = cx.doc.opo_object(wall)?.inputs.get(PATH)?;
    Some(
        path.windows(2)
            .map(|pair| {
                let d = [0, 1, 2].map(|i| pair[1][i] - pair[0][i]);
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            })
            .sum(),
    )
}

/// `OpeningArray`: asks for openings, how many along the wall (the one picked included), and either
/// the distance between copies or a point where the last copy goes. The first opening picked is the one
/// copied; the others are left as they are.
#[derive(Default)]
pub struct OpeningArray;

impl Recipe for OpeningArray {
    const NAME: &'static str = "OpeningArray";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.openingarray.openings").at_least(1),
            StepDef::number("prompt.openingarray.count"),
            StepDef::point_or_number("prompt.openingarray.spacing"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let openings: Vec<u64> = objects(cx, 0)
            .iter()
            .copied()
            .filter(|&id| {
                cx.doc.opo_object(id).is_some_and(|o| {
                    (o.opo_type == DOOR_TYPE || o.opo_type == WINDOW_TYPE) && o.host.is_some()
                })
            })
            .collect();
        let Some(&source_id) = openings.first() else {
            return Err(Message::new("error.openingarray.none"));
        };
        let Some(source) = cx.doc.opo_object(source_id).cloned() else {
            return Err(Message::new("error.openingarray.none"));
        };
        let Some(host) = source.host else {
            return Err(Message::new("error.openingarray.none"));
        };
        let count = match cx.values.get(1) {
            Some(Value::Number(n)) => n.round(),
            _ => 0.0,
        };
        if count < 2.0 {
            return Err(Message::new("error.openingarray.count"));
        }
        let count = count as usize;
        let unit = cx.doc.state().unit.millimetres();
        let Some(wall_length) = length(cx, host.wall) else {
            return Err(Message::new("error.openingarray.none"));
        };
        // Evenly from the opening: by the distance typed, or to the point's place along the wall.
        let positions: Vec<f64> = match cx.values.get(2) {
            Some(Value::Point(p)) => {
                let reach = 1000.0 / unit;
                let on_wall = wall_near(cx.doc, *p, reach)
                    .filter(|pick| pick.wall == host.wall)
                    .ok_or_else(|| Message::new("error.openingarray.point_off_wall"))?;
                let steps = (count - 1) as f64;
                (1..count)
                    .map(|i| host.distance + (on_wall.distance - host.distance) * i as f64 / steps)
                    .collect()
            }
            Some(Value::Number(spacing)) => (1..count)
                .map(|i| host.distance + spacing * i as f64)
                .collect(),
            _ => return Err(Message::new("error.openingarray.count")),
        };
        // A copy must stand within the wall whole: half its width from either end, as the door command places one.
        let half = source
            .values
            .get("nominal_width")
            .or_else(|| source.values.get("width"))
            .and_then(|v| v.as_f64())
            .map_or(0.0, |metres| metres * 1000.0 / unit / 2.0);
        let (fits, left): (Vec<f64>, Vec<f64>) = positions
            .into_iter()
            .partition(|&d| (half..=wall_length - half).contains(&d));
        let copies: Vec<Shape> = fits
            .iter()
            .map(|&distance| {
                let mut copy = source.clone();
                copy.host = Some(Host { distance, ..host });
                Shape::Opo(copy)
            })
            .collect();
        Ok(Made {
            message: Some(Message::with(
                "done.openingarray",
                vec![fits.len().to_string(), left.len().to_string()],
            )),
            add: copies,
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::opo::{Host, OpoObject, PATH};
    use curva_document::{Document, Unit};

    fn doors(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| {
                doc.opo_object(o.id)
                    .is_some_and(|x| x.opo_type == DOOR_TYPE)
            })
            .count()
    }

    #[test]
    fn copies_that_do_not_fit_in_a_metre_wall_are_left_out_and_undo_takes_back_the_rest() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]),
        );
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 2.0)));
        doc.refresh_history();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "openingarray");
        doc.select(&[door]);
        processor.submit(&mut doc, "");
        // Four along the wall, the one picked included, two metres apart: 4 m fits, 6 m and 8 m do not.
        processor.submit(&mut doc, "4");
        processor.submit(&mut doc, "2");
        doc.refresh_history();
        assert_eq!(doors(&doc), 2);
        assert!(doc.undo());
        doc.refresh_history();
        assert_eq!(doors(&doc), 1);
    }
}
