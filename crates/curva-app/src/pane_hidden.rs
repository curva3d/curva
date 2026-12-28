//! The objects one pane hides by its own layers (spec `sublayers.md`, "In this view"). A pane that
//! shows a saved view hides the layers that view hides, and only in that pane: the other panes
//! draw the same objects. The list is handed to the graphics card as a selection-table bit
//! (`Drawing::hidden`), so nothing is redrawn or re-sent when no pane hides a layer.

use std::sync::Arc;

use curva_document::{Object, annotation_shows_in};
use curva_viewport::{hidden_layer_ids, is_hidden_on};

use crate::Curva;

impl Curva {
    /// The objects `pane` hides by its own layers, sorted by id. Empty, and shared at no cost, when
    /// the pane hides no layer. The same list is kept while it stays the same, so the table is
    /// written only when it changes.
    pub(crate) fn pane_hidden_objects(&mut self, pane: usize) -> Arc<Vec<u64>> {
        let objects = self.hidden_object_ids(pane);
        // Kept as it is when unchanged, so an empty list stays the pane's shared empty one.
        let cached = &mut self.panes[pane].hidden;
        if **cached != objects {
            *cached = Arc::new(objects);
        }
        Arc::clone(cached)
    }

    /// The ids of the objects `pane` hides, sorted: those on the layers of the saved view it shows,
    /// and the annotation drawn in another view (`hidden_objects`). The saved view is found by its
    /// name, the one place a pane names its view; a pane showing no saved view (or one that no
    /// longer exists) shows the plain model, so annotation drawn in any view is hidden in it.
    fn hidden_object_ids(&self, pane: usize) -> Vec<u64> {
        let shown = self.panes[pane]
            .named
            .as_deref()
            .and_then(|name| self.doc.saved_view(name));
        let shown_id = shown.map(|view| view.id);
        let layers = shown
            .and_then(|view| view.hidden_layers.as_deref())
            .unwrap_or(&[]);
        let state = self.doc.state();
        let ids = hidden_layer_ids(&state.layers, layers);
        hidden_objects(&state.objects, &ids, shown_id)
    }
}

/// The ids, sorted, of the objects a pane hides: those whose layer is in `hidden_layers` (the
/// sorted ids from `hidden_layer_ids`), and annotation drawn in a view other than `shown` (the id
/// of the saved view the pane shows, `None` for the plain model). Annotation not drawn in a view
/// and model objects are shown everywhere, as `annotation_shows_in` decides.
pub(crate) fn hidden_objects(
    objects: &[Arc<Object>],
    hidden_layers: &[u64],
    shown: Option<u64>,
) -> Vec<u64> {
    let mut ids: Vec<u64> = objects
        .iter()
        .filter(|object| {
            is_hidden_on(object.layer, hidden_layers) || !annotation_shows_in(object.view, shown)
        })
        .map(|object| object.id)
        .collect();
    ids.sort_unstable();
    ids
}

/// `ids` without the objects `hidden` lists, which is sorted, as a pane's list is. Every pick a
/// pane makes goes through this, so a hidden object cannot be picked in that pane.
pub(crate) fn without_hidden(ids: Vec<u64>, hidden: &[u64]) -> Vec<u64> {
    if hidden.is_empty() {
        return ids;
    }
    ids.into_iter()
        .filter(|id| hidden.binary_search(id).is_err())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{hidden_objects, without_hidden};
    use curva_document::annotation::{Annotation, Text, TextAlign};
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;

    fn note() -> Annotation {
        Annotation::Text(Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: "note".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 250.0,
            font: None,
            align: TextAlign::default(),
            style: 0,
        })
    }

    /// A note drawn in view 7 (tagged as the drawing command tags it), a note drawn with no view,
    /// and a model line: the first is seen only in view 7, the others everywhere.
    fn annotated() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let first = doc.next_object_id();
        let drawn = doc.add_annotation(note());
        doc.tag_annotations_since(first, Some(7));
        let plain = doc.add_annotation(note());
        let line = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap(),
        ));
        (doc, drawn, plain, line)
    }

    #[test]
    fn a_note_drawn_in_a_view_is_hidden_in_other_views_and_the_plain_model() {
        let (doc, drawn, _, _) = annotated();
        let objects = &doc.state().objects;
        assert_eq!(hidden_objects(objects, &[], Some(8)), vec![drawn]);
        assert_eq!(hidden_objects(objects, &[], None), vec![drawn]);
    }

    #[test]
    fn a_note_drawn_in_a_view_shows_in_that_view() {
        let (doc, _, _, _) = annotated();
        assert!(hidden_objects(&doc.state().objects, &[], Some(7)).is_empty());
    }

    #[test]
    fn an_untagged_note_and_a_model_object_show_everywhere() {
        let (doc, _, plain, line) = annotated();
        for shown in [None, Some(7), Some(8)] {
            let hidden = hidden_objects(&doc.state().objects, &[], shown);
            assert!(!hidden.contains(&plain));
            assert!(!hidden.contains(&line));
        }
    }

    #[test]
    fn a_hidden_object_is_taken_out_and_the_rest_stay() {
        assert_eq!(without_hidden(vec![3, 5, 9], &[5]), vec![3, 9]);
    }

    #[test]
    fn nothing_hidden_changes_nothing() {
        assert_eq!(without_hidden(vec![3, 5, 9], &[]), vec![3, 5, 9]);
    }

    #[test]
    fn a_hidden_object_not_picked_stays_out_and_an_unknown_one_is_harmless() {
        assert_eq!(without_hidden(vec![3], &[5, 8]), vec![3]);
    }
}
