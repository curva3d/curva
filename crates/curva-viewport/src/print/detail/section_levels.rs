//! A section's level marks: a thin line across the section at each level it passes, with the level's name and
//! height at its right end. The current level's line is heavier. A label is as tall as its paper size at the
//! drawing's scale, and a label close above a lower one is raised, so two levels close together do not write over
//! each other; the line stays at its level. Marks are not objects, so they have no source.

use curva_document::annotation::LINE_SPACING;

/// A label's capitals on paper, in millimetres.
pub(super) const LABEL_MM: f64 = 2.5;

/// The line runs this far past the section's width at each end, as a share of that width.
const MARGIN: f64 = 0.05;

/// One level in a section, in the section plane: its line along `s`, and where its label starts.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LevelMark {
    /// The level's name.
    pub(super) name: String,
    /// The level's height, which its line is drawn at.
    pub(super) z: f64,
    /// Whether it is the model's current level.
    pub(super) current: bool,
    /// The line's two ends, as `[s, z]`.
    pub(super) line: [[f64; 2]; 2],
    /// Where the label starts, as `[s, z]`: beyond the line's right end, raised clear of the label below.
    pub(super) label_at: [f64; 2],
}

/// The levels a section passes, lowest first. `levels` are `(name, height, is_current)` in model units, in any
/// order; a level is marked when its height lies within `z`. `s` is the section's extent along its line, and
/// `height` is the label's text height in model units.
pub(super) fn level_marks(
    levels: &[(String, f64, bool)],
    s: (f64, f64),
    z: (f64, f64),
    height: f64,
) -> Vec<LevelMark> {
    let margin = (s.1 - s.0) * MARGIN;
    let (line_start, line_end) = (s.0 - margin, s.1 + margin);
    let label_s = s.1 + margin + height * 0.5;
    let gap = height * LINE_SPACING;
    let mut inside: Vec<&(String, f64, bool)> = levels
        .iter()
        .filter(|(_, h, _)| *h >= z.0 && *h <= z.1)
        .collect();
    inside.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut marks: Vec<LevelMark> = Vec::new();
    for (name, h, current) in inside {
        let label_z = match marks.last() {
            Some(lower) if h - lower.label_at[1] < gap => lower.label_at[1] + gap,
            _ => *h,
        };
        marks.push(LevelMark {
            name: name.clone(),
            z: *h,
            current: *current,
            line: [[line_start, *h], [line_end, *h]],
            label_at: [label_s, label_z],
        });
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::print::plan::text_model_height;

    /// Text 2.5 mm tall on paper is 125 model mm at 1:50 and 250 at 1:100; in a metre model it is in metres.
    #[test]
    fn label_text_is_its_paper_height_at_the_drawing_scale() {
        assert!((text_model_height(LABEL_MM, 50.0, 1.0) - 125.0).abs() < 1e-9);
        assert!((text_model_height(LABEL_MM, 100.0, 1.0) - 250.0).abs() < 1e-9);
        assert!((text_model_height(LABEL_MM, 50.0, 1000.0) - 0.125).abs() < 1e-12);
        assert!((text_model_height(LABEL_MM, 100.0, 1000.0) - 0.25).abs() < 1e-12);
    }

    /// Levels at 0 and 100 mm at 1:50 are 125 mm labels: the upper label is raised clear of the lower one, its
    /// line still at 100 mm. At 1:100 the labels are twice as tall, so the upper one is raised further.
    #[test]
    fn two_close_levels_keep_their_lines_and_raise_their_labels() {
        let levels = [
            ("Level 2".to_string(), 100.0, true),
            ("Level 1".to_string(), 0.0, false),
        ];
        let at_50 = level_marks(
            &levels,
            (0.0, 1000.0),
            (-10.0, 200.0),
            text_model_height(LABEL_MM, 50.0, 1.0),
        );
        assert_eq!(at_50[0].name, "Level 1");
        assert_eq!(at_50[1].z, 100.0);
        assert!(at_50[1].current);
        assert_eq!(at_50[1].line[0][1], 100.0);
        assert!((at_50[1].label_at[1] - 200.0).abs() < 1e-9);
        let at_100 = level_marks(
            &levels,
            (0.0, 1000.0),
            (-10.0, 200.0),
            text_model_height(LABEL_MM, 100.0, 1.0),
        );
        assert!((at_100[1].label_at[1] - 400.0).abs() < 1e-9);
    }

    /// In a metre model, levels 3 m apart keep their labels at their lines at 1:50.
    #[test]
    fn distant_levels_in_a_metre_model_keep_their_labels_at_their_lines() {
        let levels = [
            ("Ground".to_string(), 0.0, false),
            ("First".to_string(), 3.0, true),
        ];
        let marks = level_marks(
            &levels,
            (0.0, 10.0),
            (-1.0, 4.0),
            text_model_height(LABEL_MM, 50.0, 1000.0),
        );
        assert_eq!(marks.len(), 2);
        assert!((marks[1].label_at[1] - 3.0).abs() < 1e-12);
    }

    /// The line runs 5% of the section's width past each end, and the label starts past the right end.
    #[test]
    fn the_line_runs_past_both_ends_and_the_label_starts_after_the_right_end() {
        let levels = [("Roof".to_string(), 6.0, false)];
        let marks = level_marks(&levels, (0.0, 10.0), (0.0, 9.0), 0.5);
        assert!((marks[0].line[0][0] + 0.5).abs() < 1e-12);
        assert!((marks[0].line[1][0] - 10.5).abs() < 1e-12);
        assert!((marks[0].label_at[0] - 10.75).abs() < 1e-12);
    }

    /// Only the levels within the section's height are marked.
    #[test]
    fn levels_outside_the_section_are_not_marked() {
        let levels = [
            ("Cellar".to_string(), -3.0, false),
            ("Roof".to_string(), 12.0, false),
        ];
        assert!(level_marks(&levels, (0.0, 10.0), (0.0, 9.0), 0.1).is_empty());
    }
}
