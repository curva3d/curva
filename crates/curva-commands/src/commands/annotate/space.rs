//! `Space`: a closed outline made a space (spec `visualarq-documentation.md` §2). Pick closed
//! curves; each gets a label beside it with its name, its area and its perimeter, which the
//! document keeps in step with the outline (`curva_document::spaces`). With a `Pattern`, the space
//! is also filled with a hatch of it, and its height and the level it was made on are kept with
//! its label. `Point` makes the space of the closed room a picked point is in, from the walls on
//! its level (`curva_document::room_finding`); such a space keeps its point, so that it can find
//! its room again. The room's holes (columns, shafts and cores) are kept as curves of their own.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::architecture::slab::ring;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, point_run_after, run_points};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Hatch as Fill, Text, TextAlign};
use curva_document::room_finding::{Room, room_at};
use curva_document::room_spaces::{ROOM_KEY, ROOM_LEVEL_KEY, level_text, point_text};
use curva_document::rooms::{level_walls, spatial_curves};
use curva_document::spaces::{
    DEFAULT_TEMPLATE, HEIGHT_KEY, LEVEL_KEY, LabelFacts, NAME_KEY, OUTLINE_KEY, TEMPLATE_KEY,
    hole_key, label_point, label_words,
};
use curva_document::spatial::spatial_outlines;
use curva_kernel::{Curve, Point};

const NAME_OPTION: &str = "Name";
const PATTERN_OPTION: &str = "Pattern";
const HEIGHT_OPTION: &str = "Height";
const WAY_OPTION: &str = "Way";
const DEFAULT_NAME: &str = "Space";
const DEFAULT_PATTERN: &str = "Hatch1";
/// The `Pattern` answer that fills no hatch. An empty answer keeps the default instead.
const NO_PATTERN: &str = "None";
const TEMPLATE_OPTION: &str = "Template";
/// The height a space starts at without a level above its own: 3 m, in millimetres.
const DEFAULT_HEIGHT: f64 = 3000.0;
/// The `Way` answers: the drawn outline, or a point in a room.
const OUTLINE: &str = "Outline";
const POINT: &str = "Point";
const WAY_WORDS: [&str; 2] = [OUTLINE, POINT];

/// One outline a space is made on: a drawn curve, by id, or a room, by its outline and a point in it.
enum Found {
    /// A drawn closed curve.
    Drawn {
        /// The curve's id.
        id: u64,
        /// Its points.
        outline: Vec<Point>,
    },
    /// A closed room the walls make.
    Room {
        /// Its outline, closed.
        outline: Vec<Point>,
        /// The inner outlines of its room: courtyards, shafts and cores, not in its area.
        holes: Vec<Vec<Point>>,
        /// A point inside it, where the space is kept.
        at: Point,
    },
}

/// What every space made by one run shares.
struct Look {
    /// The space's name.
    name: String,
    /// The hatch's pattern, or `None` for none.
    pattern: String,
    /// The space's height.
    height: f64,
    /// The label's template, with `%<name>%` fields.
    template: String,
    /// The name of the level it is made on.
    level_name: String,
    /// The id of that level, or none when there is none.
    level: Option<u64>,
    /// The height of its label.
    text_height: f64,
    /// The plane its labels and hatches are on.
    plane: [Point; 2],
    /// Millimetres in one unit of the model.
    per_unit: f64,
}

/// The recipe.
#[derive(Default)]
pub struct Space;

impl Recipe for Space {
    const NAME: &'static str = "space";
    /// `Name`: the space's name, on its label. `Pattern`: the hatch filling it; `None` for none.
    /// `Height`: the space's height, kept with it. `Way`: the outline, or a point in a room.
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(NAME_OPTION, DEFAULT_NAME),
        OptionDef::name(PATTERN_OPTION, DEFAULT_PATTERN),
        OptionDef::name(TEMPLATE_OPTION, DEFAULT_TEMPLATE),
        OptionDef::size(HEIGHT_OPTION, DEFAULT_HEIGHT, false),
        OptionDef::name(WAY_OPTION, OUTLINE),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // Curves picked before the command are taken as the outline, as Rhino's preselection
        // is, so the way is not asked for then. A choice made before the picking step would
        // clear that selection.
        if cx.name(WAY_OPTION) == OUTLINE && !cx.doc.selection().is_empty() {
            return vec![StepDef::objects("prompt.space.curves").curves().one()];
        }
        let way = StepDef::choice("prompt.space.way", WAY_OPTION, &WAY_WORDS);
        match cx.name(WAY_OPTION).as_str() {
            POINT => {
                // The way choice is the first value; the points are matched after it.
                let mut steps = vec![way];
                steps.extend(point_run_after(
                    cx,
                    1,
                    "prompt.space.point",
                    "prompt.space.point_more",
                    "prompt.space.point_more",
                    1,
                ));
                steps
            }
            _ => vec![way, StepDef::objects("prompt.space.curves").curves().one()],
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let level = cx.doc.state().levels.current();
        let [x, y] = cx.plane();
        let look = Look {
            name: cx.name(NAME_OPTION),
            pattern: cx.name(PATTERN_OPTION),
            template: cx.name(TEMPLATE_OPTION).replace("\\n", "\n"),
            height: space_height(cx),
            level_name: level.map(|l| l.name.clone()).unwrap_or_default(),
            level: level.map(|l| l.id),
            text_height: usual_height(cx.doc),
            plane: [x, y],
            per_unit: cx.doc.state().unit.millimetres(),
        };
        let found = match cx.name(WAY_OPTION).as_str() {
            POINT => rooms_at(cx, look.level)?,
            _ => drawn_outlines(cx)?,
        };
        Ok(spaces(cx, &look, &found))
    }
}

/// The height of a space: the one typed, else the height of its level, which is the distance up to
/// the level above, else 3 m. A top level, or no level, has no height of its own, so it is 3 m.
fn space_height(cx: &Context<'_>) -> f64 {
    if cx.typed(HEIGHT_OPTION) {
        return cx.number(HEIGHT_OPTION);
    }
    let state = cx.doc.state();
    let levels = &state.levels;
    match levels.current() {
        Some(level) => levels.above(level.id).map_or(DEFAULT_HEIGHT, |above| {
            (above.elevation - level.elevation) * state.unit.millimetres()
        }),
        None => DEFAULT_HEIGHT,
    }
}

/// The closed rooms the points were picked in, each once. A point outside any closed room is
/// skipped; when none is in one, the command says so.
fn rooms_at(cx: &Context<'_>, level: Option<u64>) -> Result<Vec<Found>, Message> {
    let walls = level_walls(cx.doc, level);
    // Marked curves, and the outlines of marked solids, surfaces and blocks at the cut height, close rooms too.
    let mut closers = spatial_curves(cx.doc, level);
    closers.extend(spatial_outlines(cx.doc, level));
    let mut found: Vec<Found> = Vec::new();
    for at in run_points(cx) {
        if let Some(Room::Closed { outline, holes }) = room_at(&walls, &closers, at)
            && !found
                .iter()
                .any(|f| matches!(f, Found::Room { outline: o, .. } if *o == outline))
        {
            found.push(Found::Room { outline, holes, at });
        }
    }
    if found.is_empty() {
        return Err(Message::new("error.space.room"));
    }
    Ok(found)
}

/// The closed curves the command was given, as outlines.
fn drawn_outlines(cx: &Context<'_>) -> Result<Vec<Found>, Message> {
    let mut found = Vec::new();
    for &id in objects(cx, 0) {
        let outline = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
            .and_then(ring);
        let Some(outline) = outline else {
            return Err(Message::new("error.space.closed"));
        };
        found.push(Found::Drawn { id, outline });
    }
    Ok(found)
}

/// The outline of a found item.
fn outline_of(item: &Found) -> &[Point] {
    match item {
        Found::Drawn { outline, .. } | Found::Room { outline, .. } => outline,
    }
}

/// The label of a space: its words, set inside its outline.
fn label(cx: &Context<'_>, look: &Look, outline: &[Point], holes: &[Vec<Point>]) -> Text {
    let [x, y] = look.plane;
    Text {
        content: label_words(
            &look.template,
            &LabelFacts {
                name: &look.name,
                outline,
                extra: 0.0,
                height: Some(look.height),
                level: &look.level_name,
                per_unit: look.per_unit,
                holes,
            },
        ),
        origin: label_point(outline),
        x,
        y,
        height: look.text_height,
        font: None,
        align: TextAlign::Centre,
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
        style: cx.doc.current_annotation_style(),
    }
}

/// What a space's label keeps: its name, height and level, the area and template when they are
/// set, and where its outline or room point is.
fn link_pairs(look: &Look, item: &Found) -> Vec<(String, String)> {
    let mut pairs = vec![
        (NAME_KEY.to_owned(), look.name.clone()),
        (HEIGHT_KEY.to_owned(), look.height.to_string()),
        (LEVEL_KEY.to_owned(), look.level_name.clone()),
    ];
    if look.template != DEFAULT_TEMPLATE {
        pairs.push((TEMPLATE_KEY.to_owned(), look.template.clone()));
    }
    match item {
        Found::Drawn { id, .. } => pairs.push((OUTLINE_KEY.to_owned(), id.to_string())),
        Found::Room { at, .. } => {
            pairs.push((ROOM_KEY.to_owned(), point_text(*at)));
            pairs.push((ROOM_LEVEL_KEY.to_owned(), level_text(look.level)));
        }
    }
    pairs
}

/// The hatch of a space with a pattern, over its outline; none without a pattern.
fn hatch(look: &Look, outline: &[Point], holes: &[Vec<Point>]) -> Option<Shape> {
    if look.pattern == NO_PATTERN {
        return None;
    }
    let [x, y] = look.plane;
    let curve = Curve::polyline(outline.to_vec(), true).ok()?;
    // The holes are loops of their own, so the pattern is not drawn in them.
    let mut loops = vec![curve];
    loops.extend(
        holes
            .iter()
            .filter_map(|hole| Curve::polyline(hole.clone(), true).ok()),
    );
    Some(Shape::Annotation(Annotation::Hatch(Fill {
        loops,
        pattern: look.pattern.clone(),
        scale: 1.0,
        rotation: 0.0,
        base: [0.0; 3],
        x,
        y,
    })))
}

/// The spaces made on each outline: a label with its words, the outline itself for a room, its
/// holes as curves of their own, and a hatch when there is a pattern. Each label keeps what it was
/// made from.
fn spaces(cx: &Context<'_>, look: &Look, found: &[Found]) -> Made {
    let mut made = Made::default();
    let mut links = Vec::new();
    let mut joins = Vec::new();
    for item in found {
        let outline = outline_of(item);
        let outline_at = match item {
            Found::Drawn { .. } => None,
            Found::Room { .. } => {
                let Ok(curve) = Curve::polyline(outline.to_vec(), true) else {
                    continue;
                };
                made.add.push(Shape::Curve(curve));
                Some(made.add.len() - 1)
            }
        };
        let holes: &[Vec<Point>] = match item {
            Found::Room { holes, .. } => holes.as_slice(),
            Found::Drawn { .. } => &[],
        };
        let mut hole_ats = Vec::new();
        for hole in holes {
            if let Ok(curve) = Curve::polyline(hole.clone(), true) {
                made.add.push(Shape::Curve(curve));
                hole_ats.push(made.add.len() - 1);
            }
        }
        let label_at = made.add.len();
        made.add.push(Shape::Annotation(Annotation::Text(label(
            cx, look, outline, holes,
        ))));
        if let (Found::Room { .. }, Some(curve_at)) = (item, outline_at) {
            joins.push((label_at, OUTLINE_KEY.to_owned(), curve_at));
        }
        for (n, curve_at) in hole_ats.into_iter().enumerate() {
            joins.push((label_at, hole_key(n), curve_at));
        }
        links.push((label_at, link_pairs(look, item)));
        made.add.extend(hatch(look, outline, holes));
    }
    if !links.is_empty() {
        made.edits.push(Edit::UserText(links));
    }
    if !joins.is_empty() {
        made.edits.push(Edit::UserTextLink(joins));
    }
    made
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::opo::{OpoObject, PATH};
    use curva_document::room_spaces::{ROOM_KEY, ROOM_OPEN_KEY};
    use curva_document::spaces::OUTLINE_KEY;
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;

    /// One wall of a box, 200 mm thick with its finish on the right, from `from` to `to`.
    fn wall(doc: &mut Document, from: [f64; 2], to: [f64; 2]) -> u64 {
        let mut object = OpoObject::new("IfcWall")
            .with_input(PATH, vec![[from[0], from[1], 0.0], [to[0], to[1], 0.0]]);
        object
            .values
            .insert("location_line".into(), serde_json::json!("finish_right"));
        object.values.insert(
            "layers".into(),
            serde_json::json!([
                {"thickness": 0.02},
                {"thickness": 0.2, "core": true},
                {"thickness": 0.03}
            ]),
        );
        doc.add_opo(object)
    }

    /// Four walls around a 6 m by 4 m room.
    fn box_of_walls(doc: &mut Document) -> [u64; 4] {
        [
            wall(doc, [0.0, 0.0], [6000.0, 0.0]),
            wall(doc, [6000.0, 0.0], [6000.0, 4000.0]),
            wall(doc, [6000.0, 4000.0], [0.0, 4000.0]),
            wall(doc, [0.0, 4000.0], [0.0, 0.0]),
        ]
    }

    fn room_label(doc: &Document) -> u64 {
        doc.state()
            .objects
            .iter()
            .find(|o| o.user_text.contains_key(ROOM_KEY))
            .map(|o| o.id)
            .expect("a room space")
    }

    fn outline_of(doc: &Document, label: u64) -> Vec<curva_kernel::Point> {
        let outline: u64 = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == label)
            .and_then(|o| o.user_text.get(OUTLINE_KEY))
            .and_then(|t| t.parse().ok())
            .expect("an outline");
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == outline)
            .and_then(|o| o.shape.curve())
            .and_then(|c| c.sample().ok())
            .expect("a curve")
    }

    fn room(doc: &mut Document) -> u64 {
        let corners = vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ];
        doc.add(Curve::polyline(corners, true).unwrap())
    }

    /// The height of a room's label made at the annotation scale `denominator`.
    fn label_height_at(denominator: f64) -> f64 {
        let mut doc = Document::default();
        doc.set_annotation_scale(denominator);
        let outline = room(&mut doc);
        doc.select(&[outline]);
        run(&mut doc, &["Space"]);
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(OUTLINE_KEY) =>
                {
                    Some(text.height)
                }
                _ => None,
            })
            .expect("a label")
    }

    #[test]
    fn a_room_label_is_as_tall_as_ordinary_text_at_each_scale() {
        // Ordinary text grows with the annotation scale; a room's label follows it the same way.
        let at_50 = label_height_at(50.0);
        let at_100 = label_height_at(100.0);
        assert!(at_50 > 0.0, "{at_50}");
        assert!((at_100 - 2.0 * at_50).abs() < 1e-6, "{at_50} {at_100}");
    }

    #[test]
    fn a_space_gets_a_label_with_its_name_area_and_perimeter() {
        let mut doc = Document::default();
        let outline = room(&mut doc);
        doc.select(&[outline]);
        run(&mut doc, &["Space"]);
        let label = doc
            .state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(OUTLINE_KEY) =>
                {
                    Some(text.content.clone())
                }
                _ => None,
            })
            .expect("a label");
        assert!(label.starts_with("Space\n"), "{label}");
        assert!(label.contains("24.00 m2"), "{label}");
        assert!(label.contains("20.00 m"), "{label}");
    }

    #[test]
    fn a_room_space_finds_its_outline_again_when_a_wall_moves() {
        let mut doc = Document::default();
        let walls = box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000", ""]);
        let label = room_label(&doc);
        let before = outline_of(&doc, label)
            .iter()
            .fold(f64::MIN, |m, p| m.max(p[0]));
        // The east wall is the second one drawn. Moved alone, its ends no longer meet the others,
        // so the room is open: it keeps its last outline and is marked open.
        doc.translate(&[walls[1]], [1000.0, 0.0, 0.0]);
        doc.refresh_history();
        let open = doc
            .state()
            .objects
            .iter()
            .any(|o| o.id == label && o.user_text.contains_key(ROOM_OPEN_KEY));
        assert!(
            open,
            "a room the moved wall no longer closes is marked open"
        );
        assert!(
            (outline_of(&doc, label)
                .iter()
                .fold(f64::MIN, |m, p| m.max(p[0]))
                - before)
                .abs()
                < 1e-6
        );
        // Moved back, the walls close the room again and its outline is found again.
        doc.translate(&[walls[1]], [-1000.0, 0.0, 0.0]);
        doc.refresh_history();
        let again = outline_of(&doc, label)
            .iter()
            .fold(f64::MIN, |m, p| m.max(p[0]));
        assert!((again - before).abs() < 1e-6, "{before} {again}");
    }

    #[test]
    fn a_room_space_grows_when_its_walls_move_with_their_corners_joined() {
        let mut doc = Document::default();
        let walls = box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000", ""]);
        let label = room_label(&doc);
        let before = outline_of(&doc, label)
            .iter()
            .fold(f64::MIN, |m, p| m.max(p[0]));
        // The east side moves a metre out, and the top and bottom walls reach it, so the four
        // walls still close the room.
        doc.remove(&walls.to_vec());
        wall(&mut doc, [0.0, 0.0], [7000.0, 0.0]);
        wall(&mut doc, [7000.0, 0.0], [7000.0, 4000.0]);
        wall(&mut doc, [7000.0, 4000.0], [0.0, 4000.0]);
        wall(&mut doc, [0.0, 4000.0], [0.0, 0.0]);
        doc.refresh_history();
        let open = doc
            .state()
            .objects
            .iter()
            .any(|o| o.id == label && o.user_text.contains_key(ROOM_OPEN_KEY));
        assert!(!open, "the walls close the room");
        let after = outline_of(&doc, label)
            .iter()
            .fold(f64::MIN, |m, p| m.max(p[0]));
        assert!(after > before + 500.0, "{before} {after}");
    }

    #[test]
    fn a_point_in_a_room_makes_a_space_that_keeps_its_room_point() {
        let mut doc = Document::default();
        box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000", ""]);
        let labels: Vec<String> = doc
            .state()
            .objects
            .iter()
            .filter(|o| o.user_text.contains_key(ROOM_KEY))
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(labels.len(), 1, "{labels:?}");
        assert!(labels[0].starts_with("Space\n"), "{labels:?}");
    }
}
