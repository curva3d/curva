//! `Space`: a closed outline made a space (spec `visualarq-documentation.md` §2). Pick closed
//! curves; each gets a label beside it with its name, its area and its perimeter, which the
//! document keeps in step with the outline (`curva_document::spaces`). With a `Pattern`, the space
//! is also filled with a hatch of it, and its height and the level it was made on are kept with
//! its label. `Point` makes the space of the closed room a picked point is in, from the walls on
//! its level, and `All` makes a space in every closed room of the level; such a space keeps its
//! point and finds its outline again when those walls change (`curva_document::room_spaces`).
//! `Surface` makes a space of each picked flat and level face of a solid or a surface, as the slab's
//! `FromSurface` does (`space_surface`); such a space is not a room, so it has no room key.

use crate::Message;
use crate::commands::annotate::space_surface::{Floor, surfaces};
use crate::commands::annotate::text::usual_height;
use crate::commands::architecture::slab::ring;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Hatch as Fill, Text, TextAlign};
use curva_document::room_spaces::{ROOM_KEY, ROOM_LEVEL_KEY, level_text, point_text};
use curva_document::rooms::{Room, all_rooms, level_walls, room_at, spatial_curves};
use curva_document::spaces::{
    AREA_BUILT, AREA_KEY, DEFAULT_TEMPLATE, HEIGHT_KEY, LEVEL_KEY, LabelFacts, NAME_KEY,
    OUTLINE_KEY, TEMPLATE_KEY, centre, hole_key, label_words,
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
/// The option that says whether the area is Usable (to the wall faces, the default) or Built.
const AREA_OPTION: &str = "Area";
const TEMPLATE_OPTION: &str = "Template";
const USABLE: &str = "Usable";
/// The height a space starts at without a level above its own: 3 m, in millimetres.
const DEFAULT_HEIGHT: f64 = 3000.0;
/// The `Way` answers: the drawn outline, a point in a room, every closed room of the level, or the
/// faces of solids and surfaces.
const OUTLINE: &str = "Outline";
const POINT: &str = "Point";
const ALL: &str = "All";
const SURFACE: &str = "Surface";
const WAY_WORDS: [&str; 4] = [OUTLINE, POINT, ALL, SURFACE];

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
    /// A flat and level face of a solid or a surface. It is made as a room is, but it is not one:
    /// it gets no room key, so it does not follow the walls.
    Surface {
        /// Its outline, closed.
        outline: Vec<Point>,
        /// The holes of the face.
        holes: Vec<Vec<Point>>,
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
    /// Whether the area is Built: the walls' share added to the usable one.
    built: bool,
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
    /// `Height`: the space's height, kept with it. `Way`: the outline, a point, all rooms, or
    /// a surface.
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(NAME_OPTION, DEFAULT_NAME),
        OptionDef::name(PATTERN_OPTION, DEFAULT_PATTERN),
        OptionDef::name(AREA_OPTION, USABLE),
        OptionDef::name(TEMPLATE_OPTION, DEFAULT_TEMPLATE),
        OptionDef::distance(HEIGHT_OPTION, DEFAULT_HEIGHT, false),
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
                let mut steps = vec![way];
                steps.extend(point_run(
                    cx,
                    "prompt.space.point",
                    "prompt.space.point_more",
                    1,
                ));
                steps
            }
            ALL => vec![way],
            SURFACE => vec![
                way,
                StepDef::faces("prompt.space.surface").offering(&[
                    NAME_OPTION,
                    PATTERN_OPTION,
                    HEIGHT_OPTION,
                ]),
            ],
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
            built: cx.name(AREA_OPTION).eq_ignore_ascii_case(AREA_BUILT),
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
            ALL => {
                let walls = level_walls(cx.doc, look.level);
                all_rooms(&walls)
                    .into_iter()
                    .map(|(at, outline)| {
                        let holes = match room_at(&walls, &[], at) {
                            Some(Room::Closed { holes, .. }) => holes,
                            _ => Vec::new(),
                        };
                        Found::Room { outline, holes, at }
                    })
                    .collect()
            }
            SURFACE => surface_found(cx)?,
            _ => drawn_outlines(cx)?,
        };
        Ok(spaces(cx, &look, &found))
    }
}

/// The spaces of the picked faces of solids and surfaces, each as its outline and holes.
fn surface_found(cx: &Context<'_>) -> Result<Vec<Found>, Message> {
    let floors = surfaces(cx)?;
    Ok(floors
        .into_iter()
        .map(|Floor { outline, holes }| Found::Surface { outline, holes })
        .collect())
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
/// skipped; when none is in one, the command says so. Columns are not holes yet: their footprints
/// are not built here (see the pull request text). When they are, they go in with the walls.
fn rooms_at(cx: &Context<'_>, level: Option<u64>) -> Result<Vec<Found>, Message> {
    let walls = level_walls(cx.doc, level);
    // Marked curves, and the outlines of marked solids, surfaces and blocks at the cut height.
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
        Found::Drawn { outline, .. }
        | Found::Room { outline, .. }
        | Found::Surface { outline, .. } => outline,
    }
}

/// The label of a space: its words, set at the centre of its outline.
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
        origin: curva_document::spaces::label_point(outline),
        x,
        y,
        height: look.text_height,
        font: None,
        align: TextAlign::Centre,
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
    if look.built {
        pairs.push((AREA_KEY.to_owned(), AREA_BUILT.to_owned()));
    }
    if look.template != DEFAULT_TEMPLATE {
        pairs.push((TEMPLATE_KEY.to_owned(), look.template.clone()));
    }
    match item {
        Found::Drawn { id, .. } => pairs.push((OUTLINE_KEY.to_owned(), id.to_string())),
        Found::Room { at, .. } => {
            pairs.push((ROOM_KEY.to_owned(), point_text(*at)));
            pairs.push((ROOM_LEVEL_KEY.to_owned(), level_text(look.level)));
        }
        // A surface's space has no room key: it is not a room.
        Found::Surface { .. } => {}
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

/// The spaces made on each outline: a label with its words, the outline itself for a room, and a
/// hatch when there is a pattern. Each label keeps what it was made from.
fn spaces(cx: &Context<'_>, look: &Look, found: &[Found]) -> Made {
    let mut made = Made::default();
    let mut links = Vec::new();
    let mut joins = Vec::new();
    for item in found {
        let outline = outline_of(item);
        let outline_at = match item {
            Found::Drawn { .. } => None,
            Found::Room { .. } | Found::Surface { .. } => {
                let Ok(curve) = Curve::polyline(outline.to_vec(), true) else {
                    continue;
                };
                made.add.push(Shape::Curve(curve));
                Some(made.add.len() - 1)
            }
        };
        // The holes of a room or a surface are curves of their own, linked to the label by number.
        let holes: &[Vec<Point>] = match item {
            Found::Room { holes, .. } | Found::Surface { holes, .. } => holes.as_slice(),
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
        if let (Found::Room { .. } | Found::Surface { .. }, Some(curve_at)) = (item, outline_at) {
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
    use curva_document::room_spaces::{ROOM_KEY, ROOM_OPEN_KEY};
    use curva_document::spaces::{
        HEIGHT_KEY, LABEL_OFFSET_KEY, NAME_KEY, OUTLINE_KEY, TEMPLATE_KEY,
    };
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;

    fn room(doc: &mut Document) -> u64 {
        let corners = vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ];
        doc.add(Curve::polyline(corners, true).unwrap())
    }

    fn hatches(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Annotation(Annotation::Hatch(_))))
            .count()
    }

    #[test]
    fn a_space_gets_a_label_with_its_area_and_perimeter() {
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
    fn a_space_is_filled_with_its_pattern_unless_the_pattern_is_none() {
        let mut doc = Document::default();
        let outline = room(&mut doc);
        doc.select(&[outline]);
        run(&mut doc, &["Space"]);
        assert_eq!(hatches(&doc), 1);
        doc.undo();
        doc.select(&[outline]);
        run(&mut doc, &["Space", "Pattern", "None"]);
        assert_eq!(hatches(&doc), 0);
    }

    #[test]
    fn one_undo_after_space_brings_the_model_back_exactly() {
        let mut doc = Document::default();
        let outline = room(&mut doc);
        let before = doc.state().clone();
        doc.select(&[outline]);
        run(&mut doc, &["Space"]);
        assert_eq!(hatches(&doc), 1);
        doc.undo();
        assert!(doc.state() == &before, "one undo should restore the model");
    }

    #[test]
    fn each_space_takes_its_own_name_one_curve_at_a_time() {
        let mut doc = Document::default();
        let kitchen = room(&mut doc);
        let bath = doc.add(
            Curve::polyline(
                vec![
                    [8000.0, 0.0, 0.0],
                    [10000.0, 0.0, 0.0],
                    [10000.0, 2000.0, 0.0],
                    [8000.0, 2000.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.select(&[kitchen]);
        run(&mut doc, &["Space", "Name", "Kitchen"]);
        doc.select(&[bath]);
        run(&mut doc, &["Space", "Name", "Bath"]);
        let labels: Vec<String> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
                _ => None,
            })
            .collect();
        assert!(
            labels.iter().any(|c| c.starts_with("Kitchen")),
            "{labels:?}"
        );
        assert!(labels.iter().any(|c| c.starts_with("Bath")), "{labels:?}");
    }

    /// Draws a rectangle of four walls, 6 m by 4 m, and returns the walls' ids.
    /// Where a label is written.
    fn label_origin(doc: &Document, label: u64) -> [f64; 3] {
        let object = doc.state().objects.iter().find(|o| o.id == label).unwrap();
        match &object.shape {
            Shape::Annotation(Annotation::Text(text)) => text.origin,
            _ => panic!("a label is a text"),
        }
    }

    /// A space in the left room of the box, its label moved by hand to `offset` from the room's centre.
    fn space_with_label_at(doc: &mut Document, offset: &str) -> u64 {
        box_of_walls(doc);
        run(doc, &["wall", "3000,0", "3000,4000", ""]);
        run(doc, &["Space", "Point", "1500,2000", ""]);
        let label = room_labels(doc)[0];
        doc.add_user_text(label, &[(LABEL_OFFSET_KEY.to_owned(), offset.to_owned())]);
        doc.refresh_history();
        label
    }

    #[test]
    fn a_label_the_move_leaves_outside_the_new_room_goes_to_its_centre() {
        let mut doc = Document::default();
        let label = space_with_label_at(&mut doc, "-1800 0 0");
        doc.points_on(&[label]);
        assert_eq!(
            doc.move_room_points(&[(label, 1)], |_| [4500.0, 2000.0, 0.0]),
            1
        );
        let x = label_origin(&doc, label)[0];
        assert!(x > 3000.0 && x < 6000.0, "{x}");
        assert!((x - 4500.0).abs() < 1.0, "{x}");
    }

    #[test]
    fn a_label_a_person_placed_inside_the_new_room_stays_where_it_is() {
        let mut doc = Document::default();
        let label = space_with_label_at(&mut doc, "300 0 0");
        doc.points_on(&[label]);
        assert_eq!(
            doc.move_room_points(&[(label, 1)], |_| [4500.0, 2000.0, 0.0]),
            1
        );
        let x = label_origin(&doc, label)[0];
        assert!((x - 4800.0).abs() < 1.0, "{x}");
    }

    fn box_of_walls(doc: &mut Document) -> Vec<u64> {
        for line in [
            ["0,0", "6000,0"],
            ["6000,0", "6000,4000"],
            ["6000,4000", "0,4000"],
            ["0,4000", "0,0"],
        ] {
            crate::commands::run(doc, &["wall", line[0], line[1], ""]);
        }
        doc.state()
            .objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Opo(_)))
            .map(|o| o.id)
            .collect()
    }

    /// The labels made at a point in a room, as the labels that keep one.
    fn room_labels(doc: &Document) -> Vec<u64> {
        doc.state()
            .objects
            .iter()
            .filter(|o| o.user_text.contains_key(ROOM_KEY))
            .map(|o| o.id)
            .collect()
    }

    /// The outline a label is linked to, as its points.
    fn outline_of(doc: &Document, label: u64) -> Vec<[f64; 3]> {
        let object = doc.state().objects.iter().find(|o| o.id == label).unwrap();
        let outline: u64 = object.user_text[OUTLINE_KEY].parse().unwrap();
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == outline)
            .and_then(|o| o.shape.curve())
            .and_then(|c| c.sample().ok())
            .unwrap()
    }

    #[test]
    fn a_point_in_a_room_makes_the_space_of_the_walls_around_it() {
        let mut doc = Document::default();
        box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000"]);
        let labels = room_labels(&doc);
        assert_eq!(labels.len(), 1, "{labels:?}");
        let max_x = outline_of(&doc, labels[0])
            .iter()
            .fold(f64::MIN, |m, p| m.max(p[0]));
        assert!(max_x > 5000.0 && max_x < 6000.0, "{max_x}");
    }

    #[test]
    fn all_makes_a_space_in_every_closed_room_of_the_level() {
        let mut doc = Document::default();
        box_of_walls(&mut doc);
        crate::commands::run(&mut doc, &["wall", "3000,0", "3000,4000", ""]);
        run(&mut doc, &["Space", "All"]);
        assert_eq!(room_labels(&doc).len(), 2);
    }

    #[test]
    fn a_room_space_finds_its_outline_again_when_a_wall_of_its_level_moves() {
        let mut doc = Document::default();
        let walls = box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000"]);
        let label = room_labels(&doc)[0];
        let before = outline_of(&doc, label)
            .iter()
            .fold(f64::MIN, |m, p| m.max(p[0]));
        // The east wall is the second one drawn.
        doc.translate(&[walls[1]], [1000.0, 0.0, 0.0]);
        let after = outline_of(&doc, label)
            .iter()
            .fold(f64::MIN, |m, p| m.max(p[0]));
        assert!(after > before + 500.0, "{before} {after}");
    }

    #[test]
    fn a_label_moved_by_hand_keeps_its_offset_from_the_outline_when_the_outline_moves() {
        let mut doc = Document::default();
        let walls = box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000"]);
        let label = room_labels(&doc)[0];
        let at = label_origin(&doc, label);
        doc.translate(&[label], [500.0, 0.0, 0.0]);
        assert!((label_origin(&doc, label)[0] - (at[0] + 500.0)).abs() < 1e-6);
        doc.translate(&[walls[1]], [1000.0, 0.0, 0.0]);
        let offset = label_origin(&doc, label);
        let centre = curva_document::spaces::centre(&outline_of(&doc, label));
        assert!(
            (offset[0] - centre[0] - 500.0).abs() < 1e-6,
            "{offset:?} {centre:?}"
        );
    }

    #[test]
    fn a_label_has_a_grip_that_moves_it_and_the_move_is_kept() {
        let mut doc = Document::default();
        box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000"]);
        let label = room_labels(&doc)[0];
        let at = label_origin(&doc, label);
        doc.points_on(&[label]);
        let moved = doc
            .grips_reshaped(&[(label, 0)], |p| [p[0] + 300.0, p[1], p[2]])
            .unwrap();
        let (id, shape) = moved.into_iter().next().unwrap();
        doc.replace_shape(id, shape);
        assert!((label_origin(&doc, label)[0] - (at[0] + 300.0)).abs() < 1e-6);
    }

    #[test]
    fn picking_more_rooms_makes_a_space_in_each_and_a_repeat_in_one_is_once() {
        let mut doc = Document::default();
        box_of_walls(&mut doc);
        run(&mut doc, &["wall", "3000,0", "3000,4000", ""]);
        run(
            &mut doc,
            &["Space", "Point", "1500,2000", "4500,2000", "1600,2000", ""],
        );
        assert_eq!(room_labels(&doc).len(), 2);
    }

    #[test]
    fn a_built_area_changes_the_words_and_switching_back_restores_them() {
        let mut doc = Document::default();
        box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000"]);
        let label = room_labels(&doc)[0];
        let usable = content_of(&doc, label);
        assert!(doc.set_area_type(label, true));
        assert!(doc.area_is_built(label));
        let built = content_of(&doc, label);
        assert_ne!(usable, built);
        assert!(doc.set_area_type(label, false));
        assert_eq!(content_of(&doc, label), usable);
    }

    /// The words of a space's label.
    #[test]
    fn an_emptied_space_name_reads_as_no_name_not_as_the_old_one() {
        let mut doc = Document::default();
        let kitchen = room(&mut doc);
        doc.select(&[kitchen]);
        run(&mut doc, &["Space", "Name", "Kitchen"]);
        let label = doc
            .state()
            .objects
            .iter()
            .find(|o| {
                matches!(&o.shape, Shape::Annotation(Annotation::Text(t)) if t.content.starts_with("Kitchen"))
            })
            .map(|o| o.id)
            .expect("the space has a label named Kitchen");
        doc.set_user_text(&[label], NAME_KEY, "");
        doc.refresh_history();
        let words = content_of(&doc, label);
        assert!(!words.contains("Kitchen"), "{words}");
        let object = doc.state().objects.iter().find(|o| o.id == label).unwrap();
        assert!(object.user_text.get(NAME_KEY).is_none());
    }

    fn content_of(doc: &Document, id: u64) -> String {
        match &doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
        {
            curva_document::Shape::Annotation(curva_document::annotation::Annotation::Text(t)) => {
                t.content.clone()
            }
            _ => panic!("not a label"),
        }
    }

    #[test]
    fn a_template_fills_the_label_and_an_unknown_field_prints_as_it_stands() {
        let mut doc = Document::default();
        box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000"]);
        let label = room_labels(&doc)[0];
        doc.add_user_text(
            label,
            &[(TEMPLATE_KEY.to_owned(), "%<area>% / %<number>%".to_owned())],
        );
        doc.refresh_history();
        let content = content_of(&doc, label);
        assert!(content.ends_with("m2 / %<number>%"), "{content}");
    }

    #[test]
    fn a_room_point_dragged_into_another_room_moves_the_space_and_outside_it_is_refused() {
        let mut doc = Document::default();
        box_of_walls(&mut doc);
        run(&mut doc, &["wall", "3000,0", "3000,4000", ""]);
        run(&mut doc, &["Space", "Point", "1500,2000", ""]);
        let label = room_labels(&doc)[0];
        let min_x = |doc: &Document| {
            outline_of(doc, label)
                .iter()
                .fold(f64::MAX, |m, p| m.min(p[0]))
        };
        assert!(min_x(&doc) < 3000.0);
        doc.points_on(&[label]);
        assert_eq!(
            doc.move_room_points(&[(label, 1)], |_| [4500.0, 2000.0, 0.0]),
            1
        );
        assert!(min_x(&doc) > 3000.0, "{}", min_x(&doc));
        assert_eq!(
            doc.move_room_points(&[(label, 1)], |_| [9000.0, 2000.0, 0.0]),
            0
        );
    }

    #[test]
    fn a_plain_text_moves_by_its_grip_as_one_undo_step() {
        use curva_document::annotation::{Annotation, Text, TextAlign};
        let mut doc = Document::default();
        let text = doc.add_annotation(Annotation::Text(Text {
            content: "Note".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 100.0,
            font: None,
            align: TextAlign::Centre,
            style: 0,
        }));
        doc.points_on(&[text]);
        let moved = doc
            .grips_reshaped(&[(text, 0)], |p| [p[0] + 300.0, p[1], p[2]])
            .unwrap();
        let (id, shape) = moved.into_iter().next().unwrap();
        let before = doc.state().clone();
        doc.replace_shape(id, shape);
        doc.record_change(before);
        assert!((label_origin(&doc, text)[0] - 300.0).abs() < 1e-6);
        assert!(doc.undo());
        assert!(label_origin(&doc, text)[0].abs() < 1e-6);
    }

    /// The origin of a space's label, as text.
    fn label_origin(doc: &Document, id: u64) -> [f64; 3] {
        match &doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
        {
            curva_document::Shape::Annotation(curva_document::annotation::Annotation::Text(t)) => {
                t.origin
            }
            _ => panic!("not a label"),
        }
    }

    #[test]
    fn a_copied_room_space_gets_its_own_outline_moved_with_it_and_is_hand_made_outside_the_walls() {
        let mut doc = Document::default();
        box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000"]);
        let label = room_labels(&doc)[0];
        let min_x = |doc: &Document, id: u64| {
            outline_of(doc, id)
                .iter()
                .fold(f64::MAX, |m, p| m.min(p[0]))
        };
        let original_min = min_x(&doc, label);
        let copy = doc.copy(&[label], [5000.0, 0.0, 0.0])[0];
        assert!(doc.room_is_manual(copy));
        assert!(!doc.room_is_manual(label));
        let copy_outline = outline_of(&doc, copy);
        assert!(!copy_outline.is_empty());
        assert!((min_x(&doc, copy) - (original_min + 5000.0)).abs() < 1.0);
        let original_outline: u64 = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == label)
            .unwrap()
            .user_text[OUTLINE_KEY]
            .parse()
            .unwrap();
        let copy_link: u64 = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == copy)
            .unwrap()
            .user_text[OUTLINE_KEY]
            .parse()
            .unwrap();
        assert_ne!(original_outline, copy_link);
    }

    #[test]
    fn a_space_starts_at_the_height_of_its_level_and_three_metres_without_a_level_above() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        doc.add_level("First", 3500.0);
        doc.set_current_level(ground);
        let kitchen = room(&mut doc);
        doc.select(&[kitchen]);
        run(&mut doc, &["Space"]);
        let label = doc
            .state()
            .objects
            .iter()
            .find(|o| o.user_text.contains_key(OUTLINE_KEY))
            .unwrap();
        assert_eq!(label.user_text[HEIGHT_KEY], "3500");
    }

    #[test]
    fn a_room_edited_by_hand_stops_following_its_walls_until_it_is_told_to() {
        let mut doc = Document::default();
        let walls = box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000"]);
        let label = room_labels(&doc)[0];
        let max_x = |doc: &Document| {
            outline_of(doc, label)
                .iter()
                .fold(f64::MIN, |m, p| m.max(p[0]))
        };
        let original = max_x(&doc);
        let outline: u64 = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == label)
            .unwrap()
            .user_text[OUTLINE_KEY]
            .parse()
            .unwrap();
        let square = vec![
            [0.0, 0.0, 0.0],
            [1000.0, 0.0, 0.0],
            [1000.0, 1000.0, 0.0],
            [0.0, 1000.0, 0.0],
        ];
        doc.replace_shape(
            outline,
            Shape::Curve(Curve::polyline(square, true).unwrap()),
        );
        doc.translate(&[walls[1]], [1000.0, 0.0, 0.0]);
        assert!(doc.room_is_manual(label));
        assert!(max_x(&doc) < 2000.0, "{}", max_x(&doc));
        assert!(doc.follow_room_walls(label));
        assert!(!doc.room_is_manual(label));
        assert!(max_x(&doc) > original + 500.0, "{original} {}", max_x(&doc));
    }

    #[test]
    fn a_room_the_walls_no_longer_close_keeps_its_outline_and_is_marked_open() {
        let mut doc = Document::default();
        let walls = box_of_walls(&mut doc);
        run(&mut doc, &["Space", "Point", "3000,2000"]);
        let label = room_labels(&doc)[0];
        let outline = outline_of(&doc, label);
        doc.remove(&[walls[2]]);
        let object = doc.state().objects.iter().find(|o| o.id == label).unwrap();
        assert!(object.user_text.contains_key(ROOM_OPEN_KEY));
        assert_eq!(outline_of(&doc, label), outline);
        doc.undo();
        let object = doc.state().objects.iter().find(|o| o.id == label).unwrap();
        assert!(!object.user_text.contains_key(ROOM_OPEN_KEY));
    }
}

#[cfg(test)]
mod hole_tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::PATH;
    use curva_document::spaces::{area, area_within, hole_key, holes_of, m2_text, square_metres};

    /// A 6 by 4 m box of walls, with a core of walls inside it, 2 m by 2 m.
    fn box_with_core(doc: &mut Document) {
        for line in [
            ["0,0", "6000,0"],
            ["6000,0", "6000,4000"],
            ["6000,4000", "0,4000"],
            ["0,4000", "0,0"],
            ["2000,1000", "4000,1000"],
            ["4000,1000", "4000,3000"],
            ["4000,3000", "2000,3000"],
            ["2000,3000", "2000,1000"],
        ] {
            run(doc, &["wall", line[0], line[1], ""]);
        }
    }

    #[test]
    fn a_room_round_a_core_keeps_the_core_out_of_its_area() {
        let mut doc = Document::default();
        box_with_core(&mut doc);
        run(&mut doc, &["Space", "Point", "1000,2000"]);
        let label = doc
            .state()
            .objects
            .iter()
            .find(|o| {
                o.user_text
                    .contains_key(curva_document::room_spaces::ROOM_KEY)
            })
            .expect("a room label");
        assert!(
            label.user_text.contains_key(&hole_key(0)),
            "the core is linked as a hole"
        );
        let holes = holes_of(&doc.state().objects, &label.user_text);
        assert_eq!(holes.len(), 1, "{holes:?}");
        let outline: Vec<[f64; 3]> = {
            let id: u64 = label.user_text[curva_document::spaces::OUTLINE_KEY]
                .parse()
                .unwrap();
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.shape.curve())
                .and_then(|c| c.sample().ok())
                .expect("the outline curve")
        };
        let per_unit = doc.state().unit.millimetres();
        let want = square_metres(area_within(&outline, &holes), per_unit);
        assert!(want < square_metres(area(&outline), per_unit));
        let content = match &label.shape {
            curva_document::Shape::Annotation(curva_document::annotation::Annotation::Text(t)) => {
                t.content.clone()
            }
            _ => panic!("a label is a text"),
        };
        assert!(content.contains(&m2_text(want)), "{content} vs {want}");
    }
}

#[cfg(test)]
mod hole_follow_tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::PATH;
    use curva_document::spaces::{area, hole_key, holes_of};

    /// The area of the holes a room space keeps, summed.
    fn hole_area(doc: &Document) -> f64 {
        let label = doc
            .state()
            .objects
            .iter()
            .find(|o| {
                o.user_text
                    .contains_key(curva_document::room_spaces::ROOM_KEY)
            })
            .expect("a room label");
        holes_of(&doc.state().objects, &label.user_text)
            .iter()
            .map(|hole| area(hole))
            .sum()
    }

    #[test]
    fn a_hole_grows_when_its_core_wall_moves_and_keeps_its_curve() {
        let mut doc = Document::default();
        for line in [
            ["0,0", "6000,0"],
            ["6000,0", "6000,4000"],
            ["6000,4000", "0,4000"],
            ["0,4000", "0,0"],
            ["2000,1000", "4000,1000"],
            ["4000,1000", "4000,3000"],
            ["4000,3000", "2000,3000"],
            ["2000,3000", "2000,1000"],
        ] {
            run(&mut doc, &["wall", line[0], line[1], ""]);
        }
        run(&mut doc, &["Space", "Point", "1000,2000"]);
        let before = hole_area(&doc);
        let (label, hole_link) = {
            let label = doc
                .state()
                .objects
                .iter()
                .find(|o| {
                    o.user_text
                        .contains_key(curva_document::room_spaces::ROOM_KEY)
                })
                .expect("a room label");
            (label.id, label.user_text[&hole_key(0)].clone())
        };
        let right = doc
            .state()
            .objects
            .iter()
            .find(|o| {
                doc.opo_object(o.id).is_some_and(|w| {
                    w.inputs
                        .get(PATH)
                        .is_some_and(|p| p.iter().all(|q| (q[0] - 4000.0).abs() < 1e-6))
                })
            })
            .map(|o| o.id)
            .expect("the core's right wall");
        doc.select(&[right]);
        run(&mut doc, &["move", "0,0", "500,0"]);
        let after = hole_area(&doc);
        assert!(
            after > before,
            "the hole grows with the core: {before} -> {after}"
        );
        let kept = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == label)
            .map(|o| o.user_text[&hole_key(0)].clone());
        assert_eq!(kept.as_deref(), Some(hole_link.as_str()), "the same curve");
    }
}

#[cfg(test)]
mod hole_hatch_tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::Shape;
    use curva_document::annotation::Annotation;

    #[test]
    fn a_patterned_room_round_a_core_is_hatched_with_the_core_as_a_loop_of_its_own() {
        let mut doc = Document::default();
        for line in [
            ["0,0", "6000,0"],
            ["6000,0", "6000,4000"],
            ["6000,4000", "0,4000"],
            ["0,4000", "0,0"],
            ["2000,1000", "4000,1000"],
            ["4000,1000", "4000,3000"],
            ["4000,3000", "2000,3000"],
            ["2000,3000", "2000,1000"],
        ] {
            run(&mut doc, &["wall", line[0], line[1], ""]);
        }
        run(&mut doc, &["Space", "Point", "1000,2000"]);
        let loops: Vec<usize> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Hatch(hatch)) => Some(hatch.loops.len()),
                _ => None,
            })
            .collect();
        assert_eq!(loops, vec![2], "the room's outline and the core, one hatch");
    }
}

#[cfg(test)]
mod hole_slab_tests {
    use crate::commands::run;
    use curva_architecture::slabs::{SLAB_TYPE, hole};
    use curva_document::Document;
    use curva_document::Shape;

    #[test]
    fn a_slab_from_a_room_round_a_core_has_the_core_as_its_hole() {
        let mut doc = Document::default();
        for line in [
            ["0,0", "6000,0"],
            ["6000,0", "6000,4000"],
            ["6000,4000", "0,4000"],
            ["0,4000", "0,0"],
            ["2000,1000", "4000,1000"],
            ["4000,1000", "4000,3000"],
            ["4000,3000", "2000,3000"],
            ["2000,3000", "2000,1000"],
        ] {
            run(&mut doc, &["wall", line[0], line[1], ""]);
        }
        run(&mut doc, &["Space", "Point", "1000,2000"]);
        run(&mut doc, &["slab", "FromSpaces", ""]);
        let slab = doc
            .state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Opo(x) if x.opo_type == SLAB_TYPE => Some(x.clone()),
                _ => None,
            })
            .expect("a slab");
        let core = slab
            .inputs
            .get(&hole(0))
            .expect("the core is the slab's hole");
        assert_eq!(core.len(), 4, "a rectangle has four corners: {core:?}");
    }
}

#[cfg(test)]
mod hole_copy_tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::room_spaces::ROOM_KEY;
    use curva_document::spaces::{hole_key, holes_of};

    #[test]
    fn a_copied_room_has_its_own_holes_moved_with_it() {
        let mut doc = Document::default();
        for line in [
            ["0,0", "6000,0"],
            ["6000,0", "6000,4000"],
            ["6000,4000", "0,4000"],
            ["0,4000", "0,0"],
            ["2000,1000", "4000,1000"],
            ["4000,1000", "4000,3000"],
            ["4000,3000", "2000,3000"],
            ["2000,3000", "2000,1000"],
        ] {
            run(&mut doc, &["wall", line[0], line[1], ""]);
        }
        run(&mut doc, &["Space", "Point", "1000,2000"]);
        let original = doc
            .state()
            .objects
            .iter()
            .find(|o| o.user_text.contains_key(ROOM_KEY))
            .map(|o| o.id)
            .expect("a room label");
        doc.select(&[original]);
        run(&mut doc, &["copy", "0,0", "7000,0", ""]);
        let labels: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .filter(|o| o.user_text.contains_key(ROOM_KEY))
            .map(|o| o.id)
            .collect();
        assert_eq!(labels.len(), 2, "the original and its copy: {labels:?}");
        let copy = *labels.iter().find(|&&id| id != original).unwrap();
        let text_of = |id: u64| {
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .map(|o| o.user_text.clone())
                .expect("a label")
        };
        let original_text = text_of(original);
        let copy_text = text_of(copy);
        assert_ne!(
            original_text[&hole_key(0)],
            copy_text[&hole_key(0)],
            "the copy's hole is its own curve"
        );
        let original_hole = holes_of(&doc.state().objects, &original_text);
        let copy_hole = holes_of(&doc.state().objects, &copy_text);
        assert_eq!(copy_hole.len(), 1, "the copy keeps its core: {copy_hole:?}");
        let moved = copy_hole[0][0][0] - original_hole[0][0][0];
        assert!(
            (moved - 7000.0).abs() < 1e-6,
            "the core moved with the room: {moved}"
        );
    }
}
