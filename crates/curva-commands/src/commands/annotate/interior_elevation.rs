//! `InteriorElevation`: a point inside a closed room makes the room's interior elevation mark: one
//! circle at the point, with an arrow and a letter toward each wall side, lettered clockwise from
//! north. The sides come from `curva_document::interior`. `Sides` picks the letters to make (`All`
//! by default, or letters typed such as `A,C`). `Depth` is how far each elevation sees; 0 takes the
//! default. The elevations themselves are made from these sides in the next step.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::recipe::Edit;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::interior::{InteriorSide, mark_arrow, sides_clockwise};
use curva_document::interior_views::room_depth;
use curva_document::room_finding::{Room, room_at};
use curva_document::rooms::level_walls;
use curva_document::section_line::{CIRCLE_MM, mark_unit};
use curva_document::section_view::SectionCut;
use curva_document::{SavedView, Shape};
use curva_kernel::{Curve, Point};

const SIDES: &str = "Sides";
const DEPTH: &str = "Depth";
const ALL: &str = "All";
const NO_ROOM: &str = "error.interior.no_room";
/// The shortest side that gets a view of its own when every side is asked for.
const MIN_VIEW_MM: f64 = 600.0;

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
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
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
        let option = cx.name(SIDES);
        let sides = chosen(sides_clockwise(&outline), &option);
        let mut made = mark(cx, at, &sides);
        let all = option.trim().is_empty() || option.eq_ignore_ascii_case(ALL);
        let views = views_of(&outline, &sides, cx.doc.state().unit.millimetres(), all);
        if !views.is_empty() {
            made.edits.push(Edit::AddViews(views));
        }
        Ok(made)
    }
}

/// One section view per side, looking into the room from that side. With `all`, sides shorter
/// than `MIN_VIEW_MM` get none; sides the user typed always get one.
fn views_of(outline: &[Point], sides: &[InteriorSide], unit_mm: f64, all: bool) -> Vec<SavedView> {
    let ring: Vec<Point> = outline.iter().map(|p| [p[0], p[1], 0.0]).collect();
    let depth = room_depth(&ring);
    sides
        .iter()
        .filter(|side| !all || side.length() * unit_mm >= MIN_VIEW_MM)
        .filter_map(|side| {
            let (dx, dy) = (side.end[0] - side.start[0], side.end[1] - side.start[1]);
            let len = dx.hypot(dy);
            if len <= 0.0 {
                return None;
            }
            // The keep side of a cut is its left; flip it when the room is on the right.
            let left = [-dy / len, dx / len];
            let flip = left[0] * side.inward[0] + left[1] * side.inward[1] < 0.0;
            let cut = SectionCut::of(&[side.start, side.end], flip, depth, 0)?;
            Some(SavedView {
                id: 0,
                name: format!("Interior {}", side.reference),
                kind: "Section".to_owned(),
                target: side.middle(),
                yaw: 0.0,
                pitch: 0.0,
                distance: depth.max(1.0),
                axes: None,
                parallel: true,
                lens: None,
                style: None,
                hidden_layers: None,
                sun: None,
                locked: false,
                crop: None,
                folder: None,
                scale: None,
                section_cut: Some(cut),
            })
        })
        .collect()
}

#[cfg(test)]
mod view_tests {
    use super::*;

    fn rectangle(short_side: f64) -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [short_side, 0.0, 0.0],
            [short_side, 3000.0, 0.0],
            [0.0, 3000.0, 0.0],
        ]
    }

    #[test]
    fn every_side_looks_into_the_room_and_all_sides_skip_short_ones() {
        let room = rectangle(4000.0);
        let sides = sides_clockwise(&room);
        let views = views_of(&room, &sides, 1.0, true);
        assert_eq!(views.len(), 4);
        for view in &views {
            let cut = view.section_cut.as_ref().expect("a cut");
            let centre = [2000.0 - cut.origin[0], 1500.0 - cut.origin[1]];
            assert!(
                cut.keep[0] * centre[0] + cut.keep[1] * centre[1] > 0.0,
                "{}",
                view.name
            );
            assert_eq!(view.kind, "Section");
        }
    }

    #[test]
    fn a_short_side_gets_a_view_only_when_typed() {
        let room = rectangle(300.0);
        let sides = sides_clockwise(&room);
        // Two of the four sides are 300 mm (the top and bottom); they get no view unless typed.
        assert_eq!(views_of(&room, &sides, 1.0, true).len(), 2);
        let typed = chosen(sides.clone(), "A,B,C,D");
        assert_eq!(views_of(&room, &typed, 1.0, false).len(), 4);
    }
}
