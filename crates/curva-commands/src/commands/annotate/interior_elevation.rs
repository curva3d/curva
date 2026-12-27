//! `InteriorElevation`: a point inside a closed room makes the room's interior elevation mark: one
//! circle at the point, with an arrow and a letter toward each wall side, lettered clockwise from
//! north. The sides come from `curva_document::interior`. `Sides` picks the letters to make (`All`
//! by default, or letters typed such as `A,C`). `Depth` is how far each elevation sees; 0 takes the
//! default. The elevations themselves are made from these sides in the next step.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::interior::{InteriorSide, mark_arrow, sides_clockwise};
use curva_document::rooms::{Room, level_walls, room_at};
use curva_document::section_line::{CIRCLE_MM, mark_unit};
use curva_kernel::{Curve, Point};

const SIDES: &str = "Sides";
const DEPTH: &str = "Depth";
const ALL: &str = "All";
const NO_ROOM: &str = "error.interior.no_room";

/// The point the first answer gave, if it gave one.
fn picked(cx: &Context<'_>) -> Option<Point> {
    cx.values.first().and_then(Value::point)
}

/// The outline of the closed room around the picked point, on the current level.
fn room_outline(cx: &Context<'_>) -> Option<Vec<Point>> {
    let at = picked(cx)?;
    let level = cx.doc.state().levels.current().map(|l| l.id);
    match room_at(&level_walls(cx.doc, level), &[], at)? {
        Room::Closed { outline, .. } => Some(outline),
        _ => None,
    }
}

/// The sides the `Sides` option names: all of them for `All` (or nothing typed), else the letters.
fn chosen(sides: Vec<InteriorSide>, option: &str) -> Vec<InteriorSide> {
    if option.trim().is_empty() || option.eq_ignore_ascii_case(ALL) {
        return sides;
    }
    let letters: Vec<String> = option
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase)
        .collect();
    sides
        .into_iter()
        .filter(|s| letters.contains(&s.reference))
        .collect()
}

/// The shapes of one mark: a circle at the point, and for each side an arrow and its letter.
fn mark(cx: &Context<'_>, at: Point, sides: &[InteriorSide]) -> Made {
    let unit = mark_unit(cx.doc.state(), None);
    let mut made = Made::default();
    if let Ok(circle) = Curve::circle(at, CIRCLE_MM / 2.0 * unit) {
        made.add.push(Shape::Curve(circle));
    }
    let [x, y] = cx.plane();
    let height = usual_height(cx.doc);
    for side in sides {
        let [tail, tip] = mark_arrow(at, side, unit);
        if let Ok(arrow) = Curve::line(tail, tip) {
            made.add.push(Shape::Curve(arrow));
        }
        made.add.push(Shape::Annotation(Annotation::Text(Text {
            content: side.reference.clone(),
            origin: tip,
            x,
            y,
            height,
            font: None,
            align: TextAlign::Centre,
            style: cx.doc.current_annotation_style(),
        })));
    }
    made
}

/// The name a new mark's group takes: `Interior N`, with the smallest N not used by another group.
fn mark_name(doc: &curva_document::Document) -> String {
    let taken: Vec<&str> = doc
        .state()
        .group_names
        .values()
        .map(String::as_str)
        .collect();
    let number = (1..)
        .find(|n| !taken.contains(&format!("Interior {n}").as_str()))
        .unwrap_or(1);
    format!("Interior {number}")
}

/// The `InteriorElevation` recipe.
#[derive(Default)]
pub struct InteriorElevation;

impl Recipe for InteriorElevation {
    const NAME: &'static str = "InteriorElevation";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(SIDES, ALL),
        OptionDef::distance(DEPTH, 0.0, true),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::point("prompt.interior.point")]
    }

    /// A point with no closed room round it stops the command, with the reason, as Space does.
    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        match picked(cx) {
            Some(_) if room_outline(cx).is_none() => Err(Message::new(NO_ROOM)),
            _ => Ok(()),
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let (Some(at), Some(outline)) = (picked(cx), room_outline(cx)) else {
            return Err(Message::new(NO_ROOM));
        };
        let sides = chosen(sides_clockwise(&outline), &cx.name(SIDES));
        let mut made = mark(cx, at, &sides);
        made.edits.push(Edit::AddNewToGroup(mark_name(cx.doc)));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape, Unit, annotation::Annotation};

    /// A room 4 m by 3 m in millimetres (or 4 by 3 in metres), walls drawn round it by typed lines.
    fn room(unit: Unit, far: [&str; 3]) -> Document {
        let mut doc = Document::default();
        doc.set_unit(unit, false);
        let [a, b, c] = far;
        for (from, to) in [("0,0", a), (a, b), (b, c), (c, "0,0")] {
            run(&mut doc, &["wall", "height", "2700", from, to, ""]);
        }
        doc
    }

    /// The text of every annotation in the document, in order.
    fn texts(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(t)) => Some(t.content.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_point_in_a_millimetre_room_marks_it_with_a_letter_to_each_wall_and_names_the_mark() {
        let mut doc = room(Unit::Millimetres, ["4000,0", "4000,3000", "0,3000"]);
        run(&mut doc, &["InteriorElevation", "2000,1500"]);
        // Lettered clockwise from north: A is the north wall (the top of the room, at y 3000 in plan).
        assert_eq!(texts(&doc), ["A", "B", "C", "D"]);
        assert!(doc.state().group_names.values().any(|n| n == "Interior 1"));
    }

    #[test]
    fn a_second_mark_takes_the_next_free_number() {
        let mut doc = room(Unit::Millimetres, ["4000,0", "4000,3000", "0,3000"]);
        run(&mut doc, &["InteriorElevation", "2000,1500"]);
        run(&mut doc, &["InteriorElevation", "1000,1000"]);
        let names: Vec<&str> = doc
            .state()
            .group_names
            .values()
            .map(String::as_str)
            .collect();
        assert!(
            names.contains(&"Interior 1") && names.contains(&"Interior 2"),
            "{names:?}"
        );
    }

    #[test]
    fn a_point_in_a_metre_room_marks_it_the_same_way() {
        let mut doc = room(Unit::Metres, ["4,0", "4,3", "0,3"]);
        run(&mut doc, &["InteriorElevation", "2,1.5"]);
        assert_eq!(texts(&doc), ["A", "B", "C", "D"]);
        assert!(doc.state().group_names.values().any(|n| n == "Interior 1"));
    }

    #[test]
    fn a_point_outside_any_room_makes_nothing() {
        let mut doc = room(Unit::Millimetres, ["4000,0", "4000,3000", "0,3000"]);
        let before = doc.state().objects.len();
        run(&mut doc, &["InteriorElevation", "9000,9000"]);
        assert_eq!(doc.state().objects.len(), before);
    }
}
