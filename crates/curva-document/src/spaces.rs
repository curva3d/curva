//! Spaces: a closed outline made a space, with a label beside it showing its name, area and
//! perimeter (spec `visualarq-documentation.md` §2). The label keeps a link to its outline as user
//! text, and is refreshed from it in `refresh_history`, so the words and place follow the outline.

use crate::annotation::Annotation;
use crate::{Document, Shape};
use curva_kernel::Point;
use std::sync::Arc;

/// The user text key a space's label keeps the id of its outline under.
pub const OUTLINE_KEY: &str = ".curva.va.space.outline";
/// The user text key a space's label keeps the space's name under.
pub const NAME_KEY: &str = ".curva.va.space.name";
/// The user text key a space's label keeps the space's height under.
pub const HEIGHT_KEY: &str = ".curva.va.space.height";
/// The user text key a space's label keeps the name of the level it was made on under.
pub const LEVEL_KEY: &str = ".curva.va.space.level";
/// The user text key that marks a table of spaces, whose lines follow the spaces.
pub const TABLE_KEY: &str = ".curva.va.table";
/// The user text key a table keeps the kinds of opening or member it counts under: `Label=type`
/// pairs, `;` apart.
pub const KINDS_KEY: &str = ".curva.va.table.kinds";
/// The user text key a table keeps the ids of the columns picked for it under, `,` apart.
pub const COLUMNS_KEY: &str = ".curva.va.table.columns";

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

/// The words of a space's label: its name, its area in square metres and its perimeter in metres.
#[must_use]
pub fn words(name: &str, outline: &[Point], millimetres_per_unit: f64) -> String {
    let metres = millimetres_per_unit / 1000.0;
    format!(
        "{name}\n{:.2} m2\n{:.2} m",
        area(outline) * metres * metres,
        perimeter(outline) * metres,
    )
}

/// The middle of the box a set of points lies in: where a space's label goes.
#[must_use]
pub fn centre(points: &[Point]) -> Point {
    let (low, high) = points
        .iter()
        .fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| {
            (
                std::array::from_fn(|k| lo[k].min(p[k])),
                std::array::from_fn(|k| hi[k].max(p[k])),
            )
        });
    std::array::from_fn(|k| (low[k] + high[k]) / 2.0)
}

impl Document {
    /// Brings each space label's words and place up to date with its outline, and writes only
    /// the labels that changed. A label whose outline is gone keeps its words and place.
    pub(crate) fn refresh_spaces(&mut self) {
        let per_unit = self.state.unit.millimetres();
        for index in 0..self.state.objects.len() {
            let Some(outline_id) = self.state.objects[index]
                .user_text
                .get(OUTLINE_KEY)
                .and_then(|id| id.parse::<u64>().ok())
            else {
                continue;
            };
            let Shape::Annotation(Annotation::Text(text)) = &self.state.objects[index].shape else {
                continue;
            };
            let Some(points) = self
                .state
                .objects
                .iter()
                .find(|o| o.id == outline_id)
                .and_then(|o| o.shape.curve())
                .and_then(|curve| curve.sample().ok())
            else {
                continue;
            };
            let name = self.state.objects[index]
                .user_text
                .get(NAME_KEY)
                .cloned()
                .unwrap_or_default();
            let content = words(&name, &points, per_unit);
            let origin = centre(&points);
            if content == text.content && origin == text.origin {
                continue;
            }
            let mut moved = text.clone();
            moved.content = content;
            moved.origin = origin;
            Arc::make_mut(&mut self.state.objects[index]).shape =
                Shape::Annotation(Annotation::Text(moved));
        }
        self.refresh_tables();
    }

    /// Brings each table's lines up to date with the spaces and openings, and writes only a table
    /// that changed.
    fn refresh_tables(&mut self) {
        for index in 0..self.state.objects.len() {
            let object = &self.state.objects[index];
            if !object.user_text.contains_key(TABLE_KEY) {
                continue;
            }
            let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
                continue;
            };
            let kinds = object.user_text.get(KINDS_KEY).cloned().unwrap_or_default();
            let columns = ids(object.user_text.get(COLUMNS_KEY).map_or("", String::as_str));
            let words = table_words(self, &kinds, &columns);
            if text.content == words {
                continue;
            }
            let mut moved = text.clone();
            moved.content = words;
            Arc::make_mut(&mut self.state.objects[index]).shape =
                Shape::Annotation(Annotation::Text(moved));
        }
    }
}

/// The lines of a table: each space's name and area, in the order their labels were made, and
/// their total area; then each kind of opening or member in `kinds`, counted by its type; then the
/// columns in `columns` still in the model; then a total of those counts.
#[must_use]
pub fn table_words(doc: &Document, kinds: &str, columns: &[u64]) -> String {
    let metres = doc.state().unit.millimetres() / 1000.0;
    let spaces: Vec<(String, f64)> = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.user_text.contains_key(OUTLINE_KEY))
        .filter_map(|o| {
            let name = o.user_text.get(NAME_KEY).cloned().unwrap_or_default();
            let outline_id: u64 = o.user_text.get(OUTLINE_KEY)?.parse().ok()?;
            let points = doc
                .state()
                .objects
                .iter()
                .find(|s| s.id == outline_id)
                .and_then(|s| s.shape.curve())
                .and_then(|curve| curve.sample().ok())?;
            Some((name, area(&points) * metres * metres))
        })
        .collect();
    let mut lines: Vec<String> = spaces
        .iter()
        .map(|(name, size)| format!("{name}\t{size:.2} m2"))
        .collect();
    if !spaces.is_empty() {
        let total: f64 = spaces.iter().map(|(_, size)| size).sum();
        lines.push(format!("Total area\t{total:.2} m2"));
    }
    let counted: Vec<(&str, usize)> = kinds
        .split(';')
        .filter_map(|pair| pair.split_once('='))
        .map(|(label, kind)| (label, count_of(doc, kind)))
        .collect();
    let picked = columns
        .iter()
        .filter(|id| doc.state().objects.iter().any(|o| o.id == **id))
        .count();
    for (label, count) in &counted {
        lines.push(format!("{label}\t{count}"));
    }
    if !columns.is_empty() {
        lines.push(format!("Columns\t{picked}"));
    }
    if !counted.is_empty() || !columns.is_empty() {
        let total: usize = counted.iter().map(|(_, count)| count).sum::<usize>() + picked;
        lines.push(format!("Total\t{total}"));
    }
    lines.join("\n")
}

/// How many objects are of the OPO type `kind`.
fn count_of(doc: &Document, kind: &str) -> usize {
    doc.state()
        .objects
        .iter()
        .filter(|o| matches!(&o.shape, Shape::Opo(opo) if opo.opo_type == kind))
        .count()
}

/// The ids in a comma-separated list, as a table keeps the columns picked for it.
fn ids(list: &str) -> Vec<u64> {
    list.split(',').filter_map(|id| id.parse().ok()).collect()
}

/// Whether `at`, taken in plan (x and y), lies inside a closed flat outline, by ray casting.
#[must_use]
pub fn holds(outline: &[Point], at: Point) -> bool {
    let mut inside = false;
    for (p, q) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let crosses = (p[1] > at[1]) != (q[1] > at[1]);
        if crosses && at[0] < (q[0] - p[0]) * (at[1] - p[1]) / (q[1] - p[1]) + p[0] {
            inside = !inside;
        }
    }
    inside
}

/// A room found from a point: its outline, and the outlines inside it that are not rooms of their
/// own, such as a column or a stair well.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    /// The outline the point is in, as the smallest of the outlines holding it.
    pub outline: Vec<Point>,
    /// The outlines directly inside `outline` that do not hold the point.
    pub holes: Vec<Vec<Point>>,
}

/// The room a point is in, from closed flat outlines (such as a loop of walls' inner faces), each
/// given as ordered points in one plane. The room is the smallest outline holding the point, and
/// its holes are the outlines directly inside it that do not hold the point. `None` when no
/// outline holds the point.
#[must_use]
pub fn enclosing_region(outlines: &[Vec<Point>], at: Point) -> Option<Region> {
    let outer = outlines
        .iter()
        .filter(|outline| outline.len() >= 3 && holds(outline, at))
        .min_by(|a, b| area(a).total_cmp(&area(b)))?;
    let holes = outlines
        .iter()
        .filter(|hole| hole.len() >= 3 && !std::ptr::eq(*hole, outer))
        .filter(|hole| holds(outer, hole[0]) && !holds(hole, at))
        .filter(|hole| {
            // Directly inside: no other outline holds this one between it and the room.
            !outlines.iter().any(|between| {
                !std::ptr::eq(between, *hole)
                    && !std::ptr::eq(between, outer)
                    && holds(between, hole[0])
                    && holds(outer, between[0])
                    && area(between) < area(outer)
                    && area(between) > area(hole)
            })
        })
        .cloned()
        .collect();
    Some(Region {
        outline: outer.clone(),
        holes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::annotation::Text;
    use curva_kernel::Curve;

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
    fn the_label_follows_its_outline_when_it_is_stretched() {
        let mut doc = Document::default();
        let outline = doc.add(Curve::polyline(square(6000.0, 4000.0), true).unwrap());
        let label = doc.add_annotation(Annotation::Text(Text {
            content: String::new(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 100.0,
            font: None,
            align: crate::annotation::TextAlign::Centre,
            style: 0,
        }));
        doc.add_user_text(
            label,
            &[
                (OUTLINE_KEY.to_owned(), outline.to_string()),
                (NAME_KEY.to_owned(), "Kitchen".to_owned()),
            ],
        );
        doc.refresh_history();
        assert!(words_of(&doc, label).contains("24.00 m2"));
        doc.replace_shape(
            outline,
            Shape::Curve(Curve::polyline(square(3000.0, 4000.0), true).unwrap()),
        );
        doc.refresh_history();
        let content = words_of(&doc, label);
        assert!(content.starts_with("Kitchen\n12.00 m2"), "{content}");
    }

    fn words_of(doc: &Document, id: u64) -> String {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod room_tests {
    use super::*;

    fn square(x: f64, y: f64, side: f64) -> Vec<Point> {
        vec![
            [x, y, 0.0],
            [x + side, y, 0.0],
            [x + side, y + side, 0.0],
            [x, y + side, 0.0],
        ]
    }

    #[test]
    fn a_point_in_the_room_gets_the_room_with_the_column_as_its_hole() {
        let room = square(0.0, 0.0, 10.0);
        let column = square(4.0, 4.0, 2.0);
        let region = enclosing_region(&[room.clone(), column.clone()], [1.0, 1.0, 0.0]).unwrap();
        assert_eq!(region.outline, room);
        assert_eq!(region.holes, vec![column]);
    }

    #[test]
    fn a_point_in_a_hole_gets_the_hole_as_the_room() {
        let room = square(0.0, 0.0, 10.0);
        let column = square(4.0, 4.0, 2.0);
        let region = enclosing_region(&[room, column.clone()], [5.0, 5.0, 0.0]).unwrap();
        assert_eq!(region.outline, column);
        assert!(region.holes.is_empty());
    }

    #[test]
    fn a_point_outside_every_outline_gets_no_room() {
        let room = square(0.0, 0.0, 10.0);
        assert!(enclosing_region(&[room], [20.0, 20.0, 0.0]).is_none());
    }

    #[test]
    fn only_the_directly_inner_outline_is_a_hole() {
        let room = square(0.0, 0.0, 10.0);
        let middle = square(1.0, 1.0, 8.0);
        let inner = square(3.0, 3.0, 2.0);
        let region =
            enclosing_region(&[room.clone(), middle.clone(), inner], [0.5, 0.5, 0.0]).unwrap();
        assert_eq!(region.outline, room);
        assert_eq!(region.holes, vec![middle]);
    }
}
