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
/// Whether a table has its totals lines: `0` for off. A table without the key has them.
pub const TOTALS_KEY: &str = ".curva.va.table.totals";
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
            let totals = object.user_text.get(TOTALS_KEY).is_none_or(|v| v != "0");
            let words = table_words_with(self, &kinds, &columns, totals);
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
    table_words_with(doc, kinds, columns, true)
}

/// The lines of a table, with its totals lines when `totals` is set.
pub fn table_words_with(doc: &Document, kinds: &str, columns: &[u64], totals: bool) -> String {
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
    if totals && !spaces.is_empty() {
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
    if totals && (!counted.is_empty() || !columns.is_empty()) {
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

    #[test]
    fn a_table_follows_a_space_when_the_space_changes() {
        let mut doc = Document::default();
        let outline = doc.add(Curve::polyline(square(6000.0, 4000.0), true).unwrap());
        let text = || {
            Annotation::Text(Text {
                content: String::new(),
                origin: [0.0; 3],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: 100.0,
                font: None,
                align: crate::annotation::TextAlign::Centre,
                style: 0,
            })
        };
        let label = doc.add_annotation(text());
        doc.add_user_text(
            label,
            &[
                (OUTLINE_KEY.to_owned(), outline.to_string()),
                (NAME_KEY.to_owned(), "Kitchen".to_owned()),
            ],
        );
        let table = doc.add_annotation(text());
        doc.add_user_text(table, &[(TABLE_KEY.to_owned(), "1".to_owned())]);
        doc.refresh_history();
        assert!(words_of(&doc, table).contains("24.00 m2"));
        doc.replace_shape(
            outline,
            Shape::Curve(Curve::polyline(square(3000.0, 4000.0), true).unwrap()),
        );
        doc.refresh_history();
        let content = words_of(&doc, table);
        assert!(content.contains("12.00 m2"), "{content}");
    }

    #[test]
    fn a_table_without_totals_has_no_total_lines() {
        let doc = Document::default();
        let with = table_words_with(&doc, "Walls=IfcWall", &[], true);
        let without = table_words_with(&doc, "Walls=IfcWall", &[], false);
        assert!(with.contains("Total\t0"), "{with}");
        assert!(!without.contains("Total"), "{without}");
        assert!(without.contains("Walls\t0"), "{without}");
    }
}
