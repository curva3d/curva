//! Arrow shapes at the ends of a section line's mark: the shape, its size and offset, the outline every
//! mark draws from (plan and sheet alike), and the style a line takes when it has no arrow of its own.

use crate::Document;
use serde::{Deserialize, Serialize};

/// The shape of the arrow at each end of a section line's mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrowShape {
    /// A filled triangle, as the mark has always had.
    #[default]
    Triangle,
    /// A triangle on a shaft that joins the circle.
    Arrow,
    /// A tab hanging from the circle, with its end cut square.
    Ribbon,
    /// A thin bar that stands off the circle.
    Line,
    /// A filled dot that stands off the circle.
    Circle,
}

/// The arrow at each end of a section line's mark: its shape, its size as a multiple of the
/// circle's radius (1 is today's size), and how far it is moved away from the circle, also as a
/// multiple of the radius (0 is today's place).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArrowMark {
    /// The shape drawn.
    pub shape: ArrowShape,
    /// The size, as a multiple of the circle's radius.
    pub size: f64,
    /// How far the arrow is moved away from the circle, as a multiple of the radius.
    pub offset: f64,
}

impl Default for ArrowMark {
    fn default() -> Self {
        Self {
            shape: ArrowShape::Triangle,
            size: 1.0,
            offset: 0.0,
        }
    }
}

/// The outline of an arrow, in units of the circle's radius `r` from the mark's centre: `u` along
/// the line and `v` towards the side it looks at. The shape stands on the circle's edge at `v` 1
/// and reaches out to `v` 1.9 at its largest; its size scales it about that edge and its offset
/// moves it out. Plan and sheet both draw the mark from this, so they agree.
#[must_use]
pub fn arrow_outline(arrow: ArrowMark, r: f64) -> Vec<(f64, f64)> {
    let base: Vec<(f64, f64)> = match arrow.shape {
        ArrowShape::Triangle => vec![(0.0, 1.9), (-0.45, 1.0), (0.45, 1.0)],
        ArrowShape::Arrow => vec![
            (0.0, 1.9),
            (-0.45, 1.0),
            (-0.18, 1.0),
            (-0.18, 0.4),
            (0.18, 0.4),
            (0.18, 1.0),
            (0.45, 1.0),
        ],
        ArrowShape::Ribbon => vec![
            (0.0, 1.9),
            (-0.45, 1.0),
            (-0.45, 0.6),
            (0.45, 0.6),
            (0.45, 1.0),
        ],
        ArrowShape::Line => vec![(-0.04, 1.0), (0.04, 1.0), (0.04, 1.9), (-0.04, 1.9)],
        ArrowShape::Circle => (0..16)
            .map(|i| {
                let t = std::f64::consts::TAU * f64::from(i) / 16.0;
                (0.45 * t.cos(), 1.45 + 0.45 * t.sin())
            })
            .collect(),
    };
    base.into_iter()
        .map(|(u, v)| {
            let size = arrow.size;
            (u * size * r, ((v - 1.0) * size + 1.0 + arrow.offset) * r)
        })
        .collect()
}

impl Document {
    /// Sets the arrow at each end of section line `object`'s mark, and draws the mark again. Refused
    /// when the size is not above zero or the offset is not a number.
    pub fn set_section_arrow(&mut self, object: u64, arrow: ArrowMark) -> bool {
        let valid = arrow.size > 0.0 && arrow.size.is_finite() && arrow.offset.is_finite();
        let Some(index) = self
            .state
            .section_lines
            .iter()
            .position(|line| line.object == object)
        else {
            return false;
        };
        if !valid {
            return false;
        }
        self.state.section_lines[index].arrow = Some(arrow);
        self.draw_section_mark(object);
        true
    }
}

#[cfg(test)]
mod arrow_tests {
    use super::{ArrowMark, ArrowShape, arrow_outline};

    fn outline(shape: ArrowShape) -> Vec<(f64, f64)> {
        arrow_outline(
            ArrowMark {
                shape,
                ..ArrowMark::default()
            },
            1.0,
        )
    }

    #[test]
    fn the_default_is_the_triangle_the_mark_has_always_had() {
        let today = [(0.0, 1.9), (-0.45, 1.0), (0.45, 1.0)];
        let made = outline(ArrowShape::Triangle);
        assert_eq!(made.len(), 3);
        for (got, want) in made.iter().zip(today) {
            assert!((got.0 - want.0).abs() < 1e-12 && (got.1 - want.1).abs() < 1e-12);
        }
    }

    #[test]
    fn the_arrow_has_a_shaft_joining_the_circle() {
        let made = outline(ArrowShape::Arrow);
        assert_eq!(made.len(), 7);
        assert!(
            made.iter().any(|p| p.1 < 0.5),
            "the shaft reaches in to the circle's middle"
        );
    }

    #[test]
    fn the_ribbon_hangs_from_the_circle_with_its_end_square() {
        let made = outline(ArrowShape::Ribbon);
        assert_eq!(made.len(), 5);
        assert!(made.iter().any(|p| (p.1 - 0.6).abs() < 1e-12));
    }

    #[test]
    fn the_line_is_a_thin_bar_standing_off_the_circle() {
        let made = outline(ArrowShape::Line);
        assert_eq!(made.len(), 4);
        let width = made.iter().map(|p| p.0).fold(f64::MIN, f64::max)
            - made.iter().map(|p| p.0).fold(f64::MAX, f64::min);
        assert!(width < 0.1, "a bar, not a shape");
    }

    #[test]
    fn the_circle_is_a_dot_standing_off_the_circle() {
        let made = outline(ArrowShape::Circle);
        assert_eq!(made.len(), 16);
        assert!(made.iter().all(|p| p.1 > 1.0), "clear of the circle's edge");
    }

    #[test]
    fn size_and_offset_scale_and_move_the_arrow() {
        let big = arrow_outline(
            ArrowMark {
                shape: ArrowShape::Triangle,
                size: 2.0,
                offset: 0.5,
            },
            1.0,
        );
        assert!(
            (big[0].1 - (0.9 * 2.0 + 1.0 + 0.5)).abs() < 1e-12,
            "the tip moves out"
        );
        assert!((big[1].0 + 0.9).abs() < 1e-12, "the base widens");
    }
}

impl Document {
    /// Sets the arrow style of section lines that have no arrow of their own, and draws every mark
    /// again. Refused when the size is not above zero or the offset is not a number.
    pub fn set_section_line_arrow_style(&mut self, arrow: Option<ArrowMark>) -> bool {
        if let Some(a) = arrow {
            if !(a.size > 0.0 && a.size.is_finite() && a.offset.is_finite()) {
                return false;
            }
        }
        self.state.section_line_arrow = arrow;
        self.redraw_section_marks();
        true
    }
}

#[cfg(test)]
mod style_order_tests {
    use super::ArrowMark;
    use crate::Document;

    #[test]
    fn a_line_without_an_arrow_takes_the_style_and_a_bad_style_is_refused() {
        let mut doc = Document::default();
        let id = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]], 3000.0, "A")
            .expect("a section line");
        assert!(doc.set_section_line_arrow_style(Some(ArrowMark {
            size: 2.0,
            ..ArrowMark::default()
        })));
        assert!(
            doc.section_line(id).expect("the line").arrow.is_none(),
            "the line keeps no arrow of its own"
        );
        assert_eq!(doc.state().section_line_arrow.map(|a| a.size), Some(2.0));
        assert!(!doc.set_section_line_arrow_style(Some(ArrowMark {
            size: 0.0,
            ..ArrowMark::default()
        })));
        assert_eq!(
            doc.state().section_line_arrow.map(|a| a.size),
            Some(2.0),
            "a refused style changes nothing"
        );
    }
}
