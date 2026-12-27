//! Spaces as a whole: the order to number them in as one walks the rooms, the areas per usage and
//! per level with their totals, and the note for a space under its minimum area or height. These
//! work on plain numbers, so the same rules serve the labels, the Properties panel and tables.

/// The order to walk rooms in, as indices into `centres` (each room's centre in plan). It starts
/// at the room nearest the lower left of the plan, and each next room is the nearest one not yet
/// walked to the last. A tie goes to the lower index, so the order is the same each time.
#[must_use]
pub fn walking_order(centres: &[[f64; 2]]) -> Vec<usize> {
    let count = centres.len();
    let mut order = Vec::with_capacity(count);
    if count == 0 {
        return order;
    }
    let lower_left = (0..count).min_by(|&a, &b| {
        centres[a][1]
            .total_cmp(&centres[b][1])
            .then(centres[a][0].total_cmp(&centres[b][0]))
            .then(a.cmp(&b))
    });
    let Some(mut last) = lower_left else {
        return order;
    };
    let mut walked = vec![false; count];
    walked[last] = true;
    order.push(last);
    while order.len() < count {
        let from = centres[last];
        let next = (0..count).filter(|&i| !walked[i]).min_by(|&a, &b| {
            let distance = |i: usize| {
                let (dx, dy) = (centres[i][0] - from[0], centres[i][1] - from[1]);
                dx * dx + dy * dy
            };
            distance(a).total_cmp(&distance(b)).then(a.cmp(&b))
        });
        let Some(next) = next else {
            break;
        };
        walked[next] = true;
        order.push(next);
        last = next;
    }
    order
}

/// One space's area for the totals: its level's name, its usage (`Usable` or `Built`) and its area in
/// square metres.
#[derive(Clone, Debug, PartialEq)]
pub struct SpaceArea {
    /// The name of the level the space is on; empty for none.
    pub level: String,
    /// The area type: `Usable` or `Built`.
    pub usage: String,
    /// The area in square metres.
    pub square_metres: f64,
}

/// One usage on one level: how many spaces and their total area.
#[derive(Clone, Debug, PartialEq)]
pub struct UsageTotal {
    /// The area type.
    pub usage: String,
    /// How many spaces of this usage are on the level.
    pub count: usize,
    /// Their total area in square metres.
    pub square_metres: f64,
}

/// One level's totals: each usage in the order the spaces first show it, and the level's total.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelTotal {
    /// The name of the level.
    pub level: String,
    /// Each usage on the level.
    pub usages: Vec<UsageTotal>,
    /// The level's total area in square metres, all usages together.
    pub square_metres: f64,
}

/// The totals of the spaces: per level, in the order the spaces first show each level, the areas per
/// usage with the level's total; and the total of all spaces at the end.
#[must_use]
pub fn area_totals(spaces: &[SpaceArea]) -> (Vec<LevelTotal>, f64) {
    let mut levels: Vec<LevelTotal> = Vec::new();
    for space in spaces {
        let index = match levels.iter().position(|l| l.level == space.level) {
            Some(index) => index,
            None => {
                levels.push(LevelTotal {
                    level: space.level.clone(),
                    usages: Vec::new(),
                    square_metres: 0.0,
                });
                levels.len() - 1
            }
        };
        let level = &mut levels[index];
        level.square_metres += space.square_metres;
        match level.usages.iter_mut().find(|u| u.usage == space.usage) {
            Some(usage) => {
                usage.count += 1;
                usage.square_metres += space.square_metres;
            }
            None => level.usages.push(UsageTotal {
                usage: space.usage.clone(),
                count: 1,
                square_metres: space.square_metres,
            }),
        }
    }
    let total = levels.iter().map(|l| l.square_metres).sum();
    (levels, total)
}

/// The note a space shows when it is under its minimum area or height, or `None` when it is not, or
/// when it has no minimum set. A space exactly at its minimum is not under it. Areas are in square
/// metres, heights in metres.
#[must_use]
pub fn minimum_note(
    square_metres: f64,
    height_metres: Option<f64>,
    minimum_area: Option<f64>,
    minimum_height: Option<f64>,
) -> Option<String> {
    let mut notes = Vec::new();
    if let Some(minimum) = minimum_area.filter(|m| square_metres < *m) {
        notes.push(format!(
            "Under minimum area: {square_metres:.2} m² of {minimum:.2} m²"
        ));
    }
    if let (Some(height), Some(minimum)) = (height_metres, minimum_height) {
        if height < minimum {
            notes.push(format!(
                "Under minimum height: {height:.2} m of {minimum:.2} m"
            ));
        }
    }
    (!notes.is_empty()).then(|| notes.join("; "))
}

#[cfg(test)]
mod tests {
    use super::{SpaceArea, area_totals, minimum_note, walking_order};

    #[test]
    fn rooms_are_walked_from_the_lower_left_in_a_snake() {
        // A 2 x 2 grid of room centres, 10 m apart: the lower left first, then the nearest unwalked.
        let centres = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0], [10.0, 10.0]];
        assert_eq!(walking_order(&centres), vec![0, 1, 3, 2]);
    }

    #[test]
    fn a_single_room_is_numbered_one_and_none_gives_nothing() {
        assert_eq!(walking_order(&[[5.0, 5.0]]), vec![0]);
        assert!(walking_order(&[]).is_empty());
    }

    #[test]
    fn a_row_is_walked_from_its_left_end_each_next_room_the_nearest() {
        // Rooms 0..4 along a row at 3, 0, 9, 6 metres: walked from 0 m to 9 m.
        let centres = [[3.0, 0.0], [0.0, 0.0], [9.0, 0.0], [6.0, 0.0]];
        assert_eq!(walking_order(&centres), vec![1, 0, 3, 2]);
    }

    fn space(level: &str, usage: &str, m2: f64) -> SpaceArea {
        SpaceArea {
            level: level.to_owned(),
            usage: usage.to_owned(),
            square_metres: m2,
        }
    }

    #[test]
    fn areas_are_totalled_per_usage_and_per_level_with_the_grand_total() {
        // Ground: Usable 10.0 + 5.5 = 15.5, Built 20.0; level 35.5. First: Usable 8.0.
        let spaces = [
            space("Ground", "Usable", 10.0),
            space("Ground", "Built", 20.0),
            space("First", "Usable", 8.0),
            space("Ground", "Usable", 5.5),
        ];
        let (levels, total) = area_totals(&spaces);
        assert_eq!(levels.len(), 2);
        assert_eq!(levels[0].level, "Ground");
        assert_eq!(levels[0].usages[0].usage, "Usable");
        assert_eq!(levels[0].usages[0].count, 2);
        assert!((levels[0].usages[0].square_metres - 15.5).abs() < 1e-9);
        assert_eq!(levels[0].usages[1].usage, "Built");
        assert!((levels[0].usages[1].square_metres - 20.0).abs() < 1e-9);
        assert!((levels[0].square_metres - 35.5).abs() < 1e-9);
        assert!((levels[1].square_metres - 8.0).abs() < 1e-9);
        assert!((total - 43.5).abs() < 1e-9);
    }

    #[test]
    fn a_space_under_its_minimum_area_or_height_has_a_note_and_one_at_it_has_none() {
        // 4.00 m² of a 6 m² minimum, 2.40 m of a 2.50 m minimum: both under.
        let note = minimum_note(4.0, Some(2.4), Some(6.0), Some(2.5)).expect("a note");
        assert_eq!(
            note,
            "Under minimum area: 4.00 m² of 6.00 m²; Under minimum height: 2.40 m of 2.50 m"
        );
        // Exactly at the minimum, and with none set, there is no note.
        assert_eq!(minimum_note(6.0, Some(2.5), Some(6.0), Some(2.5)), None);
        assert_eq!(minimum_note(4.0, None, None, None), None);
    }
}

#[cfg(test)]
mod label_tests {
    use crate::spaces::{LabelFacts, label_words};

    fn facts(number: Option<usize>) -> LabelFacts<'static> {
        LabelFacts {
            name: "Kitchen",
            outline: &[
                [0.0, 0.0, 0.0],
                [4000.0, 0.0, 0.0],
                [4000.0, 3000.0, 0.0],
                [0.0, 3000.0, 0.0],
            ],
            extra: 0.0,
            height: None,
            level: "",
            per_unit: 1.0,
            number,
        }
    }

    #[test]
    fn a_label_shows_the_walking_number_and_keeps_the_field_when_there_is_none() {
        assert_eq!(
            label_words("%<number>% %<name>%", &facts(Some(3))),
            "3 Kitchen"
        );
        assert_eq!(
            label_words("%<number>% %<name>%", &facts(None)),
            "%<number>% Kitchen"
        );
    }
}

/// The note of a space under its minimums, read from its user text: the minimum area is in the
/// model's unit squared and the minimum height in the model's unit, and a space with a minimum
/// set that it is under gets a note. The space's height is in millimetres, as its label keeps it.
/// The areas and heights compare in metres.
#[must_use]
pub fn note_of(
    user_text: &std::collections::BTreeMap<String, String>,
    points: &[curva_kernel::Point],
    extra: f64,
    height: Option<f64>,
    per_unit: f64,
) -> Option<String> {
    let minimum = |key: &str| user_text.get(key).and_then(|text| text.parse::<f64>().ok());
    let square = crate::spaces::square_metres(crate::spaces::area(points) + extra, per_unit);
    minimum_note(
        square,
        height.map(|h| h / 1000.0),
        minimum(crate::spaces::MIN_AREA_KEY).map(|a| crate::spaces::square_metres(a, per_unit)),
        minimum(crate::spaces::MIN_HEIGHT_KEY).map(|h| crate::spaces::metres(h, per_unit)),
    )
}

/// A space's label words with its minimum note under them, when it is under one.
#[must_use]
pub fn content_with_note(
    content: String,
    user_text: &std::collections::BTreeMap<String, String>,
    points: &[curva_kernel::Point],
    extra: f64,
    height: Option<f64>,
    per_unit: f64,
) -> String {
    match note_of(user_text, points, extra, height, per_unit) {
        Some(note) => format!("{content}\n{note}"),
        None => content,
    }
}

#[cfg(test)]
mod minimum_tests {
    use super::{content_with_note, note_of};
    use crate::spaces::{MIN_AREA_KEY, MIN_HEIGHT_KEY};
    use std::collections::BTreeMap;

    /// A room 4000 by 3000 units with 12 m² and a height of 2400 units.
    fn room(per_unit: f64) -> Vec<[f64; 3]> {
        let (w, d) = (4000.0 / per_unit, 3000.0 / per_unit);
        vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, d, 0.0], [0.0, d, 0.0]]
    }

    #[test]
    fn a_millimetre_room_under_a_16_m2_and_2_5_m_minimum_has_a_note() {
        let mut text = BTreeMap::new();
        text.insert(MIN_AREA_KEY.to_owned(), "16000000".to_owned());
        text.insert(MIN_HEIGHT_KEY.to_owned(), "2500".to_owned());
        let note = note_of(&text, &room(1.0), 0.0, Some(2400.0), 1.0).expect("a note");
        assert_eq!(
            note,
            "Under minimum area: 12.00 m² of 16.00 m²; Under minimum height: 2.40 m of 2.50 m"
        );
    }

    #[test]
    fn a_metre_room_gives_the_same_note_with_minimums_in_metres() {
        let mut text = BTreeMap::new();
        text.insert(MIN_AREA_KEY.to_owned(), "16".to_owned());
        text.insert(MIN_HEIGHT_KEY.to_owned(), "2.5".to_owned());
        let note = note_of(&text, &room(1000.0), 0.0, Some(2400.0), 1000.0).expect("a note");
        assert_eq!(
            note,
            "Under minimum area: 12.00 m² of 16.00 m²; Under minimum height: 2.40 m of 2.50 m"
        );
    }

    #[test]
    fn no_minimum_set_leaves_the_label_as_it_is() {
        let text = BTreeMap::new();
        assert_eq!(
            content_with_note(
                "Kitchen".to_owned(),
                &text,
                &room(1.0),
                0.0,
                Some(2400.0),
                1.0
            ),
            "Kitchen"
        );
    }
}

/// Whether a plan point lies inside a closed outline, in plan (even-odd).
#[must_use]
pub fn inside_outline(at: curva_kernel::Point, outline: &[curva_kernel::Point]) -> bool {
    let p = [at[0], at[1]];
    let mut inside = false;
    let Some(mut j) = outline.len().checked_sub(1) else {
        return false;
    };
    for i in 0..outline.len() {
        let (a, b) = (outline[i], outline[j]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod inside_tests {
    use super::inside_outline;

    #[test]
    fn a_point_inside_a_room_is_inside_it_and_one_outside_is_not() {
        let room = [
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 3000.0, 0.0],
            [0.0, 3000.0, 0.0],
        ];
        assert!(inside_outline([2000.0, 1500.0, 0.0], &room));
        assert!(!inside_outline([5000.0, 1500.0, 0.0], &room));
    }
}
