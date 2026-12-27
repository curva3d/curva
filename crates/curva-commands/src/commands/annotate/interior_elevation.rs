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
use curva_document::interior_views;
use curva_document::rooms::{Room, level_walls, room_at};
use curva_document::section_line::{CIRCLE_MM, mark_unit};
use curva_kernel::{Curve, Point};

const SIDES: &str = "Sides";
const DEPTH: &str = "Depth";
const ALL: &str = "All";
const NO_ROOM: &str = "error.interior.no_room";

/// The name the mark's group is given.
const MARK_GROUP: &str = "Interior elevation";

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
        let views = interior_views::elevations(cx.doc, &sides);
        // The mark's group names itself and keeps the first elevation's id; the views are saved with it.
        if let Some(first) = views.first() {
            made.edits.push(Edit::MarkGroup {
                name: MARK_GROUP.to_owned(),
                view: first.name.clone(),
            });
        }
        made.views = views;
        Ok(made)
    }
}
