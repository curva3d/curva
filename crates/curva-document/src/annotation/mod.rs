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

/// The user text on a mark's point in a `.3dm` file: the id of the mark it is (its object id in
/// the document). The drawn copy of the mark, in the same group, carries [`MARK_PART_KEY`] with the
/// same id, so the reader drops the copy when the point comes back as the mark.
pub const MARK_OF_KEY: &str = "curva.markof";

/// The user text on each drawn line or text of a mark's group in a `.3dm` file: the id of the mark
/// it draws (see [`MARK_OF_KEY`]).
pub const MARK_PART_KEY: &str = "curva.markpart";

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
mod tests;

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
mod find_tests;

#[cfg(test)]
mod override_tests;

#[cfg(test)]
mod text_offset_tests;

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
mod align_tests;
