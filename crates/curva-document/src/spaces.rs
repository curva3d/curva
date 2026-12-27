//! Spaces: a closed outline made a space, with a label beside it showing its name, area and
//! perimeter (spec `visualarq-documentation.md` §2). The label keeps a link to its outline as user
//! text, and is refreshed from it in `refresh_history`, so the words and place follow the outline.

use crate::annotation::Annotation;
use crate::room_spaces::{ROOM_LEVEL_KEY, point_of, point_text};
use crate::{Document, Shape};
use curva_kernel::Point;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The user text key a space's label keeps the id of its outline under.
pub const OUTLINE_KEY: &str = ".curva.va.space.outline";
/// The user text key a space's label keeps the space's name under.
pub const NAME_KEY: &str = ".curva.va.space.name";
/// The user text key a space's label keeps the space's height under.
pub const HEIGHT_KEY: &str = ".curva.va.space.height";
/// The user text key a space's label keeps the name of the level it was made on under.
pub const LEVEL_KEY: &str = ".curva.va.space.level";

/// The user text key a space's label keeps its template under, when it is not the default.
pub const TEMPLATE_KEY: &str = ".curva.va.space.template";

/// The template a label has when none is kept: its name, area and perimeter, one to a line.
pub const DEFAULT_TEMPLATE: &str = "%<name>%\n%<area>%\n%<perimeter>%";

/// What a space's label template can show: the name, the area (with the walls' share, if Built),
/// the perimeter, the height and the level of the space.
pub struct LabelFacts<'a> {
    /// The space's name.
    pub name: &'a str,
    /// The space's outline.
    pub outline: &'a [Point],
    /// Area beyond the outline, from the walls, in the outline's units squared.
    pub extra: f64,
    /// The space's height in the model's units, if it has one.
    pub height: Option<f64>,
    /// The name of its level; empty for none.
    pub level: &'a str,
    /// Millimetres per model unit.
    pub per_unit: f64,
    /// The outlines of the holes in the space: courtyards, shafts and cores, not counted in its area.
    pub holes: &'a [Vec<Point>],
}

/// The words of a label: its template, with each field replaced. Fields are `name`, `area`,
/// `perimeter`, `height`, `level` and `volume`; any other name prints as it stands.
#[must_use]
pub fn label_words(template: &str, facts: &LabelFacts) -> String {
    crate::template::fill(template, |field| {
        let square = square_metres(
            area_within(facts.outline, facts.holes) + facts.extra,
            facts.per_unit,
        );
        match field {
            "name" => Some(facts.name.to_owned()),
            "area" => Some(m2_text(square)),
            "perimeter" => Some(m_text(metres(perimeter(facts.outline), facts.per_unit))),
            "height" => facts.height.map(|h| m_text(metres(h, facts.per_unit))),
            "level" => Some(facts.level.to_owned()),
            "volume" => facts
                .height
                .map(|h| format!("{:.2} m3", square * metres(h, facts.per_unit))),
            _ => None,
        }
    })
}

/// The area type a space keeps under, if it is Built: its usable area with the walls' share added.
/// A space without the key has a Usable area, measured to the wall faces.
pub const AREA_KEY: &str = ".curva.va.space.area";

/// The value of [`AREA_KEY`] for a Built area.
pub const AREA_BUILT: &str = "Built";

/// The offset of a space's label from the centre of its outline, as `x y z`. A label moved by
/// hand keeps this offset when the outline changes.
pub const LABEL_OFFSET_KEY: &str = ".curva.va.space.label.offset";

/// The origin the label had when the space last wrote it, as `x y z`. A label whose origin is
/// not this was moved by hand, and its offset is taken from where it now is.
pub const LABEL_AT_KEY: &str = ".curva.va.space.label.at";

/// The prefix of the keys that link a room space to its holes: `.N` is the number of the hole.
pub const HOLE_KEY: &str = ".curva.va.space.hole";

/// The offset a label keeps from the centre of its outline: the one stored, unless the label was
/// moved by hand since the space last wrote it, in which case its offset is where it now is.
fn label_offset(user_text: &BTreeMap<String, String>, origin: Point, base: Point) -> Point {
    let stored = user_text.get(LABEL_OFFSET_KEY).and_then(|t| point_of(t));
    let written = user_text.get(LABEL_AT_KEY).and_then(|t| point_of(t));
    match (stored, written) {
        (Some(offset), Some(at)) if at == origin => offset,
        _ => [
            origin[0] - base[0],
            origin[1] - base[1],
            origin[2] - base[2],
        ],
    }
}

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

/// An area in the document's units, as square metres: the conversion the space labels
/// and the Properties quantities all share.
#[must_use]
pub fn square_metres(area_units: f64, millimetres_per_unit: f64) -> f64 {
    let metres = millimetres_per_unit / 1000.0;
    area_units * metres * metres
}

/// A length in the document's units, as metres.
#[must_use]
pub fn metres(length_units: f64, millimetres_per_unit: f64) -> f64 {
    length_units * (millimetres_per_unit / 1000.0)
}

/// An area in square metres, to two places, with its unit: `24.00 m2`.
#[must_use]
pub fn m2_text(square_metres: f64) -> String {
    format!("{square_metres:.2} m2")
}

/// A length in metres, to two places, with its unit: `3.00 m`.
#[must_use]
pub fn m_text(metres: f64) -> String {
    format!("{metres:.2} m")
}

/// The words of a space's label: its name, its area in square metres and its perimeter in metres.
#[must_use]
pub fn words(name: &str, outline: &[Point], millimetres_per_unit: f64) -> String {
    words_with(name, outline, 0.0, millimetres_per_unit)
}

/// The words of a label as [`words`], with `extra` more area (in the outline's units squared) than
/// the outline holds: a Built area's share of the walls around it.
#[must_use]
pub fn words_with(name: &str, outline: &[Point], extra: f64, millimetres_per_unit: f64) -> String {
    format!(
        "{name}\n{}\n{}",
        m2_text(square_metres(area(outline) + extra, millimetres_per_unit)),
        m_text(metres(perimeter(outline), millimetres_per_unit)),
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
    /// Makes a space's area Built, or Usable again, as one undo step. Its label's words follow.
    /// False when the object is not a space's label.
    pub fn set_area_type(&mut self, label: u64, built: bool) -> bool {
        let Some(index) = self
            .state
            .objects
            .iter()
            .position(|o| o.id == label && o.user_text.contains_key(OUTLINE_KEY))
        else {
            return false;
        };
        let before = self.state.clone();
        let object = Arc::make_mut(&mut self.state.objects[index]);
        if built {
            object
                .user_text
                .insert(AREA_KEY.to_owned(), AREA_BUILT.to_owned());
        } else {
            object.user_text.remove(AREA_KEY);
        }
        self.refresh_history();
        self.record_change(before);
        true
    }

    /// Whether a space's label has a Built area.
    #[must_use]
    pub fn area_is_built(&self, label: u64) -> bool {
        self.state.objects.iter().any(|o| {
            o.id == label && o.user_text.get(AREA_KEY).map(String::as_str) == Some(AREA_BUILT)
        })
    }

    /// The area a space's label adds to its outline when it is Built: the walls' share, for a room
    /// space on a level. Zero for a Usable area, and for a drawn outline, which has no walls.
    fn built_extra_of(&self, index: usize, points: &[Point]) -> f64 {
        let user_text = &self.state.objects[index].user_text;
        if user_text.get(AREA_KEY).map(String::as_str) != Some(AREA_BUILT) {
            return 0.0;
        }
        let Some(level_text) = user_text.get(ROOM_LEVEL_KEY) else {
            return 0.0;
        };
        let level = match level_text.as_str() {
            "" => None,
            text => match text.parse::<u64>() {
                Ok(id) => Some(id),
                Err(_) => return 0.0,
            },
        };
        let walls = crate::rooms::level_walls(self, level);
        crate::rooms::built_extra(&walls, &crate::rooms::all_rooms(&walls), points)
    }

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
            let Shape::Annotation(Annotation::Text(text)) = self.state.objects[index].shape.clone()
            else {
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
            let extra = self.built_extra_of(index, &points);
            let holes = holes_of(&self.state.objects, &self.state.objects[index].user_text);
            let user_text = &self.state.objects[index].user_text;
            let template = user_text
                .get(TEMPLATE_KEY)
                .map_or(DEFAULT_TEMPLATE, String::as_str)
                .to_owned();
            let height = user_text
                .get(HEIGHT_KEY)
                .and_then(|text| text.parse::<f64>().ok());
            let level = user_text.get(LEVEL_KEY).cloned().unwrap_or_default();
            let content = label_words(
                &template,
                &LabelFacts {
                    name: &name,
                    outline: &points,
                    holes: &holes,
                    extra,
                    height,
                    level: &level,
                    per_unit,
                },
            );
            let base = label_point(&points);
            let offset = label_offset(&self.state.objects[index].user_text, text.origin, base);
            let origin = [
                base[0] + offset[0],
                base[1] + offset[1],
                base[2] + offset[2],
            ];
            let keys_ok = self.state.objects[index]
                .user_text
                .get(LABEL_OFFSET_KEY)
                .map(String::as_str)
                == Some(point_text(offset).as_str())
                && self.state.objects[index]
                    .user_text
                    .get(LABEL_AT_KEY)
                    .map(String::as_str)
                    == Some(point_text(origin).as_str());
            if content == text.content && origin == text.origin && keys_ok {
                continue;
            }
            let object = Arc::make_mut(&mut self.state.objects[index]);
            object
                .user_text
                .insert(LABEL_OFFSET_KEY.to_owned(), point_text(offset));
            object
                .user_text
                .insert(LABEL_AT_KEY.to_owned(), point_text(origin));
            let mut moved = text;
            moved.content = content;
            moved.origin = origin;
            object.shape = Shape::Annotation(Annotation::Text(moved));
        }
    }
}

impl Document {
    /// Sets user text `pairs` on the object `id`, replacing any value under the same key. Undone
    /// with the command that made the change, as its snapshot holds the whole document.
    pub fn add_user_text(&mut self, id: u64, pairs: &[(String, String)]) {
        if let Some(object) = self.state.objects.iter_mut().find(|o| o.id == id) {
            let object = Arc::make_mut(object);
            for (key, value) in pairs {
                object.user_text.insert(key.clone(), value.clone());
            }
        }
    }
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
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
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

/// A point inside a space's outline, where its label goes: the middle of the outline's box when it
/// lies inside, as before, else the middle of the widest run inside the outline. A U shape's notch
/// or a ring's courtyard is never where the words go.
#[must_use]
pub fn label_point(points: &[Point]) -> Point {
    let middle = centre(points);
    let ring: Vec<[f64; 2]> = points.iter().map(|p| [p[0], p[1]]).collect();
    if ring.len() < 3 || crate::outline_join::inside_ring([middle[0], middle[1]], &ring) {
        return middle;
    }
    let lo = ring
        .iter()
        .fold([f64::MAX; 2], |a, p| [a[0].min(p[0]), a[1].min(p[1])]);
    let hi = ring
        .iter()
        .fold([f64::MIN; 2], |a, p| [a[0].max(p[0]), a[1].max(p[1])]);
    const ROWS: usize = 24;
    const COLS: usize = 240;
    let mut best: Option<(f64, [f64; 2])> = None;
    for row in 0..=ROWS {
        let y = lo[1] + (hi[1] - lo[1]) * row as f64 / ROWS as f64;
        let mut start: Option<f64> = None;
        for col in 0..=COLS {
            let x = lo[0] + (hi[0] - lo[0]) * col as f64 / COLS as f64;
            let inside = crate::outline_join::inside_ring([x, y], &ring);
            match (inside, start) {
                (true, None) => start = Some(x),
                (false, Some(from)) => {
                    let run = x - from;
                    if best.is_none_or(|(length, _)| run > length) {
                        best = Some((run, [(from + x) / 2.0, y]));
                    }
                    start = None;
                }
                _ => {}
            }
        }
    }
    match best {
        Some((_, [x, y])) => [x, y, middle[2]],
        None => middle,
    }
}

#[cfg(test)]
mod label_point_tests {
    use super::*;

    #[test]
    fn a_u_shapes_label_is_inside_it_not_in_the_notch() {
        let u = [
            [0.0, 0.0, 0.0],
            [3000.0, 0.0, 0.0],
            [3000.0, 3000.0, 0.0],
            [2000.0, 3000.0, 0.0],
            [2000.0, 1000.0, 0.0],
            [1000.0, 1000.0, 0.0],
            [1000.0, 3000.0, 0.0],
            [0.0, 3000.0, 0.0],
        ];
        let at = label_point(&u);
        let ring: Vec<[f64; 2]> = u.iter().map(|p| [p[0], p[1]]).collect();
        assert!(
            crate::outline_join::inside_ring([at[0], at[1]], &ring),
            "the label is inside the U: {at:?}"
        );
    }

    #[test]
    fn a_plain_rectangles_label_stays_at_its_middle() {
        let rect = [
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 2000.0, 0.0],
            [0.0, 2000.0, 0.0],
        ];
        assert_eq!(label_point(&rect), centre(&rect));
    }
}

/// The key a room space's hole is linked by: the label's key with the hole's number.
#[must_use]
pub fn hole_key(index: usize) -> String {
    format!("{HOLE_KEY}.{index}")
}

/// The outlines of a space's holes, in the order they were linked: the inner outlines of its room,
/// each a curve the label keeps by id. A hole whose curve is gone is skipped.
#[must_use]
pub fn holes_of(
    objects: &[std::sync::Arc<crate::Object>],
    user_text: &std::collections::BTreeMap<String, String>,
) -> Vec<Vec<Point>> {
    let prefix = format!("{HOLE_KEY}.");
    let mut linked: Vec<(usize, u64)> = user_text
        .iter()
        .filter_map(|(key, value)| {
            let index = key.strip_prefix(prefix.as_str())?.parse::<usize>().ok()?;
            Some((index, value.parse::<u64>().ok()?))
        })
        .collect();
    linked.sort_unstable();
    linked
        .into_iter()
        .filter_map(|(_, id)| {
            objects
                .iter()
                .find(|o| o.id == id)?
                .shape
                .curve()?
                .sample()
                .ok()
        })
        .collect()
}

/// The area inside a space's outline, less the holes in it, in the outline's units squared.
#[must_use]
pub fn area_within(outline: &[Point], holes: &[Vec<Point>]) -> f64 {
    area(outline) - holes.iter().map(|hole| area(hole)).sum::<f64>()
}

#[cfg(test)]
mod hole_area_tests {
    use super::*;

    /// A square of `side` from `at` in both directions, closed.
    fn square(side: f64, at: f64) -> Vec<Point> {
        vec![
            [at, at, 0.0],
            [at + side, at, 0.0],
            [at + side, at + side, 0.0],
            [at, at + side, 0.0],
        ]
    }

    #[test]
    fn a_ten_metre_room_less_its_two_point_four_metre_core_is_94_24_m2_in_metres() {
        // The core is 2 m inside 200 mm walls each side: 2.4 m square, from 3.8 m.
        let room = square(10.0, 0.0);
        let core = square(2.4, 3.8);
        let area = square_metres(area_within(&room, &[core]), 1000.0);
        assert!((area - 94.24).abs() < 1e-9, "{area}");
    }

    #[test]
    fn a_ten_metre_room_less_its_two_point_four_metre_core_is_94_24_m2_in_millimetres() {
        let room = square(10000.0, 0.0);
        let core = square(2400.0, 3800.0);
        let area = square_metres(area_within(&room, &[core]), 1.0);
        assert!((area - 94.24).abs() < 1e-9, "{area}");
    }
}
