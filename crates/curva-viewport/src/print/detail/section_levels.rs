//! A section's or elevation's level marks: a thin line across the model at each level it passes, with the level's
//! name and height at its right end. Every line has the same weight, so a print does not change with the current
//! level. A label is as tall as its paper size at the drawing's scale, and a label close above a lower one is
//! raised, so two levels close together do not write over each other; the line stays at its level. Marks are not
//! objects, so they have no source.

use super::{Scope, layer_faces, solid_shapes};
use crate::page_hatch::MODEL_VIEW_DENOMINATOR;
use crate::print::{Placing, PrintColour, plan, prints};
use curva_document::State;
use curva_document::annotation::LINE_SPACING;
use curva_document::annotation::{Text, TextAlign};
use curva_document::clipping::PlaneCut;
use curva_document::drawing::Mark;
use curva_document::shape::text_glyphs;
use curva_document::units::{LengthDisplay, format_length};
use curva_kernel::Point;

/// A label's capitals on paper, in millimetres.
pub(super) const LABEL_MM: f64 = 2.5;

/// The line runs this far past the model's width at each end, as a share of that width.
const MARGIN: f64 = 0.05;

/// One level in a view, in the view's plane: its line along `s`, and where its label starts.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LevelMark {
    /// The level's name.
    pub(super) name: String,
    /// The level's height, which its line is drawn at.
    pub(super) z: f64,
    /// The line's two ends, as `[s, z]`.
    pub(super) line: [[f64; 2]; 2],
    /// Where the label starts, as `[s, z]`: beyond the line's right end, raised clear of the label below.
    pub(super) label_at: [f64; 2],
}

/// The levels a view passes, lowest first. `levels` are `(name, height)` in model units, in any order; a level is
/// marked when its height lies within `z`. `s` is the model's extent along the view's line, and `height` is the
/// label's text height in model units.
pub(super) fn level_marks(
    levels: &[(String, f64)],
    s: (f64, f64),
    z: (f64, f64),
    height: f64,
) -> Vec<LevelMark> {
    let margin = (s.1 - s.0) * MARGIN;
    let (line_start, line_end) = (s.0 - margin, s.1 + margin);
    let label_s = s.1 + margin + height * 0.5;
    let gap = height * LINE_SPACING;
    let mut inside: Vec<&(String, f64)> = levels
        .iter()
        .filter(|(_, h)| *h >= z.0 && *h <= z.1)
        .collect();
    inside.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut marks: Vec<LevelMark> = Vec::new();
    for (name, h) in inside {
        let label_z = match marks.last() {
            Some(lower) if h - lower.label_at[1] < gap => lower.label_at[1] + gap,
            _ => *h,
        };
        marks.push(LevelMark {
            name: name.clone(),
            z: *h,
            line: [[line_start, *h], [line_end, *h]],
            label_at: [label_s, label_z],
        });
    }
    marks
}

/// The extent of the printed model along a vertical cut's line and in height, `(s, z)` ranges, from the bounds of
/// each printed object's solids (so an OPO wall counts). `None` when no printed solid has bounds.
fn model_extent(
    state: &State,
    scope: &Scope<'_>,
    origin: [f64; 2],
    dir: [f64; 2],
) -> Option<((f64, f64), (f64, f64))> {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for object in &state.objects {
        if prints(state, object, scope.hidden_layers).is_none() {
            continue;
        }
        for shape in solid_shapes(state, object).unwrap_or_default() {
            let Some((low, high)) = shape.bounds() else {
                continue;
            };
            for corner in 0..8_u8 {
                let pick = |axis: usize| {
                    if corner & (1 << axis) == 0 {
                        low[axis]
                    } else {
                        high[axis]
                    }
                };
                let u = (pick(0) - origin[0]) * dir[0] + (pick(1) - origin[1]) * dir[1];
                let v = pick(2);
                lo = [lo[0].min(u), lo[1].min(v)];
                hi = [hi[0].max(u), hi[1].max(v)];
            }
        }
    }
    lo[0].is_finite().then(|| ((lo[0], hi[0]), (lo[1], hi[1])))
}

/// The level marks of a section or an elevation: a line across the model at each level its height passes, with the
/// level's name and height at the right end. Every level line has the same weight, so a print does not change with
/// the current level. Plans get none, since their cut is horizontal. The labels are as tall as their paper size at
/// the drawing's scale.
pub(super) fn level_marks_of(
    state: &State,
    scope: &Scope<'_>,
    cuts: &[PlaneCut],
    placing: &Placing<'_>,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) {
    let [cut] = cuts else {
        return;
    };
    let Some((origin, dir)) = layer_faces::section_frame(cut) else {
        return;
    };
    let Some((s, z)) = model_extent(state, scope, origin, dir) else {
        return;
    };
    let denominator = scope
        .scale
        .map_or(MODEL_VIEW_DENOMINATOR, |scale| 1.0 / scale);
    let height = plan::text_model_height(LABEL_MM, denominator, state.unit.millimetres());
    let levels: Vec<(String, f64)> = state
        .levels
        .highest_first()
        .into_iter()
        .map(|level| (level.name.clone(), level.elevation))
        .collect();
    let at = |[u, v]: [f64; 2]| [origin[0] + dir[0] * u, origin[1] + dir[1] * u, v];
    let colour = colour_mode.ink([0.0; 3]);
    for mark in level_marks(&levels, s, z, height) {
        let width = super::paper_weights::LAYER_MM;
        let label = Text {
            content: format!(
                "{}  {}",
                mark.name,
                format_length(mark.z, state.unit, LengthDisplay::default())
            ),
            origin: at(mark.label_at),
            x: [dir[0], dir[1], 0.0],
            y: [0.0, 0.0, 1.0],
            height,
            font: None,
            align: TextAlign::Left,
            style: 0,
        };
        let glyphs = curva_document::shape::text_glyphs(&label);
        let line = [at(mark.line[0]), at(mark.line[1])];
        let runs = placing.line(&line).into_iter().chain(
            glyphs
                .iter()
                .flatten()
                .filter_map(|glyph| glyph.sample().ok())
                .flat_map(|points| placing.line(&points)),
        );
        for points in runs {
            marks.push(Mark::Line {
                points,
                closed: false,
                colour,
                width,
                dashes: Vec::new(),
                source: None,
                arc: None,
            });
        }
    }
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
        let levels = [("Level 2".to_string(), 100.0), ("Level 1".to_string(), 0.0)];
        let at_50 = level_marks(
            &levels,
            (0.0, 1000.0),
            (-10.0, 200.0),
            text_model_height(LABEL_MM, 50.0, 1.0),
        );
        assert_eq!(at_50[0].name, "Level 1");
        assert_eq!(at_50[1].z, 100.0);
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
        let levels = [("Ground".to_string(), 0.0), ("First".to_string(), 3.0)];
        let marks = level_marks(
            &levels,
            (0.0, 10.0),
            (-1.0, 4.0),
            text_model_height(LABEL_MM, 50.0, 1000.0),
        );
        assert_eq!(marks.len(), 2);
        assert!((marks[1].label_at[1] - 3.0).abs() < 1e-12);
    }

    /// The line runs 5% of the model's width past each end, and the label starts past the right end.
    #[test]
    fn the_line_runs_past_both_ends_and_the_label_starts_after_the_right_end() {
        let levels = [("Roof".to_string(), 6.0)];
        let marks = level_marks(&levels, (0.0, 10.0), (0.0, 9.0), 0.5);
        assert!((marks[0].line[0][0] + 0.5).abs() < 1e-12);
        assert!((marks[0].line[1][0] - 10.5).abs() < 1e-12);
        assert!((marks[0].label_at[0] - 10.75).abs() < 1e-12);
    }

    /// Only the levels within the model's height are marked.
    #[test]
    fn levels_outside_the_model_are_not_marked() {
        let levels = [("Cellar".to_string(), -3.0), ("Roof".to_string(), 12.0)];
        assert!(level_marks(&levels, (0.0, 10.0), (0.0, 9.0), 0.1).is_empty());
    }
}
