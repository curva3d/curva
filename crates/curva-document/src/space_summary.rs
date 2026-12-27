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
            outline: &[[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0], [0.0, 3000.0, 0.0]],
            extra: 0.0,
            height: None,
            level: "",
            per_unit: 1.0,
            number,
        }
    }

    #[test]
    fn a_label_shows_the_walking_number_and_keeps_the_field_when_there_is_none() {
        assert_eq!(label_words("%<number>% %<name>%", &facts(Some(3))), "3 Kitchen");
        assert_eq!(label_words("%<number>% %<name>%", &facts(None)), "%<number>% Kitchen");
    }
}
