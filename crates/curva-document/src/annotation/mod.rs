//! Annotation (spec `annotation.md`): text now, and dimensions, leaders, dots and hatches as they
//! come. An annotation is an object of its own kind, in the model or on a layout's sheet, and
//! takes its looks from a named annotation style.

use crate::{Document, Unit};
use curva_kernel::{Point, Similarity};
use serde::{Deserialize, Serialize};

mod angle;
mod arc_length;
mod chain;
mod hatch;
mod leader;
mod level;
mod linear;
mod ordinate;
mod radial;
mod slope;
mod style;
mod text;

pub use angle::*;
pub use arc_length::*;
pub use chain::{NOT_DIMENSIONS, join_chain, split_chain};
pub use hatch::*;
pub use leader::*;
pub use level::*;
pub use linear::*;
pub use ordinate::*;
pub use radial::*;
pub use slope::*;
pub use style::*;
pub use text::*;

/// An annotation object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Annotation {
    /// A note.
    Text(Text),
    /// A dimension (spec `annotation.md` §3).
    Dimension(Dimension),
    /// A radius or diameter dimension.
    Radial(RadialDimension),
    /// An angle dimension.
    Angle(AngleDimension),
    /// An ordinate dimension: a point's X or Y from a base point.
    Ordinate(OrdinateDimension),
    /// A level mark: a point's height above the project zero, written with its sign.
    Level(LevelMark),
    /// A slope mark: an arrow down the slope of a line or face, with the slope written beside it.
    Slope(SlopeMark),
    /// An arc length dimension, as AutoCAD's.
    ArcLength(ArcLengthDimension),
    /// A leader: an arrow and line to a note (spec `annotation.md` §4).
    Leader(Leader),
    /// A dot: a label at a point that keeps its size on screen (spec `annotation.md` §4).
    Dot(Dot),
    /// A hatch: outlines filled with a pattern or solid (spec `annotation.md` §5).
    Hatch(Hatch),
    /// A scale bar for a detail view (spec `layouts.md` §4).
    ScaleBar(crate::sheet::ScaleBar),
    /// A table on a sheet: the sheet index or a revision table (spec `layouts.md` §4).
    Table(crate::sheet::Table),
}

impl Annotation {
    /// The annotation moved by `by`.
    #[must_use]
    pub fn translated(&self, by: Point) -> Self {
        match self {
            Self::Text(t) => Self::Text(t.translated(by)),
            Self::Dimension(d) => Self::Dimension(d.translated(by)),
            Self::Radial(r) => Self::Radial(r.transformed(&|p| plus(p, by, 1.0), &|d| d)),
            Self::Angle(a) => Self::Angle(a.transformed(&|p| plus(p, by, 1.0), &|d| d)),
            Self::Ordinate(o) => Self::Ordinate(o.transformed(&|p| plus(p, by, 1.0), &|d| d)),
            Self::Level(l) => Self::Level(l.transformed(&|p| plus(p, by, 1.0), &|d| d)),
            Self::Slope(s) => Self::Slope(s.transformed(&|p| plus(p, by, 1.0), &|d| d)),
            Self::ArcLength(a) => Self::ArcLength(a.transformed(&|p| plus(p, by, 1.0), &|d| d)),
            Self::Leader(l) => Self::Leader(l.transformed(&|p| plus(p, by, 1.0), &|d| d)),
            Self::Dot(d) => Self::Dot(Dot {
                at: plus(d.at, by, 1.0),
                ..d.clone()
            }),
            Self::Hatch(h) => Self::Hatch(h.with_loops(
                h.loops.iter().map(|c| c.translated(by)).collect(),
                &|p| plus(p, by, 1.0),
                &|d| d,
            )),
            Self::ScaleBar(b) => Self::ScaleBar(b.with_at(b.at.translated(by), 1.0)),
            Self::Table(t) => Self::Table(t.with_at(t.at.translated(by), 1.0)),
        }
    }

    /// The annotation turned, mirrored or resized.
    #[must_use]
    pub fn mapped(&self, change: &Similarity) -> Self {
        let origin = change.point([0.0; 3]);
        let direction = |d: Point| unit(std::array::from_fn(|i| change.point(d)[i] - origin[i]));
        let point = |p: Point| change.point(p);
        match self {
            Self::Text(t) => Self::Text(t.mapped(change)),
            Self::Dimension(d) => Self::Dimension(d.mapped(change)),
            Self::Radial(r) => Self::Radial(r.transformed(&point, &direction)),
            Self::Angle(a) => Self::Angle(a.transformed(&point, &direction)),
            Self::Ordinate(o) => Self::Ordinate(o.transformed(&point, &direction)),
            Self::Level(l) => Self::Level(l.transformed(&point, &direction)),
            Self::Slope(s) => Self::Slope(s.transformed(&point, &direction)),
            Self::ArcLength(a) => Self::ArcLength(a.transformed(&point, &direction)),
            Self::Leader(l) => Self::Leader(l.transformed(&point, &direction)),
            Self::Dot(d) => Self::Dot(Dot {
                at: point(d.at),
                ..d.clone()
            }),
            // As in Rhino, resizing a hatch keeps its pattern's size; turning it turns the
            // pattern with it.
            Self::Hatch(h) => Self::Hatch(h.with_loops(
                h.loops.iter().map(|c| c.mapped(change)).collect(),
                &point,
                &direction,
            )),
            Self::ScaleBar(b) => Self::ScaleBar(b.with_at(b.at.mapped(change), change.factor())),
            Self::Table(t) => Self::Table(t.with_at(t.at.mapped(change), change.factor())),
        }
    }

    /// The annotation placed by an affine placement, as inside a block.
    #[must_use]
    pub fn placed(&self, m: &[[f64; 4]; 4]) -> Self {
        let point = |p: Point| -> Point {
            std::array::from_fn(|k| p[0] * m[0][k] + p[1] * m[1][k] + p[2] * m[2][k] + m[3][k])
        };
        let direction = |d: Point| -> Point {
            unit(std::array::from_fn(|k| {
                d[0] * m[0][k] + d[1] * m[1][k] + d[2] * m[2][k]
            }))
        };
        match self {
            Self::Text(t) => Self::Text(t.placed(m)),
            Self::Dimension(d) => Self::Dimension(d.placed(m)),
            Self::Radial(r) => Self::Radial(r.transformed(&point, &direction)),
            Self::Angle(a) => Self::Angle(a.transformed(&point, &direction)),
            Self::Ordinate(o) => Self::Ordinate(o.transformed(&point, &direction)),
            Self::Level(l) => Self::Level(l.transformed(&point, &direction)),
            Self::Slope(s) => Self::Slope(s.transformed(&point, &direction)),
            Self::ArcLength(a) => Self::ArcLength(a.transformed(&point, &direction)),
            Self::Leader(l) => Self::Leader(l.transformed(&point, &direction)),
            Self::Dot(d) => Self::Dot(Dot {
                at: point(d.at),
                ..d.clone()
            }),
            Self::Hatch(h) => Self::Hatch(
                h.with_loops(
                    h.loops
                        .iter()
                        .map(|c| {
                            c.mapped_affine_keeping_kind(*m)
                                .unwrap_or_else(|_| c.clone())
                        })
                        .collect(),
                    &point,
                    &direction,
                ),
            ),
            Self::ScaleBar(b) => {
                let at = b.at.placed(m);
                let stretch = at.height / b.at.height.max(1e-12);
                Self::ScaleBar(b.with_at(at, stretch))
            }
            Self::Table(t) => {
                let at = t.at.placed(m);
                let stretch = at.height / t.at.height.max(1e-12);
                Self::Table(t.with_at(at, stretch))
            }
        }
    }

    /// The annotation style it takes its looks from.
    #[must_use]
    pub fn style(&self) -> u64 {
        match self {
            Self::Text(t) => t.style,
            Self::Dimension(d) => d.style,
            Self::Radial(r) => r.style,
            Self::Angle(a) => a.style,
            Self::Ordinate(o) => o.style,
            Self::Level(l) => l.style,
            Self::Slope(s) => s.style,
            Self::ArcLength(a) => a.style,
            Self::Leader(l) => l.style,
            Self::ScaleBar(b) => b.at.style,
            Self::Table(t) => t.at.style,
            Self::Dot(_) | Self::Hatch(_) => 0,
        }
    }

    /// Points it at another annotation style; dots and hatches have none.
    pub fn set_style(&mut self, style: u64) {
        match self {
            Self::Text(t) => t.style = style,
            Self::Dimension(d) => d.style = style,
            Self::Radial(r) => r.style = style,
            Self::Angle(a) => a.style = style,
            Self::Ordinate(o) => o.style = style,
            Self::Level(l) => l.style = style,
            Self::Slope(s) => s.style = style,
            Self::ArcLength(a) => a.style = style,
            Self::Leader(l) => l.style = style,
            Self::ScaleBar(b) => b.at.style = style,
            Self::Table(t) => t.at.style = style,
            Self::Dot(_) | Self::Hatch(_) => {}
        }
    }

    /// A dimension's typed text (`<>` stands for its value); `None` for a text.
    #[must_use]
    pub fn dimension_text(&self) -> Option<&Option<String>> {
        match self {
            Self::Text(_)
            | Self::Leader(_)
            | Self::Dot(_)
            | Self::Hatch(_)
            | Self::ScaleBar(_)
            | Self::Table(_)
            | Self::Level(_)
            | Self::Slope(_) => None,
            Self::Dimension(d) => Some(&d.text),
            Self::Radial(r) => Some(&r.text),
            Self::Angle(a) => Some(&a.text),
            Self::Ordinate(o) => Some(&o.text),
            Self::ArcLength(a) => Some(&a.text),
        }
    }

    /// The dimension with other typed text; a text is unchanged.
    #[must_use]
    pub fn with_dimension_text(&self, text: Option<String>) -> Self {
        let mut changed = self.clone();
        match &mut changed {
            Self::Text(_)
            | Self::Leader(_)
            | Self::Dot(_)
            | Self::Hatch(_)
            | Self::ScaleBar(_)
            | Self::Table(_)
            | Self::Level(_)
            | Self::Slope(_) => {}
            Self::Dimension(d) => d.text = text,
            Self::Radial(r) => r.text = text,
            Self::Angle(a) => a.text = text,
            Self::Ordinate(o) => o.text = text,
            Self::ArcLength(a) => a.text = text,
        }
        changed
    }
}

/// A vector of length 1 the same way, or the X axis for none.
fn unit(v: Point) -> Point {
    let length = dot(v, v).sqrt();
    if length < 1e-12 {
        [1.0, 0.0, 0.0]
    } else {
        v.map(|c| c / length)
    }
}

fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A dot (Rhino's Dot): a label at a point, drawn on the screen rather than in the model, so it
/// keeps its size and faces the viewer however the view turns, and shows in front of everything.
/// Its colour is its layer's or its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dot {
    /// The point it labels.
    pub at: Point,
    /// What it shows; a new line starts a new line.
    pub content: String,
    /// Further words it holds without showing them (Rhino's secondary text).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub secondary: String,
    /// Its letters' height on screen, in points.
    #[serde(default = "Dot::usual_height")]
    pub height: f64,
    /// A font installed on the computer, by name; Curva's own type when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
}

impl Dot {
    /// Rhino's usual dot height.
    #[must_use]
    pub fn usual_height() -> f64 {
        14.0
    }
}

/// What a dimension draws, where it lies.
#[derive(Clone, Debug, PartialEq)]
pub struct DimensionParts {
    /// Extension lines and the dimension line, each from one end to the other.
    pub lines: Vec<(Point, Point)>,
    /// Arrowheads, each a filled triangle.
    pub arrows: Vec<[Point; 3]>,
    /// The value, as text centred above the dimension line.
    pub text: Text,
}

fn plus(p: Point, d: Point, by: f64) -> Point {
    std::array::from_fn(|i| p[i] + d[i] * by)
}

fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

impl Document {
    /// The annotation styles: the document's own, or the standard ones for its unit.
    #[must_use]
    pub fn annotation_styles(&self) -> Vec<AnnotationStyle> {
        if self.state.annotation_styles.is_empty() {
            standard_styles(matches!(self.state.unit, Unit::Feet | Unit::Inches))
        } else {
            self.state.annotation_styles.clone()
        }
    }

    /// The annotation style with this id, or the first.
    #[must_use]
    pub fn annotation_style(&self, id: u64) -> AnnotationStyle {
        let styles = self.annotation_styles();
        styles
            .iter()
            .find(|s| s.id == id)
            .or_else(|| styles.first())
            .cloned()
            .unwrap_or_else(|| standard_styles(false).remove(0))
    }

    /// Adds an annotation object; returns its id.
    pub fn add_annotation(&mut self, annotation: Annotation) -> u64 {
        self.add_shape(crate::Shape::Annotation(annotation))
    }

    /// The style new annotation takes.
    #[must_use]
    pub fn current_annotation_style(&self) -> u64 {
        let id = self.state.current_annotation_style;
        if self.annotation_styles().iter().any(|s| s.id == id) {
            id
        } else {
            self.annotation_styles().first().map_or(0, |s| s.id)
        }
    }

    /// Sets the style new annotation takes.
    pub fn set_current_annotation_style(&mut self, id: u64) {
        self.state.current_annotation_style = id;
    }

    /// The document's own styles, made from the standard ones the first time one is changed.
    fn own_styles(&mut self) -> &mut Vec<AnnotationStyle> {
        if self.state.annotation_styles.is_empty() {
            self.state.annotation_styles = self.annotation_styles();
        }
        &mut self.state.annotation_styles
    }

    /// Adds a style as files bring them: one of the same name already held is kept and its id
    /// returned; otherwise this one, under a new id.
    pub fn add_annotation_style(&mut self, mut style: AnnotationStyle) -> u64 {
        if let Some(held) = self
            .annotation_styles()
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(style.name.trim()))
        {
            return held.id;
        }
        let styles = self.own_styles();
        let id = styles.iter().map(|s| s.id).max().map_or(0, |m| m + 1);
        style.id = id;
        styles.push(style);
        id
    }

    /// Replaces `find` with `with` in every typed text of the file: notes, leader notes, and the
    /// typed text of dimensions, radial and angle dimensions. One undo step; returns how many texts
    /// changed. An empty `find` changes nothing.
    pub fn replace_in_texts(&mut self, find: &str, with: &str) -> usize {
        self.find_replace(find, with, crate::find_text::FindOptions::default(), None)
    }

    /// Find and replace over the file's texts: the annotation texts, and the title block texts of
    /// each sheet when `only` is not given. `only` limits the annotations to those ids (Selected).
    /// One undo step; returns how many texts changed. Fields such as `%<name>%` stay as they are.
    pub fn find_replace(
        &mut self,
        find: &str,
        with: &str,
        options: crate::find_text::FindOptions,
        only: Option<&[u64]>,
    ) -> usize {
        if find.is_empty() {
            return 0;
        }
        let before = self.state.clone();
        let mut changed = 0;
        for object in &mut self.state.objects {
            if only.is_some_and(|ids| !ids.contains(&object.id)) {
                continue;
            }
            if !holds_text(&object.shape, find, options) {
                continue;
            }
            if let crate::Shape::Annotation(annotation) =
                &mut std::sync::Arc::make_mut(object).shape
            {
                changed += usize::from(replace_text(annotation, find, with, options));
            }
        }
        if only.is_none() {
            for layout in &mut self.state.layouts {
                for value in layout.user_text.values_mut() {
                    if let Some(new) = crate::find_text::replace_in(value, find, with, options) {
                        *value = new;
                        changed += 1;
                    }
                }
            }
        }
        if changed > 0 {
            self.record_change(before);
        }
        changed
    }

    /// Lines up an edge of the texts in `ids` that share the first one's plane: left edges move
    /// along the reading direction, baselines and tops move up the letters, each to the furthest-back
    /// edge. One undo step; returns how many moved. Right and centre edges need each text's measured
    /// width, so they are not here.
    pub fn align_texts(&mut self, ids: &[u64], edge: TextEdge) -> usize {
        let reference = ids
            .iter()
            .find_map(|id| match &self.state.object(*id)?.shape {
                crate::Shape::Annotation(Annotation::Text(t)) => Some((t.x, t.y)),
                _ => None,
            });
        let Some((x, y)) = reference else {
            return 0;
        };
        let dot = |p: Point, d: Point| (0..3).map(|i| p[i] * d[i]).sum::<f64>();
        let across = |t: &crate::annotation::Text| match edge {
            TextEdge::Left => dot(t.origin, x),
            TextEdge::Bottom => dot(t.origin, y),
            TextEdge::Top => dot(t.origin, y) + t.height,
        };
        let on_plane = |t: &crate::annotation::Text| {
            let same = |a: Point, b: Point| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
            same(t.x, x) && same(t.y, y)
        };
        let target = ids
            .iter()
            .filter_map(|id| match &self.state.object(*id)?.shape {
                crate::Shape::Annotation(Annotation::Text(t)) if on_plane(t) => Some(across(t)),
                _ => None,
            })
            .fold(f64::INFINITY, f64::min);
        if !target.is_finite() {
            return 0;
        }
        let dir = if edge == TextEdge::Left { x } else { y };
        let before = self.state.clone();
        let mut changed = 0;
        for object in &mut self.state.objects {
            if !ids.contains(&object.id) {
                continue;
            }
            let moves = matches!(
                &object.shape,
                crate::Shape::Annotation(Annotation::Text(t))
                    if on_plane(t) && (across(t) - target).abs() > 1e-9
            );
            if !moves {
                continue;
            }
            if let crate::Shape::Annotation(Annotation::Text(t)) =
                &mut std::sync::Arc::make_mut(object).shape
            {
                let shift = target - across(t);
                t.origin = std::array::from_fn(|i| t.origin[i] + dir[i] * shift);
                changed += 1;
            }
        }
        if changed > 0 {
            self.record_change(before);
        }
        changed
    }

    /// Moves the value text of each dimension in `ids` to `offset` from where it is measured, or
    /// back to where it is measured with `None` (TextHome). One undo step; returns how many moved.
    pub fn set_text_offset(&mut self, ids: &[u64], offset: Option<[f64; 2]>) -> usize {
        let before = self.state.clone();
        let mut changed = 0;
        for object in &mut self.state.objects {
            if !ids.contains(&object.id) {
                continue;
            }
            let moves = matches!(
                &object.shape,
                crate::Shape::Annotation(Annotation::Dimension(d)) if d.text_offset != offset
            );
            if !moves {
                continue;
            }
            if let crate::Shape::Annotation(Annotation::Dimension(d)) =
                &mut std::sync::Arc::make_mut(object).shape
            {
                d.text_offset = offset;
                changed += 1;
            }
        }
        if changed > 0 {
            self.record_change(before);
        }
        changed
    }

    /// Points annotations at style `style`, leaving their geometry as it is.
    pub fn set_annotation_style_of(&mut self, ids: &[u64], style: u64) {
        for object in &mut self.state.objects {
            if !ids.contains(&object.id) {
                continue;
            }
            if let crate::Shape::Annotation(a) = &mut std::sync::Arc::make_mut(object).shape {
                a.set_style(style);
            }
        }
    }

    /// Adds a copy of style `from`, named `name`; returns its id.
    pub fn copy_annotation_style(&mut self, from: u64, name: String) -> u64 {
        let mut style = self.annotation_style(from);
        let styles = self.own_styles();
        let id = styles.iter().map(|s| s.id).max().map_or(0, |m| m + 1);
        style.id = id;
        style.name = name;
        styles.push(style);
        id
    }

    /// Changes style `id`. Text in it keeps its size relative to the style: a note at the
    /// style's height follows a new height.
    pub fn change_annotation_style(&mut self, id: u64, change: impl FnOnce(&mut AnnotationStyle)) {
        let before = self.annotation_style(id);
        let unit = self.state.unit;
        let Some(style) = self.own_styles().iter_mut().find(|s| s.id == id) else {
            return;
        };
        change(style);
        let after = style.clone();
        let (old, new) = (before.height_in(unit), after.height_in(unit));
        if (old - new).abs() < 1e-12 && before.font == after.font {
            return;
        }
        for object in &mut self.state.objects {
            let crate::Shape::Annotation(Annotation::Text(text)) = &object.shape else {
                continue;
            };
            if text.style != id || object.space.is_some() {
                continue;
            }
            let mut text = text.clone();
            if (text.height - old).abs() < 1e-9 {
                text.height = new;
            }
            if text.font == before.font {
                text.font.clone_from(&after.font);
            }
            std::sync::Arc::make_mut(object).shape =
                crate::Shape::Annotation(Annotation::Text(text));
        }
    }

    /// Deletes style `id` if no annotation uses it and it is not the last; returns whether it
    /// was deleted.
    pub fn delete_annotation_style(&mut self, id: u64) -> bool {
        // Text, dimensions and leaders take styles; dots and hatches have none.
        let used = self.state.objects.iter().any(|o| match &o.shape {
            crate::Shape::Annotation(Annotation::Dot(_) | Annotation::Hatch(_)) => false,
            crate::Shape::Annotation(annotation) => annotation.style() == id,
            _ => false,
        });
        if used || self.annotation_styles().len() <= 1 {
            return false;
        }
        self.own_styles().retain(|s| s.id != id);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ordinate(leader: Point, axis: OrdinateAxis) -> OrdinateDimension {
        OrdinateDimension {
            base: [10.0, 10.0, 0.0],
            point: [40.0, 25.0, 0.0],
            leader,
            axis,
            kinks: Some([2.0, 3.0]),
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: None,
        }
    }

    #[test]
    fn an_ordinate_dimension_gives_one_coordinate_from_its_base() {
        let up = ordinate([45.0, 60.0, 0.0], OrdinateAxis::X);
        assert!((up.value() - 30.0).abs() < 1e-12);
        let left = ordinate([0.0, 20.0, 0.0], OrdinateAxis::Y);
        assert!((left.value() - 15.0).abs() < 1e-12);
        // Rhino implies X when the leader runs more along Y.
        assert_eq!(
            OrdinateAxis::implied([30.0, 15.0], [35.0, 50.0]),
            OrdinateAxis::X
        );
        assert_eq!(
            OrdinateAxis::implied([30.0, 15.0], [-10.0, 10.0]),
            OrdinateAxis::Y
        );
    }

    #[test]
    fn an_ordinate_dimensions_kinks_sit_where_rhino_puts_them() {
        // Measuring X with the leader above: the first kink is in line with the point, the
        // kink offsets below the leader's end; the second is in line with the end.
        let up = ordinate([45.0, 60.0, 0.0], OrdinateAxis::X);
        assert_eq!(up.kink_points(0.0), [[40.0, 55.0, 0.0], [45.0, 58.0, 0.0]]);
        // Measuring Y with the leader to the left: the offsets turn round.
        let left = ordinate([0.0, 20.0, 0.0], OrdinateAxis::Y);
        assert_eq!(left.kink_points(0.0), [[5.0, 25.0, 0.0], [2.0, 20.0, 0.0]]);
        // Unset kinks take the default given.
        let unset = OrdinateDimension {
            kinks: None,
            ..up.clone()
        };
        assert_eq!(
            unset.kink_points(4.0),
            [[40.0, 52.0, 0.0], [45.0, 56.0, 0.0]]
        );
    }

    #[test]
    fn an_ordinate_dimension_draws_its_leader_and_reads_along_it() {
        let style = &standard_styles(false)[0];
        let up = ordinate([45.0, 60.0, 0.0], OrdinateAxis::X);
        let parts = up.parts(style, 1.0, "30".to_owned());
        assert_eq!(parts.lines.len(), 3);
        assert!(parts.arrows.is_empty());
        // The leader starts the extension offset above the point and ends at the leader's end.
        let start = parts.lines[0].0;
        assert!((start[1] - (25.0 + style.extension_offset())).abs() < 1e-12);
        assert_eq!(parts.lines[2].1, [45.0, 60.0, 0.0]);
        // The text reads up the leader, beyond its end.
        assert_eq!(parts.text.x, [0.0, 1.0, 0.0]);
        assert!(parts.text.origin[1] > 60.0);
        assert_eq!(parts.text.align, TextAlign::Left);
        // Moved and turned, it keeps its value; resized, its kinks grow with it.
        let turned = Annotation::Ordinate(up.clone()).mapped(&Similarity::rotation(
            [0.0; 3],
            [0.0, 0.0, 1.0],
            1.0,
        ));
        let Annotation::Ordinate(turned) = turned else {
            unreachable!()
        };
        assert!((turned.value() - 30.0).abs() < 1e-9);
    }

    fn note() -> Text {
        Text {
            content: "Hall".to_owned(),
            origin: [1.0, 2.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 3.5,
            font: None,
            align: TextAlign::Left,
            style: 0,
        }
    }

    #[test]
    fn text_moves_turns_and_scales_with_its_height() {
        let moved = note().translated([10.0, 0.0, 0.0]);
        assert_eq!(moved.origin, [11.0, 2.0, 0.0]);
        let turned = note().mapped(&Similarity::rotation(
            [0.0; 3],
            [0.0, 0.0, 1.0],
            std::f64::consts::FRAC_PI_2,
        ));
        assert!((turned.x[1] - 1.0).abs() < 1e-9);
        assert!((turned.y[0] + 1.0).abs() < 1e-9);
        let bigger = note().mapped(&Similarity::scaling([0.0; 3], 2.0));
        assert!((bigger.height - 7.0).abs() < 1e-9);
    }

    #[test]
    fn a_mirrored_text_still_reads_the_right_way_round() {
        // Mirrored across the YZ plane: the reading direction would point to -X; it is turned back.
        let across_yz = note().mapped(&Similarity::mirror([0.0; 3], [1.0, 0.0, 0.0]));
        assert!((across_yz.x[0] - 1.0).abs() < 1e-9, "{:?}", across_yz.x);
        assert!((across_yz.y[1] - 1.0).abs() < 1e-9, "{:?}", across_yz.y);
        // Mirrored across the XZ plane: the up direction would point to -Y; it is turned back.
        let across_xz = note().mapped(&Similarity::mirror([0.0; 3], [0.0, 1.0, 0.0]));
        assert!((across_xz.x[0] - 1.0).abs() < 1e-9, "{:?}", across_xz.x);
        assert!((across_xz.y[1] - 1.0).abs() < 1e-9, "{:?}", across_xz.y);
    }

    #[test]
    fn a_document_has_the_standard_styles_for_its_unit() {
        let mut doc = Document::default();
        assert_eq!(doc.annotation_styles()[0].name, "ISO 3.5");
        assert!((doc.annotation_style(0).height_in(Unit::Millimetres) - 3.5).abs() < 1e-12);
        doc.set_unit(Unit::Feet, false);
        let ansi = doc.annotation_style(0);
        assert_eq!(ansi.name, "ANSI 1/8\"");
        assert!((ansi.height_in(Unit::Feet) - 0.125 / 12.0).abs() < 1e-12);
    }

    #[test]
    fn styles_are_copied_made_current_changed_and_deleted_when_unused() {
        let mut doc = Document::default();
        let copy = doc.copy_annotation_style(0, "Titles".to_owned());
        assert_eq!(doc.annotation_style(copy).name, "Titles");
        doc.set_current_annotation_style(copy);
        assert_eq!(doc.current_annotation_style(), copy);
        let mut text = note();
        text.style = copy;
        let id = doc.add_annotation(Annotation::Text(text));
        // A note at the style's height follows the style's new height.
        doc.change_annotation_style(copy, |s| s.text_height = 7.0);
        let crate::Shape::Annotation(Annotation::Text(changed)) = &doc.state().objects[0].shape
        else {
            panic!("text");
        };
        assert!((changed.height - 7.0).abs() < 1e-12);
        assert!(!doc.delete_annotation_style(copy), "in use");
        doc.remove(&[id]);
        assert!(doc.delete_annotation_style(copy));
        assert_eq!(doc.current_annotation_style(), 0);
    }

    #[test]
    fn a_style_used_only_by_a_dimension_is_kept() {
        let mut doc = Document::default();
        let copy = doc.copy_annotation_style(0, "Dimensions".to_owned());
        let id = doc.add_annotation(Annotation::Dimension(Dimension {
            kind: DimensionKind::Aligned,
            first: [0.0; 3],
            second: [10.0, 0.0, 0.0],
            line: [5.0, 5.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: copy,
            text: None,
            text_offset: None,
        }));
        assert!(
            !doc.delete_annotation_style(copy),
            "in use by the dimension"
        );
        doc.remove(&[id]);
        assert!(doc.delete_annotation_style(copy));
    }

    #[test]
    fn a_dimension_arrow_keeps_its_paper_size_at_1_50_and_1_200() {
        for metres in [false, true] {
            let mut doc = Document::default();
            if metres {
                doc.set_unit(crate::Unit::Metres, false);
            }
            let dimension = Annotation::Dimension(Dimension {
                kind: DimensionKind::Aligned,
                first: [0.0; 3],
                second: [10.0, 0.0, 0.0],
                line: [5.0, 5.0, 0.0],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                style: doc.current_annotation_style(),
                text: None,
                text_offset: None,
            });
            // The longest span of each arrowhead on the page, in model units, per unit of denominator.
            let arrow_at = |denominator: f64| -> f64 {
                let drawing =
                    crate::shape::annotation_drawing_on_page(&dimension, doc.state(), denominator);
                let longest = drawing
                    .fills
                    .iter()
                    .flatten()
                    .map(|head| {
                        let points = head.sample().expect("a sampled arrowhead");
                        let mut longest = 0.0_f64;
                        for (i, a) in points.iter().enumerate() {
                            for b in &points[i + 1..] {
                                let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                                longest =
                                    longest.max((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
                            }
                        }
                        longest
                    })
                    .fold(0.0, f64::max);
                longest / denominator
            };
            let (fifty, two_hundred) = (arrow_at(50.0), arrow_at(200.0));
            assert!(fifty > 0.0, "the dimension draws an arrowhead");
            assert!(
                (fifty - two_hundred).abs() <= 1e-9 * fifty,
                "metres {metres}: {fifty} at 1:50, {two_hundred} at 1:200"
            );
        }
    }

    #[test]
    fn a_model_dimension_is_sized_at_the_document_drawing_scale() {
        // The longest span of the first arrowhead, in model units.
        let arrow_in_model = |doc: &Document| {
            let dimension = Annotation::Dimension(Dimension {
                kind: DimensionKind::Aligned,
                first: [0.0; 3],
                second: [10.0, 0.0, 0.0],
                line: [5.0, 5.0, 0.0],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                style: doc.current_annotation_style(),
                text: None,
                text_offset: None,
            });
            let drawing = crate::shape::annotation_drawing(&dimension, doc.state(), None);
            let head = drawing.fills.iter().flatten().next().expect("an arrowhead");
            let points = head.sample().expect("a sampled arrowhead");
            let mut longest = 0.0_f64;
            for (i, a) in points.iter().enumerate() {
                for b in &points[i + 1..] {
                    longest = longest.max(((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt());
                }
            }
            longest
        };
        // Millimetres: the style's paper size times the denominator, at 1:100 and at 1:1.
        let mut mm = Document::default();
        assert_eq!(mm.annotation_scale(), 100.0);
        let at_100 = arrow_in_model(&mm);
        mm.set_annotation_scale(1.0);
        let at_1 = arrow_in_model(&mm);
        assert!(at_1 > 0.0);
        assert!(
            (at_100 - 100.0 * at_1).abs() <= 1e-9 * at_100,
            "{at_100} vs {at_1}"
        );
        // Metres: the same paper size is a thousandth of that in millimetres.
        let mut m = Document::default();
        m.set_unit(crate::Unit::Metres, false);
        let metres_at_100 = arrow_in_model(&m);
        assert!(
            (metres_at_100 - at_100 / 1000.0).abs() <= 1e-9 * at_100,
            "metres {metres_at_100} vs millimetres {at_100}"
        );
    }

    /// An arc of radius 10 about the origin from `from` to `to` degrees, its dimension arc at
    /// radius `at`, through the middle.
    fn arc_length(from: f64, to: f64, at: f64) -> ArcLengthDimension {
        let on = |r: f64, degrees: f64| {
            let (s, c) = degrees.to_radians().sin_cos();
            [r * c, r * s, 0.0]
        };
        ArcLengthDimension {
            centre: [0.0; 3],
            start: on(10.0, from),
            end: on(10.0, to),
            arc_at: on(at, (from + to) / 2.0),
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: None,
            partial: false,
            leader: false,
        }
    }

    #[test]
    fn an_arc_length_dimension_measures_along_the_arc_counter_clockwise() {
        use std::f64::consts::PI;
        let half = arc_length(0.0, 180.0, 15.0);
        assert!((half.value() - 10.0 * PI).abs() < 1e-9);
        // From 300° on to 60°: a third of a turn, past the X axis.
        let third = arc_length(300.0, 420.0, 15.0);
        assert!((third.value() - 10.0 * 2.0 * PI / 3.0).abs() < 1e-9);
        // Moved and turned, it measures the same.
        let turned = Annotation::ArcLength(third.clone()).mapped(&Similarity::rotation(
            [5.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            1.0,
        ));
        let Annotation::ArcLength(turned) = turned else {
            panic!("not an arc length dimension");
        };
        assert!((turned.value() - third.value()).abs() < 1e-9);
    }

    #[test]
    fn an_arc_length_dimensions_extension_lines_are_parallel_under_a_quarter_turn() {
        let style = &standard_styles(false)[0];
        let offset = style.extension_offset();
        // A wide arc: the extension lines run out from the centre.
        let wide = arc_length(0.0, 120.0, 15.0).parts(style, 1.0, "20.94".to_owned());
        let first = wide.lines[0];
        assert!((first.0[0] - (10.0 + offset)).abs() < 1e-9 && first.0[1].abs() < 1e-9);
        assert!(first.1[1].abs() < 1e-9, "radial along X: {first:?}");
        // A narrow arc: both run along its middle direction, here straight up.
        let narrow = arc_length(60.0, 120.0, 15.0).parts(style, 1.0, "10.47".to_owned());
        for (a, b) in &narrow.lines[..2] {
            assert!((a[0] - b[0]).abs() < 1e-9, "parallel to Y: {a:?} {b:?}");
            assert!(b[1] > a[1]);
        }
        // The arrows sit on the dimension arc, the text beyond its middle under the symbol.
        for arrow in &narrow.arrows {
            assert!((arrow[0][0].hypot(arrow[0][1]) - 15.0).abs() < 1e-9);
        }
        assert!(narrow.text.origin[1] > 15.0);
        assert_eq!(narrow.text.content, "10.47");
        // A dimension arc inside the arc points its extension lines inwards.
        let inside = arc_length(0.0, 120.0, 6.0).parts(style, 1.0, String::new());
        let (a, b) = inside.lines[0];
        assert!(b[0] < a[0]);
    }

    #[test]
    fn a_circular_hatch_loop_stays_a_circle_under_a_move_and_turn_and_not_under_a_stretch() {
        let hatch = Annotation::Hatch(Hatch {
            loops: vec![curva_kernel::Curve::circle([0.0; 3], 5.0).unwrap()],
            pattern: "Solid".to_owned(),
            scale: 1.0,
            rotation: 0.0,
            base: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        });
        // A quarter turn about Z, then a move to (3, 4, 0).
        let turn_and_move = [
            [0.0, 1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [3.0, 4.0, 0.0, 1.0],
        ];
        let Annotation::Hatch(moved) = hatch.placed(&turn_and_move) else {
            panic!("the hatch became something else");
        };
        let curva_kernel::Curve::Circle { centre, radius, .. } = moved.loops[0] else {
            panic!("the circle became {:?}", moved.loops[0]);
        };
        assert!((centre[0] - 3.0).abs() < 1e-9 && (centre[1] - 4.0).abs() < 1e-9);
        assert!(centre[2].abs() < 1e-9);
        assert!((radius - 5.0).abs() < 1e-9);
        // Stretched in X only: an ellipse, which is a spline.
        let stretch = [
            [2.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let Annotation::Hatch(wide) = hatch.placed(&stretch) else {
            panic!("the hatch became something else");
        };
        assert!(
            matches!(wide.loops[0], curva_kernel::Curve::Nurbs { .. }),
            "{:?}",
            wide.loops[0]
        );
    }
}

/// Whether the shape is an annotation with a typed text the find changes.
fn holds_text(shape: &crate::Shape, find: &str, options: crate::find_text::FindOptions) -> bool {
    let crate::Shape::Annotation(annotation) = shape else {
        return false;
    };
    let changes = |text: &str| crate::find_text::replace_in(text, find, "", options).is_some();
    match annotation {
        Annotation::Text(text) => changes(&text.content),
        Annotation::Leader(leader) => changes(&leader.content),
        Annotation::Dimension(d) => d.text.as_deref().is_some_and(changes),
        Annotation::Radial(r) => r.text.as_deref().is_some_and(changes),
        Annotation::Angle(a) => a.text.as_deref().is_some_and(changes),
        _ => false,
    }
}

/// Replaces `find` in the annotation's typed text; whether it changed.
fn replace_text(
    annotation: &mut Annotation,
    find: &str,
    with: &str,
    options: crate::find_text::FindOptions,
) -> bool {
    fn in_string(
        text: &mut String,
        find: &str,
        with: &str,
        options: crate::find_text::FindOptions,
    ) -> bool {
        match crate::find_text::replace_in(text, find, with, options) {
            Some(new) => {
                *text = new;
                true
            }
            None => false,
        }
    }
    match annotation {
        Annotation::Text(text) => in_string(&mut text.content, find, with, options),
        Annotation::Leader(leader) => in_string(&mut leader.content, find, with, options),
        Annotation::Dimension(d) => d
            .text
            .as_mut()
            .is_some_and(|text| in_string(text, find, with, options)),
        Annotation::Radial(r) => r
            .text
            .as_mut()
            .is_some_and(|text| in_string(text, find, with, options)),
        Annotation::Angle(a) => a
            .text
            .as_mut()
            .is_some_and(|text| in_string(text, find, with, options)),
        _ => false,
    }
}

#[cfg(test)]
mod find_tests {
    use super::*;
    use crate::{Document, Shape};

    fn note(content: &str) -> Annotation {
        Annotation::Text(Text {
            content: content.to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 250.0,
            font: None,
            align: TextAlign::default(),
            style: 0,
        })
    }

    fn dimension(text: Option<&str>) -> Annotation {
        Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [0.0; 3],
            second: [1000.0, 0.0, 0.0],
            line: [0.0, 300.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: text.map(str::to_owned),
            text_offset: None,
        })
    }

    fn texts(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .filter_map(|object| match &object.shape {
                Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
                Shape::Annotation(Annotation::Dimension(d)) => d.text.clone(),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn find_and_replace_changes_every_typed_text_as_one_undo_step() {
        let mut doc = Document::default();
        doc.add_annotation(note("Kitchen 1"));
        doc.add_annotation(dimension(Some("Kitchen <>")));
        doc.add_annotation(note("Hall"));
        assert_eq!(doc.replace_in_texts("Kitchen", "Living"), 2);
        assert_eq!(texts(&doc), ["Living 1", "Living <>", "Hall"]);
        assert!(doc.undo(), "the whole replace is one step");
        assert_eq!(texts(&doc), ["Kitchen 1", "Kitchen <>", "Hall"]);
    }

    #[test]
    fn a_find_with_no_match_or_an_empty_find_changes_nothing_and_adds_no_step() {
        let mut doc = Document::default();
        doc.add_annotation(note("Hall"));
        assert_eq!(doc.replace_in_texts("Kitchen", "Living"), 0);
        assert_eq!(doc.replace_in_texts("", "x"), 0);
        assert!(!doc.undo(), "nothing was changed, so nothing to undo");
    }

    #[test]
    fn selected_only_changes_the_selected_texts() {
        let mut doc = Document::default();
        let first = doc.add_annotation(note("Kitchen A"));
        doc.add_annotation(note("Kitchen B"));
        let options = crate::find_text::FindOptions::default();
        assert_eq!(
            doc.find_replace("Kitchen", "Hall", options, Some(&[first])),
            1
        );
        assert_eq!(texts(&doc), ["Hall A", "Kitchen B"]);
    }

    #[test]
    fn a_dimension_without_typed_text_is_left_alone() {
        let mut doc = Document::default();
        doc.add_annotation(dimension(None));
        assert_eq!(doc.replace_in_texts("<>", "x"), 0);
    }
}

#[cfg(test)]
mod override_tests {
    use super::*;
    use crate::Document;

    fn typed(text: &str, second: f64) -> Annotation {
        Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [0.0; 3],
            second: [second, 0.0, 0.0],
            line: [0.0, 300.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: Some(text.to_owned()),
            text_offset: None,
        })
    }

    /// The number drawn for a dimension: what its text shows after `<>` and the words around it.
    fn drawn(doc: &Document, annotation: &Annotation) -> String {
        let parts = crate::shape::annotation_parts(annotation, doc.state(), None)
            .expect("a dimension has parts");
        parts.text.content
    }

    #[test]
    fn the_measured_number_goes_where_the_placeholder_is_in_millimetres() {
        let doc = Document::default();
        let shown = drawn(&doc, &typed("Hall <>", 1000.0));
        let number: f64 = shown
            .strip_prefix("Hall ")
            .and_then(|n| n.trim().parse().ok())
            .unwrap_or(f64::NAN);
        assert!((number - 1000.0).abs() < 1e-6, "{shown}");
    }

    #[test]
    fn the_number_follows_the_object_when_it_is_measured_again() {
        let doc = Document::default();
        let moved = drawn(&doc, &typed("Hall <>", 2000.0));
        assert!(
            moved.starts_with("Hall ") && moved.contains("2000"),
            "{moved}"
        );
    }

    #[test]
    fn the_placeholder_takes_the_metres_of_a_metre_model() {
        let mut doc = Document::default();
        doc.set_unit(crate::Unit::Metres, false);
        let shown = drawn(&doc, &typed("Hall <>", 5.0));
        let number: f64 = shown
            .strip_prefix("Hall ")
            .and_then(|n| n.trim().parse().ok())
            .unwrap_or(f64::NAN);
        assert!((number - 5.0).abs() < 1e-6, "{shown}");
    }

    #[test]
    fn a_prefix_and_a_tolerance_go_around_the_measured_number() {
        let doc = Document::default();
        let shown = drawn(&doc, &typed("Ø<> ±0.5", 900.0));
        assert!(
            shown.starts_with('Ø') && shown.ends_with(" ±0.5"),
            "{shown}"
        );
        assert!(shown.contains("900"), "{shown}");
    }

    #[test]
    fn an_equal_spacing_text_shows_the_count_and_the_spacing() {
        let doc = Document::default();
        let shown = drawn(&doc, &typed("3 x <>", 900.0));
        assert!(
            shown.starts_with("3 x ") && shown.contains("900"),
            "{shown}"
        );
        assert_eq!(drawn(&doc, &typed("EQ", 900.0)), "EQ");
    }
}

#[cfg(test)]
mod text_offset_tests {
    use super::*;
    use crate::Document;

    fn dimension() -> Dimension {
        Dimension {
            kind: DimensionKind::Horizontal,
            first: [0.0; 3],
            second: [1000.0, 0.0, 0.0],
            line: [0.0, 300.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: None,
            text_offset: None,
        }
    }

    fn style() -> AnnotationStyle {
        standard_styles(false).into_iter().next().unwrap()
    }

    #[test]
    fn a_far_text_gets_a_leader_and_a_near_one_does_not() {
        let style = style();
        let plain = dimension().parts(&style, 1.0, "1000".to_owned());
        let near = Dimension {
            text_offset: Some([0.0, 2.0]),
            ..dimension()
        }
        .parts(&style, 1.0, "1000".to_owned());
        assert_eq!(
            near.lines.len(),
            plain.lines.len(),
            "a small move keeps no leader"
        );
        let far = Dimension {
            text_offset: Some([0.0, 1000.0]),
            ..dimension()
        }
        .parts(&style, 1.0, "1000".to_owned());
        assert_eq!(
            far.lines.len(),
            plain.lines.len() + 1,
            "a far text is joined by a leader"
        );
        let moved: f64 = (0..3)
            .map(|i| (far.text.origin[i] - plain.text.origin[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!((moved - 1000.0).abs() < 1e-6, "{moved}");
    }

    #[test]
    fn the_text_moves_in_millimetres_and_text_home_puts_it_back() {
        let mut doc = Document::default();
        let id = doc.add_annotation(Annotation::Dimension(dimension()));
        assert_eq!(doc.set_text_offset(&[id], Some([0.0, 500.0])), 1);
        assert_eq!(doc.set_text_offset(&[id], None), 1, "TextHome");
        assert_eq!(doc.set_text_offset(&[id], None), 0, "already home");
        assert!(doc.undo());
        assert!(doc.undo());
        assert!(!doc.undo(), "two moves, two steps");
    }
}

/// Which edge of its texts [`Annotation`]-level `align_texts` lines up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextEdge {
    /// The left edge, along the reading direction.
    Left,
    /// The baseline.
    Bottom,
    /// The top of the capital letters.
    Top,
}

#[cfg(test)]
mod align_tests {
    use super::*;
    use crate::Document;

    fn text_at(origin: Point, height: f64) -> Annotation {
        Annotation::Text(Text {
            content: "Note".to_owned(),
            origin,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height,
            font: None,
            align: TextAlign::Left,
            style: 0,
        })
    }

    fn origin_of(doc: &Document, id: u64) -> Point {
        match &doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
        {
            crate::Shape::Annotation(Annotation::Text(t)) => t.origin,
            _ => panic!("not a text"),
        }
    }

    #[test]
    fn texts_line_up_by_their_left_edges_and_bottoms_and_tops() {
        let mut doc = Document::default();
        let a = doc.add_annotation(text_at([10.0, 0.0, 0.0], 5.0));
        let b = doc.add_annotation(text_at([40.0, 30.0, 0.0], 8.0));
        assert_eq!(doc.align_texts(&[a, b], TextEdge::Left), 1);
        assert!((origin_of(&doc, b)[0] - 10.0).abs() < 1e-9);
        assert_eq!(doc.align_texts(&[a, b], TextEdge::Bottom), 1);
        assert!(origin_of(&doc, a)[1].abs() < 1e-9 && origin_of(&doc, b)[1].abs() < 1e-9);
        assert!(doc.undo());
        assert!(origin_of(&doc, b)[1] > 29.0, "the bottom step is undone");
    }

    #[test]
    fn tops_line_up_by_the_top_of_the_letters() {
        let mut doc = Document::default();
        let a = doc.add_annotation(text_at([0.0, 0.0, 0.0], 5.0));
        let b = doc.add_annotation(text_at([0.0, 20.0, 0.0], 10.0));
        assert_eq!(doc.align_texts(&[a, b], TextEdge::Top), 1);
        assert!(origin_of(&doc, a)[1].abs() < 1e-9, "the lowest top stays");
        assert!(
            (origin_of(&doc, b)[1] + 5.0).abs() < 1e-9,
            "its top is at 5"
        );
    }
}
