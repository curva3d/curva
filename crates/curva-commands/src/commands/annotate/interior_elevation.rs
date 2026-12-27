//! `InteriorElevation`: a point inside a closed room makes the room's interior elevation mark: one
//! circle at the point, with an arrow and a letter toward each wall side, lettered clockwise from
//! north. The sides come from `curva_document::interior`. `Sides` picks the letters to make (`All`
//! by default, or letters typed such as `A,C`). `Depth` is how far each elevation sees; 0 takes the
//! default. The elevations themselves are made from these sides in the next step.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::walls::WallSettings;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::interior::{InteriorSide, mark_arrow, sides_clockwise};
use curva_document::interior_views;
use curva_document::opo::PATH;
use curva_document::rooms::{Room, level_walls, room_at};
use curva_document::section_line::{CIRCLE_MM, mark_unit};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

const SIDES: &str = "Sides";
const DEPTH: &str = "Depth";
const ALL: &str = "All";
const NO_ROOM: &str = "error.interior.no_room";

/// How near a wall's centre line runs to the room's outline for the wall to be round the room, in millimetres.
const AROUND_MM: f64 = 500.0;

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

/// The height the elevations show, in millimetres: the tallest wall whose centre line runs round the room, at
/// the height its body is built with. The default when no wall is found.
fn wall_height_mm(doc: &Document, level: Option<u64>, outline: &[Point]) -> f64 {
    let per_unit = doc.state().unit.millimetres();
    let reach = AROUND_MM / per_unit;
    // A wall's base is its own level's height, in millimetres.
    let base = level
        .and_then(|id| doc.state().levels.get(id))
        .map_or(0.0, |l| l.elevation * per_unit);
    let tallest = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(x) if x.level.as_ref().map(|l| l.id) == level => Some(x),
            _ => None,
        })
        .filter(|x| {
            x.inputs.get(PATH).is_some_and(|path| {
                path.windows(2)
                    .any(|pair| near_outline(middle_of(pair[0], pair[1]), outline, reach))
            })
        })
        .map(|x| {
            // The height the wall is built with: a wall reaching the level above takes the storey
            // between, as the builder gives it.
            let built = values_on_level(
                &doc.state().levels,
                per_unit,
                x.level.clone(),
                &x.values,
                base,
            );
            WallSettings::from_values(&built).height
        })
        .fold(None, |most: Option<f64>, h| {
            Some(most.map_or(h, |m| m.max(h)))
        });
    // The settings' height is already in millimetres, whatever the model's unit.
    tallest.unwrap_or(interior_views::DEFAULT_WALL_HEIGHT_MM)
}

#[cfg(test)]
mod wall_height_tests {
    use super::*;
    use curva_architecture::levels::values_on_level;
    use curva_document::Document;
    use curva_document::levels::OnLevel;
    use serde_json::{Map, Value};

    /// A wall on the ground level that reaches a level 3200 mm up is built to that height, 3200 mm, not
    /// its own 3000. Metres model: the level's elevation is 3.2 m. The wall's own height is in metres as
    /// the file stores it.
    #[test]
    fn a_wall_reaching_the_level_above_is_built_to_it() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        let ground = doc.add_level("Ground", 0.0).expect("ground");
        doc.add_level("Level 2", 3.2).expect("level two");
        let mut values = Map::new();
        values.insert("unconnected_height".to_owned(), Value::from(3.0));
        let reaching = OnLevel {
            id: ground,
            reaches_above: true,
        };
        let built = values_on_level(&doc.state().levels, 1000.0, Some(reaching), &values, 0.0);
        let height_mm = WallSettings::from_values(&built).height;
        assert!((height_mm - 3200.0).abs() < 1e-6, "got {height_mm}");
    }
}

fn middle_of(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, 0.0]
}

/// Whether `p` lies within `reach` of an edge of the outline, in plan.
fn near_outline(p: Point, outline: &[Point], reach: f64) -> bool {
    outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .any(|(a, b)| distance_to_segment(p, *a, *b) <= reach)
}

fn distance_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - (a[0] + t * dx)).hypot(p[1] - (a[1] + t * dy))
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
        let level = cx.doc.state().levels.current().map(|l| l.id);
        let wall_mm = wall_height_mm(cx.doc, level, &outline);
        let name = format!(
            "Interior {}",
            interior_views::next_number(cx.doc.state().group_names.values().map(String::as_str))
        );
        let mut made = mark(cx, at, &sides);
        let views = interior_views::elevations(cx.doc, &sides, &name, wall_mm);
        // The mark's group takes the name and the views' ids, once the views are saved with the mark.
        let names = views.iter().map(|v| v.name.clone()).collect();
        made.edits.push(Edit::MarkGroup { name, views: names });
        made.views = views;
        Ok(made)
    }
}
