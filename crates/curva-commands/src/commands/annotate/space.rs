//! `Space`: a closed outline made a space (spec `visualarq-documentation.md` §2). Pick closed
//! curves; each gets a label beside it with its name, its area and its perimeter, worked out from
//! the outline. The label keeps a link to its outline and the space's name as user text. Hatching
//! and a level are not in this slice, and the label does not yet follow its outline when the
//! outline changes.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::architecture::slab::ring;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_kernel::Point;

const NAME_OPTION: &str = "Name";
const DEFAULT_NAME: &str = "Space";

/// The user text keys of a space's label: the outline it names, and the space's name.
pub const OUTLINE_KEY: &str = ".curva.va.space.outline";
pub const NAME_KEY: &str = ".curva.va.space.name";

/// The area inside a closed outline in its plane, in the outline's own units squared.
#[must_use]
pub fn area(outline: &[Point]) -> f64 {
    let twice: f64 = outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(p, q)| p[0] * q[1] - q[0] * p[1])
        .sum();
    twice.abs() / 2.0
}

/// The length of a closed outline, in its own units.
#[must_use]
pub fn perimeter(outline: &[Point]) -> f64 {
    outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(p, q)| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt())
        .sum()
}

/// The recipe.
#[derive(Default)]
pub struct Space;

impl Recipe for Space {
    const NAME: &'static str = "space";
    /// `Name`: the space's name, shown on its label.
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(NAME_OPTION, DEFAULT_NAME)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.space.curves").curves()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let name = cx.name(NAME_OPTION);
        let height = usual_height(cx.doc);
        let [x, y] = cx.plane();
        // Millimetres per model unit: converts lengths and areas to metres.
        let per_unit = cx.doc.state().unit.millimetres() / 1000.0;
        let mut made = Made::default();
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
            let [low, high] = bounds(&outline);
            let centre = std::array::from_fn(|k| (low[k] + high[k]) / 2.0);
            let words = format!(
                "{name}\n{:.2} m2\n{:.2} m",
                area(&outline) * per_unit * per_unit,
                perimeter(&outline) * per_unit,
            );
            let text = Text {
                content: words,
                origin: centre,
                x,
                y,
                height,
                font: None,
                align: TextAlign::Centre,
                style: cx.doc.current_annotation_style(),
            };
            links.push((
                made.add.len(),
                vec![
                    (OUTLINE_KEY.to_owned(), id.to_string()),
                    (NAME_KEY.to_owned(), name.clone()),
                ],
            ));
            made.add.push(Shape::Annotation(Annotation::Text(text)));
        }
        if !links.is_empty() {
            made.edits.push(Edit::UserText(links));
        }
        Ok(made)
    }
}

/// The corners of the box a set of points lies in.
fn bounds(points: &[Point]) -> [Point; 2] {
    points
        .iter()
        .fold([[f64::MAX; 3], [f64::MIN; 3]], |[lo, hi], p| {
            [
                std::array::from_fn(|k| lo[k].min(p[k])),
                std::array::from_fn(|k| hi[k].max(p[k])),
            ]
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(width: f64, height: f64) -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [width, 0.0, 0.0],
            [width, height, 0.0],
            [0.0, height, 0.0],
        ]
    }

    #[test]
    fn area_and_perimeter_of_a_rectangle() {
        let outline = square(6000.0, 4000.0);
        assert!((area(&outline) - 24_000_000.0).abs() < 1e-6);
        assert!((perimeter(&outline) - 20_000.0).abs() < 1e-6);
    }

    #[test]
    fn a_repeated_first_point_changes_neither() {
        let mut outline = square(2.0, 3.0);
        outline.push(outline[0]);
        assert!((area(&outline) - 6.0).abs() < 1e-9);
        assert!((perimeter(&outline) - 10.0).abs() < 1e-9);
    }

    #[test]
    fn a_space_gets_a_label_with_its_area_and_perimeter() {
        use curva_document::{Document, Shape};
        use curva_kernel::Curve;
        let mut doc = Document::default();
        let corners = square(6000.0, 4000.0);
        let outline = doc.add(Curve::polyline(corners, true).unwrap());
        doc.select(&[outline]);
        crate::commands::run(&mut doc, &["Space"]);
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
}
