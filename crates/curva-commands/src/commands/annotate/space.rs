//! `Space`: a closed outline made a space (spec `visualarq-documentation.md` §2). Pick closed
//! curves, or with `Point` pick a point in a room and let its walls give the outline. Each space
//! gets a label beside it with its name, its area and its perimeter, which the document keeps in
//! step with the outline (`curva_document::spaces`). With a `Pattern`, the space is also filled
//! with a hatch of it, and its height and the level it was made on are kept with its label.
//!
//! The room from a point is the free face of the plan at the plan's cut height, from the walls,
//! doors and windows there: a door or window closes its gap, so a room does not run into the next.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::architecture::slab::ring;
use crate::commands::arguments::{objects, point};
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::{doors, walls, windows};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Hatch as Fill, Text, TextAlign};
use curva_document::cutting::cut_outlines;
use curva_document::rooms::free_face;
use curva_document::spaces::{HEIGHT_KEY, LEVEL_KEY, NAME_KEY, OUTLINE_KEY, centre, words};
use curva_kernel::{Curve, Point};

const NAME_OPTION: &str = "Name";
const PATTERN_OPTION: &str = "Pattern";
const HEIGHT_OPTION: &str = "Height";
const POINT: &str = "Point";
const DEFAULT_NAME: &str = "Space";
const DEFAULT_PATTERN: &str = "Hatch1";
/// The `Pattern` answer that fills no hatch. An empty answer keeps the default instead.
const NO_PATTERN: &str = "None";
const DEFAULT_HEIGHT: f64 = 2800.0;
/// The height the plan is cut at, above the level: the usual 1200 mm.
const PLAN_CUT_MM: f64 = 1200.0;

/// The recipe.
#[derive(Default)]
pub struct Space;

impl Recipe for Space {
    const NAME: &'static str = "space";
    /// `Name`: the space's name, on its label. `Pattern`: the hatch filling it; `None` for none.
    /// `Height`: the space's height, kept with it. `Point`: pick a point and find the room it is in.
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(NAME_OPTION, DEFAULT_NAME),
        OptionDef::name(PATTERN_OPTION, DEFAULT_PATTERN),
        OptionDef::distance(HEIGHT_OPTION, DEFAULT_HEIGHT, false),
        OptionDef::mode(POINT),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        match cx.mode {
            Some(POINT) => vec![StepDef::point("prompt.space.point")],
            _ => vec![StepDef::objects("prompt.space.curves").curves()],
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let name = cx.name(NAME_OPTION);
        let pattern = cx.name(PATTERN_OPTION);
        let height = cx.number(HEIGHT_OPTION);
        let level = cx
            .doc
            .state()
            .levels
            .current()
            .map(|level| level.name.clone())
            .unwrap_or_default();
        let text_height = usual_height(cx.doc);
        let [x, y] = cx.plane();
        let per_unit = cx.doc.state().unit.millimetres();
        let style = cx.doc.current_annotation_style();
        let mut made = Made::default();
        if cx.mode == Some(POINT) {
            let Some(at) = point(cx, 0) else {
                return Ok(made);
            };
            let Some(outline) = room_at(cx, at) else {
                return Err(Message::new("error.space.noroom"));
            };
            let Ok(curve) = Curve::polyline(outline.clone(), true) else {
                return Err(Message::new("error.space.noroom"));
            };
            made.add.push(Shape::Curve(curve.clone()));
            let label = made.add.len();
            let text = label_text(&name, &outline, per_unit, text_height, [x, y], style);
            made.add.push(Shape::Annotation(Annotation::Text(text)));
            made.edits.push(Edit::UserText(vec![(
                label,
                vec![
                    (NAME_KEY.to_owned(), name.clone()),
                    (HEIGHT_KEY.to_owned(), height.to_string()),
                    (LEVEL_KEY.to_owned(), level.clone()),
                ],
            )]));
            made.edits
                .push(Edit::UserTextId(label, OUTLINE_KEY.to_owned(), 0));
            if pattern != NO_PATTERN {
                made.add.push(hatch(vec![curve], &pattern, [x, y]));
            }
            return Ok(made);
        }
        let mut links = Vec::new();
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
            links.push((
                made.add.len(),
                vec![
                    (OUTLINE_KEY.to_owned(), id.to_string()),
                    (NAME_KEY.to_owned(), name.clone()),
                    (HEIGHT_KEY.to_owned(), height.to_string()),
                    (LEVEL_KEY.to_owned(), level.clone()),
                ],
            ));
            let text = label_text(&name, &outline, per_unit, text_height, [x, y], style);
            made.add.push(Shape::Annotation(Annotation::Text(text)));
            if pattern != NO_PATTERN
                && let Ok(curve) = Curve::polyline(outline.clone(), true)
            {
                made.add.push(hatch(vec![curve], &pattern, [x, y]));
            }
        }
        if !links.is_empty() {
            made.edits.push(Edit::UserText(links));
        }
        Ok(made)
    }
}

/// The label of a space: its words, at the middle of its outline, in the plane `plane`.
fn label_text(
    name: &str,
    outline: &[Point],
    per_unit: f64,
    height: f64,
    plane: [Point; 2],
    style: u64,
) -> Text {
    let [x, y] = plane;
    Text {
        content: words(name, outline, per_unit),
        origin: centre(outline),
        x,
        y,
        height,
        font: None,
        align: TextAlign::Centre,
        style,
    }
}

/// A hatch of a space's outline with `pattern`, at its own size.
fn hatch(loops: Vec<Curve>, pattern: &str, plane: [Point; 2]) -> Shape {
    let [x, y] = plane;
    Shape::Annotation(Annotation::Hatch(Fill {
        loops,
        pattern: pattern.to_owned(),
        scale: 1.0,
        rotation: 0.0,
        base: [0.0; 3],
        x,
        y,
    }))
}

/// The room a point is in: the free face of the plan at the plan cut height, from the walls, doors
/// and windows there. A door or window closes its gap in the wall.
fn room_at(cx: &Context<'_>, at: Point) -> Option<Vec<Point>> {
    let state = cx.doc.state();
    let per_unit = state.unit.millimetres();
    let elevation = state.levels.current().map_or(0.0, |level| level.elevation);
    let cut = [0.0, 0.0, elevation + PLAN_CUT_MM / per_unit];
    let normal = [0.0, 0.0, 1.0];
    let mut outlines: Vec<Vec<Point>> = Vec::new();
    for object in &state.objects {
        let Some(opo) = cx.doc.opo_object(object.id) else {
            continue;
        };
        let obstacle = opo.opo_type == walls::WALL_TYPE
            || opo.opo_type == doors::DOOR_TYPE
            || opo.opo_type == windows::WINDOW_TYPE;
        let Some(built) = opo.built.filter(|_| obstacle) else {
            continue;
        };
        for block in state.blocks.iter().filter(|b| b.id == built) {
            for part in &block.objects {
                let Shape::Body(body) = &part.shape else {
                    continue;
                };
                for curve in cut_outlines(body, cut, normal, &[]) {
                    if let Ok(points) = curve.sample() {
                        outlines.push(points);
                    }
                }
            }
        }
    }
    free_face(&outlines, at)
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::spaces::OUTLINE_KEY;
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;

    fn rectangle(doc: &mut Document, width: f64, height: f64) -> u64 {
        let corners = vec![
            [0.0, 0.0, 0.0],
            [width, 0.0, 0.0],
            [width, height, 0.0],
            [0.0, height, 0.0],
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

    fn label_of(doc: &Document) -> String {
        doc.state()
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
            .expect("a label")
    }

    #[test]
    fn a_space_gets_a_label_with_its_area_and_perimeter() {
        let mut doc = Document::default();
        let outline = rectangle(&mut doc, 6000.0, 4000.0);
        doc.select(&[outline]);
        run(&mut doc, &["Space"]);
        let label = label_of(&doc);
        assert!(label.starts_with("Space\n"), "{label}");
        assert!(label.contains("24.00 m2"), "{label}");
        assert!(label.contains("20.00 m"), "{label}");
    }

    #[test]
    fn a_space_is_filled_with_its_pattern_unless_the_pattern_is_none() {
        let mut doc = Document::default();
        let outline = rectangle(&mut doc, 6000.0, 4000.0);
        doc.select(&[outline]);
        run(&mut doc, &["Space"]);
        assert_eq!(hatches(&doc), 1);

        let mut plain = Document::default();
        let outline = rectangle(&mut plain, 6000.0, 4000.0);
        plain.select(&[outline]);
        run(&mut plain, &["Space", "Pattern", "None"]);
        assert_eq!(hatches(&plain), 0);
    }

    #[test]
    fn one_undo_after_space_brings_the_model_back_exactly() {
        let mut doc = Document::default();
        let outline = rectangle(&mut doc, 6000.0, 4000.0);
        let before = doc.state().clone();
        doc.select(&[outline]);
        run(&mut doc, &["Space"]);
        assert_eq!(hatches(&doc), 1);
        assert!(doc.undo());
        assert_eq!(hatches(&doc), 0, "the hatch goes with the undo");
        assert!(doc.state() == &before, "one undo should restore the model");
    }
}
