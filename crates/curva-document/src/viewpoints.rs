//! Viewpoints: the model's own cuts and cameras, listed by themselves, so that every section in the
//! model can be seen and a view made from any of them (spec `docs/specs/layouts-and-views-panels.md`
//! §2.2 and §6 item 3). Nothing is stored: each viewpoint is derived from the model's levels and
//! section lines when it is listed, so listing changes nothing and is not an undo step.

use crate::section_view::SectionCut;
use crate::{Document, SavedView, Shape};
use curva_kernel::Point;

/// The distance of a flat view, as the viewport gives it (its flat views' camera distance).
const FLAT_DISTANCE: f64 = 330.0;
/// A plan looks down: forward is -Z, right is +X and up is +Y, as the viewport's Top view has them.
const PLAN_AXES: [Point; 3] = [[0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

/// What a viewpoint is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewpointKind {
    /// A plan: the model cut at a level's cut plane, looking down.
    Plan,
    /// A section: the model cut along a section line.
    Section,
    /// An elevation the model stores. The model stores none as a viewpoint of its own, so none is listed.
    Elevation,
    /// A camera the model stores. The model stores none apart from its saved views, so none is listed.
    Camera,
}

/// A cut or camera of the model, as a view is made from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Viewpoint {
    /// What it is.
    pub kind: ViewpointKind,
    /// Its name: the level's name for a plan, the section line's reference for a section.
    pub name: String,
    /// The level a plan is cut at, by id.
    pub level: Option<u64>,
    /// The section line a section is cut along, by its curve object's id.
    pub line: Option<u64>,
    /// Where the camera looks at.
    pub target: Point,
    /// The camera's yaw, in radians.
    pub yaw: f64,
    /// The camera's pitch, in radians.
    pub pitch: f64,
    /// The camera's distance.
    pub distance: f64,
    /// The camera's axes (forward, right, up) for a flat view; `None` for a perspective one.
    pub axes: Option<[Point; 3]>,
    /// Whether the camera is parallel.
    pub parallel: bool,
    /// The cut of a section: where its pieces lie and the side it keeps.
    pub section_cut: Option<SectionCut>,
}

impl Document {
    /// The model's viewpoints: one plan per level, oldest level first, then one section per section
    /// line, in the order the lines were made. Derived from the model each time it is asked.
    #[must_use]
    pub fn viewpoints(&self) -> Vec<Viewpoint> {
        let centre = self.model_centre();
        let mut list: Vec<Viewpoint> = self
            .state
            .levels
            .list()
            .iter()
            .map(|level| Viewpoint {
                kind: ViewpointKind::Plan,
                name: level.name.clone(),
                level: Some(level.id),
                line: None,
                target: [centre[0], centre[1], level.elevation + level.cut_height],
                yaw: 0.0,
                pitch: 0.0,
                distance: FLAT_DISTANCE,
                axes: Some(PLAN_AXES),
                parallel: true,
                section_cut: None,
            })
            .collect();
        for (index, line) in self.section_line_list().iter().enumerate() {
            if let Some(viewpoint) = self.section_viewpoint(line, index) {
                list.push(viewpoint);
            }
        }
        list
    }

    /// The section viewpoint of one section line: a flat view looking across the line, to the side it
    /// keeps, with the line's depth. `None` when the line has no curve or no length. `number` is the
    /// line's place in the list, from one, for a line with no reference.
    fn section_viewpoint(
        &self,
        line: &crate::section_line::SectionLine,
        number: usize,
    ) -> Option<Viewpoint> {
        let object = self
            .state
            .objects
            .iter()
            .find(|object| object.id == line.object)?;
        let Shape::Curve(curve) = &object.shape else {
            return None;
        };
        let points = curve.sample().ok()?;
        let first = *points.first()?;
        let last = *points.last()?;
        let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
        let length = dx.hypot(dy);
        if length.is_nan() || length <= 0.0 {
            return None;
        }
        let along = [dx / length, dy / length, 0.0];
        // The side a line looks to is the left of its direction, or the right when it is flipped.
        let left = [-along[1], along[0], 0.0];
        let keep = if line.flip { left.map(|v| -v) } else { left };
        // Forward is `keep`, up is Z, so right is forward cross up.
        let right = [keep[1], -keep[0], 0.0];
        let reference = line.reference.trim();
        let name = if reference.is_empty() {
            number.to_string()
        } else {
            reference.to_owned()
        };
        Some(Viewpoint {
            kind: ViewpointKind::Section,
            name,
            level: None,
            line: Some(line.object),
            target: [(first[0] + last[0]) / 2.0, (first[1] + last[1]) / 2.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            distance: FLAT_DISTANCE,
            axes: Some([keep, right, [0.0, 0.0, 1.0]]),
            parallel: true,
            section_cut: Some(SectionCut {
                origin: [first[0], first[1], 0.0],
                along,
                keep,
                // The pieces a line cuts are not worked out yet, so the cut carries the line only.
                stretches: Vec::new(),
                depth: line.depth,
                line: line.object,
            }),
        })
    }

    /// Makes a saved view from a viewpoint, as one undo step: a view with its camera, its cut or its
    /// level, under the next free name for the viewpoint. Several views can be made from one viewpoint,
    /// and each is a view of its own. Returns the new view's id, or 0 if it could not be saved.
    pub fn view_from_viewpoint(&mut self, viewpoint: &Viewpoint) -> u64 {
        let name = self.unused_view_name(&default_view_name(viewpoint));
        let view = SavedView {
            id: 0,
            name: name.clone(),
            kind: view_kind_word(viewpoint.kind).to_owned(),
            target: viewpoint.target,
            yaw: viewpoint.yaw,
            pitch: viewpoint.pitch,
            distance: viewpoint.distance,
            axes: viewpoint.axes,
            parallel: viewpoint.parallel,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            shows_above: false,
            level: viewpoint.level,
            crop: None,
            folder: None,
            scale: None,
            section_cut: viewpoint.section_cut.clone(),
            depends_on: None,
        };
        self.save_view(view);
        self.saved_view(&name).map_or(0, |saved| saved.id)
    }

    /// The middle of the model's bounds in plan, or the origin when nothing in the model has bounds.
    fn model_centre(&self) -> [f64; 2] {
        let mut low: Option<Point> = None;
        let mut high: Option<Point> = None;
        for (min, max) in self
            .state
            .objects
            .iter()
            .filter_map(|object| object.shape.bounds())
        {
            low = Some(low.map_or(min, |l| std::array::from_fn(|i| l[i].min(min[i]))));
            high = Some(high.map_or(max, |h| std::array::from_fn(|i| h[i].max(max[i]))));
        }
        match (low, high) {
            (Some(low), Some(high)) => [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0],
            _ => [0.0, 0.0],
        }
    }
}

/// The name a view made from a viewpoint takes when none is given: `Plan, <level>` or `Section <line>`.
fn default_view_name(viewpoint: &Viewpoint) -> String {
    match viewpoint.kind {
        ViewpointKind::Plan => format!("Plan, {}", viewpoint.name),
        ViewpointKind::Section => format!("Section {}", viewpoint.name),
        ViewpointKind::Elevation | ViewpointKind::Camera => viewpoint.name.clone(),
    }
}

/// The word a saved view stores for its viewpoint's kind. A plan is a Top view cut at its level.
fn view_kind_word(kind: ViewpointKind) -> &'static str {
    match kind {
        ViewpointKind::Plan => "Top",
        ViewpointKind::Section => "Section",
        ViewpointKind::Elevation => "Front",
        ViewpointKind::Camera => "Perspective",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_with_two_levels_and_a_section_line_lists_two_plans_then_the_section() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        let first = doc.add_level("First", 3000.0).unwrap();
        let line = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]], 5000.0, "A")
            .unwrap();
        let list = doc.viewpoints();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].kind, ViewpointKind::Plan);
        assert_eq!(list[0].name, "Ground");
        assert_eq!(list[0].level, Some(ground));
        assert_eq!(list[1].kind, ViewpointKind::Plan);
        assert_eq!(list[1].name, "First");
        assert_eq!(list[1].level, Some(first));
        let cut_of_first = doc.state.levels.get(first).unwrap().cut_height;
        assert_eq!(list[1].target[2], 3000.0 + cut_of_first);
        assert_eq!(list[2].kind, ViewpointKind::Section);
        assert_eq!(list[2].name, "A");
        assert_eq!(list[2].line, Some(line));
        let cut = list[2].section_cut.as_ref().unwrap();
        assert_eq!(cut.along, [1.0, 0.0, 0.0]);
        assert_eq!(cut.depth, 5000.0);
        assert!(cut.stretches.is_empty());
    }

    #[test]
    fn a_flipped_section_line_keeps_the_other_side() {
        let mut doc = Document::default();
        let line = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]], 5000.0, "A")
            .unwrap();
        let before = doc.viewpoints()[0].section_cut.as_ref().unwrap().keep;
        assert!(doc.flip_section_line(line));
        let after = doc.viewpoints()[0].section_cut.as_ref().unwrap().keep;
        assert_eq!(before, [0.0, 1.0, 0.0]);
        assert_eq!(after, [0.0, -1.0, 0.0]);
    }

    #[test]
    fn an_empty_model_lists_nothing() {
        let doc = Document::default();
        assert!(doc.viewpoints().is_empty());
    }

    #[test]
    fn a_view_from_a_plan_keeps_its_level_and_its_cut() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        doc.add_level("First", 3000.0).unwrap();
        let list = doc.viewpoints();
        let id = doc.view_from_viewpoint(&list[0]);
        let view = doc.view_by_id(id).unwrap();
        assert_eq!(view.name, "Plan, Ground");
        assert_eq!(view.kind, "Top");
        assert_eq!(view.level, Some(ground));
        assert_eq!(view.target[2], list[0].target[2]);
        assert!(doc.undo());
        assert!(doc.views().is_empty());
    }

    #[test]
    fn two_views_made_from_one_viewpoint_are_two_views_with_its_cut() {
        let mut doc = Document::default();
        doc.add_section_line(vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]], 5000.0, "A")
            .unwrap();
        let list = doc.viewpoints();
        let first = doc.view_from_viewpoint(&list[0]);
        let second = doc.view_from_viewpoint(&list[0]);
        assert_ne!(first, second);
        assert_eq!(doc.views().len(), 2);
        let a = doc.view_by_id(first).unwrap();
        let b = doc.view_by_id(second).unwrap();
        assert_eq!(a.name, "Section A");
        assert_eq!(b.name, "Section A 2");
        assert_eq!(a.kind, "Section");
        assert_eq!(a.section_cut, list[0].section_cut);
        assert_eq!(b.section_cut, list[0].section_cut);
    }
}
