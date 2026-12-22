//! Annotation that belongs to a view (spec `layouts-and-views-panels.md` §2.2a, decided by the
//! coordinator on 22 Dec 2026): a dimension, text or tag drawn in a view belongs to that view and
//! shows only there, as in Revit. Annotation drawn in the model, outside any view, shows
//! everywhere, as it does today. The rule is `State::annotation_shows`: every place that draws
//! (the viewports, the details on sheets, the print) asks it, and nothing else decides. The
//! owner's decision can still change; then only this file changes.

use crate::{Document, Shape, State};

impl State {
    /// Whether an object shows in a viewport that looks at `view` (None for the model itself).
    /// Model annotation and all geometry show everywhere; annotation that belongs to a view shows
    /// only in that view.
    #[must_use]
    pub fn annotation_shows(&self, object: u64, view: Option<u64>) -> bool {
        match self.annotation_views.get(&object) {
            None => true,
            Some(owner) => view == Some(*owner),
        }
    }
}

impl Document {
    /// The view an annotation object belongs to, if it belongs to one.
    #[must_use]
    pub fn view_of_annotation(&self, object: u64) -> Option<u64> {
        self.state.annotation_views.get(&object).copied()
    }

    /// Whether an object shows in a viewport that looks at `view` (None for the model itself).
    #[must_use]
    pub fn shows_in_view(&self, object: u64, view: Option<u64>) -> bool {
        self.state.annotation_shows(object, view)
    }

    /// Gives an annotation object to a view, or back to the model (None). False when there is no
    /// such annotation object, or the view is not there.
    pub fn set_annotation_view(&mut self, object: u64, view: Option<u64>) -> bool {
        let is_annotation = self
            .state
            .objects
            .iter()
            .any(|o| o.id == object && matches!(o.shape, Shape::Annotation(_)));
        if !is_annotation {
            return false;
        }
        match view {
            None => {
                self.state.annotation_views.remove(&object);
                true
            }
            Some(view) if self.views().iter().any(|v| v.id == view) => {
                self.state.annotation_views.insert(object, view);
                true
            }
            Some(_) => false,
        }
    }

    /// The annotation objects that belong to a view, in the objects' order.
    #[must_use]
    pub fn annotations_of_view(&self, view: u64) -> Vec<u64> {
        self.state
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|id| self.view_of_annotation(*id) == Some(view))
            .collect()
    }

    /// Takes away the annotation that belongs to a view, with the view's links to it. Returns the
    /// objects removed. Called when the view is deleted, so both go in the same undo step.
    pub(crate) fn remove_view_annotation(&mut self, view: u64) -> Vec<u64> {
        let gone = self.annotations_of_view(view);
        if !gone.is_empty() {
            self.remove(&gone);
        }
        self.state
            .annotation_views
            .retain(|_, owner| *owner != view);
        gone
    }

    /// "Duplicate with annotation": the view is duplicated as a plain duplicate is, and each
    /// annotation object that belongs to the original is copied on the same layer and belongs to
    /// the copy. A plain duplicate leaves the annotation out. Returns the copy's name.
    pub fn duplicate_view_with_annotation(&mut self, name: &str) -> Option<String> {
        let original = self.saved_view(name)?.id;
        // The annotation is gathered first, so a view is made only when all of it can be copied.
        let parts: Vec<(Shape, u64)> = self
            .annotations_of_view(original)
            .into_iter()
            .map(|object| {
                self.state
                    .objects
                    .iter()
                    .find(|o| o.id == object)
                    .map(|found| (found.shape.clone(), found.layer))
            })
            .collect::<Option<Vec<_>>>()?;
        let copy_name = self.duplicate_view(name)?;
        let copy = self.saved_view(&copy_name)?.id;
        for (shape, layer) in parts {
            let id = self.add_shape_on(shape, Some(layer));
            self.state.annotation_views.insert(id, copy);
        }
        Some(copy_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Curve;

    fn annotation(doc: &mut Document) -> u64 {
        let text = crate::annotation::Text {
            content: "Kitchen".to_owned(),
            origin: [1.0, 1.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 2.5,
            font: None,
            align: crate::annotation::TextAlign::Left,
            style: doc.current_annotation_style(),
        };
        doc.add_shape(Shape::Annotation(crate::annotation::Annotation::Text(text)))
    }

    fn view_named(doc: &mut Document, name: &str) -> u64 {
        let view = serde_json::from_value(serde_json::json!({
            "name": name,
            "kind": "Top",
            "target": [0.0, 0.0, 0.0],
            "yaw": 0.0,
            "pitch": 0.0,
            "distance": 5.0,
            "parallel": true,
            "locked": false,
            "scale": 0.02,
        }))
        .unwrap();
        doc.save_view(view);
        doc.saved_view(name).unwrap().id
    }

    #[test]
    fn a_view_annotation_shows_only_in_its_view_and_model_annotation_everywhere() {
        let mut doc = Document::default();
        let text = annotation(&mut doc);
        let view = view_named(&mut doc, "Plan");
        assert!(doc.shows_in_view(text, None));
        assert!(doc.set_annotation_view(text, Some(view)));
        assert!(doc.shows_in_view(text, Some(view)));
        assert!(!doc.shows_in_view(text, None), "not in the model view");
        let other = view_named(&mut doc, "Section");
        assert!(!doc.shows_in_view(text, Some(other)));
        assert!(doc.set_annotation_view(text, None));
        assert!(
            doc.shows_in_view(text, Some(other)),
            "back to the model: everywhere"
        );
    }

    #[test]
    fn plain_duplicate_leaves_annotation_out_and_with_annotation_copies_it() {
        let mut doc = Document::default();
        let text = annotation(&mut doc);
        let view = view_named(&mut doc, "Plan");
        doc.set_annotation_view(text, Some(view));
        let plain = doc.duplicate_view("Plan").unwrap();
        let plain_id = doc.saved_view(&plain).unwrap().id;
        assert!(doc.annotations_of_view(plain_id).is_empty());
        let with = doc.duplicate_view_with_annotation("Plan").unwrap();
        let with_id = doc.saved_view(&with).unwrap().id;
        let copied = doc.annotations_of_view(with_id);
        assert_eq!(copied.len(), 1);
        assert_ne!(copied[0], text, "a copy, not the original");
        assert_eq!(
            doc.annotations_of_view(view),
            vec![text],
            "the original keeps its own"
        );
    }

    #[test]
    fn deleting_a_view_takes_its_annotation_with_it() {
        let mut doc = Document::default();
        let text = annotation(&mut doc);
        let view = view_named(&mut doc, "Plan");
        doc.set_annotation_view(text, Some(view));
        assert!(doc.delete_view("Plan"));
        assert!(doc.state().objects.iter().all(|o| o.id != text));
        assert!(doc.state().annotation_views.is_empty());
    }

    #[test]
    fn the_annotation_link_is_saved_and_read_back() {
        let folder = std::env::temp_dir().join(format!("curva-annot-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("annotation.curva");
        let mut doc = Document::default();
        let text = annotation(&mut doc);
        let view = view_named(&mut doc, "Plan");
        doc.set_annotation_view(text, Some(view));
        doc.write_copy(&path).unwrap();
        let back = Document::open(&path).unwrap();
        let view_back = back.saved_view("Plan").unwrap().id;
        assert_eq!(back.annotations_of_view(view_back), vec![text]);
        assert!(!back.shows_in_view(text, None));
    }

    #[test]
    fn an_annotation_made_in_a_view_belongs_to_it_and_one_in_the_model_does_not() {
        let mut doc = Document::default();
        let view = view_named(&mut doc, "Plan");
        doc.set_active_view(Some(view));
        let inside = annotation(&mut doc);
        doc.set_active_view(None);
        let outside = annotation(&mut doc);
        assert_eq!(doc.view_of_annotation(inside), Some(view));
        assert_eq!(doc.view_of_annotation(outside), None);
    }

    #[test]
    fn a_detail_being_worked_in_wins_over_the_shown_view() {
        let mut doc = Document::default();
        let plan = view_named(&mut doc, "Plan");
        let detail = view_named(&mut doc, "Kitchen detail");
        doc.set_active_view(Some(plan));
        doc.set_entered_view(Some(detail));
        let inside = annotation(&mut doc);
        doc.set_entered_view(None);
        let after = annotation(&mut doc);
        assert_eq!(doc.view_of_annotation(inside), Some(detail));
        assert_eq!(
            doc.view_of_annotation(after),
            Some(plan),
            "leaving the detail keeps the shown view"
        );
    }

    #[test]
    fn geometry_is_never_given_to_a_view() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let view = view_named(&mut doc, "Plan");
        assert!(!doc.set_annotation_view(line, Some(view)));
    }
}

impl State {
    /// Whether an annotation object shows in a drawing of `view`, where `plan` says whether that
    /// view is a plan. A section mark (a mark some section line keeps) shows in plan views only;
    /// everything else follows `annotation_shows`.
    #[must_use]
    pub fn annotation_shows_in(&self, object: u64, view: Option<u64>, plan: bool) -> bool {
        let is_section_mark = self
            .section_lines
            .iter()
            .any(|line| line.marks.contains(&object));
        if is_section_mark && !plan {
            return false;
        }
        self.annotation_shows(object, view)
    }
}

impl Document {
    /// Whether a view is a plan (its kind is Top). None, the model itself, is not.
    #[must_use]
    pub fn view_is_plan(&self, view: Option<u64>) -> bool {
        view.is_some_and(|id| self.views().iter().any(|v| v.id == id && v.kind == "Top"))
    }
}

#[cfg(test)]
mod plan_mark_tests {
    use crate::{Document, SavedView};

    fn top_view(doc: &mut Document) -> u64 {
        doc.save_view(SavedView {
            id: 0,
            name: "Plan".to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 5.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: Some(0.02),
            look: None,
            display: None,
        });
        doc.saved_view("Plan").unwrap().id
    }

    #[test]
    fn a_section_mark_shows_in_plan_views_only() {
        let mut doc = Document::default();
        let line = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], 3000.0, "A")
            .unwrap();
        let marks = doc.section_line(line).unwrap().marks.clone();
        assert!(!marks.is_empty());
        let plan = top_view(&mut doc);
        for mark in &marks {
            assert!(
                !doc.state().annotation_shows_in(*mark, None, false),
                "not in the model"
            );
            assert!(doc.state().annotation_shows_in(*mark, Some(plan), true));
            assert!(doc.view_is_plan(Some(plan)));
            assert!(!doc.view_is_plan(None));
        }
    }
}

impl Document {
    /// Gives each copy the view its original belongs to. A copy keeps its original's view
    /// whichever view is active when it is made; an original in the model gives a model copy.
    pub(crate) fn copy_view_links(&mut self, pairs: &[(u64, u64)]) {
        let links: Vec<(u64, u64)> = pairs
            .iter()
            .filter_map(|&(from, to)| {
                self.state
                    .annotation_views
                    .get(&from)
                    .map(|&view| (to, view))
            })
            .collect();
        self.state.annotation_views.extend(links);
    }
}

#[cfg(test)]
mod copy_view_tests {
    use super::*;

    fn annotation(doc: &mut Document) -> u64 {
        let text = crate::annotation::Text {
            content: "Kitchen".to_owned(),
            origin: [1.0, 1.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 2.5,
            font: None,
            align: crate::annotation::TextAlign::Left,
            style: doc.current_annotation_style(),
        };
        doc.add_shape(Shape::Annotation(crate::annotation::Annotation::Text(text)))
    }

    fn view_named(doc: &mut Document, name: &str) -> u64 {
        let view = serde_json::from_value(serde_json::json!({
            "name": name,
            "kind": "Top",
            "target": [0.0, 0.0, 0.0],
            "yaw": 0.0,
            "pitch": 0.0,
            "distance": 5.0,
            "parallel": true,
            "locked": false,
            "scale": 0.02,
        }))
        .unwrap();
        doc.save_view(view);
        doc.saved_view(name).unwrap().id
    }

    #[test]
    fn a_copy_keeps_its_originals_view_from_any_active_view_and_undo_takes_it_back() {
        let mut doc = Document::default();
        let kitchen = view_named(&mut doc, "Kitchen");
        let other = view_named(&mut doc, "Other");
        let text = annotation(&mut doc);
        assert!(doc.set_annotation_view(text, Some(kitchen)));
        doc.set_active_view(Some(other));
        let before = doc.state().clone();
        let copies = doc.copy(&[text], [1000.0, 0.0, 0.0]);
        assert_eq!(copies.len(), 1);
        assert_eq!(doc.view_of_annotation(copies[0]), Some(kitchen));
        doc.record_change(before);
        assert!(doc.undo());
        assert!(doc.state().objects.iter().all(|o| o.id != copies[0]));
        assert_eq!(doc.view_of_annotation(copies[0]), None);
        assert_eq!(doc.view_of_annotation(text), Some(kitchen));
    }
}
