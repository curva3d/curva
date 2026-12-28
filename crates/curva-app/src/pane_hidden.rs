//! The objects one pane hides by its own layers (spec `sublayers.md`, "In this view"). A pane that
//! shows a saved view hides the layers that view hides, and only in that pane: the other panes
//! draw the same objects. The list is handed to the graphics card as a selection-table bit
//! (`Drawing::hidden`), so nothing is redrawn or re-sent when no pane hides a layer.

use std::sync::Arc;

use curva_document::{Object, annotation_shows_in};
use curva_viewport::{hidden_layer_ids, is_hidden_on};

use crate::Curva;

impl Curva {
    /// The objects `pane` hides, sorted by id. Empty, and shared at no cost, when the pane hides
    /// nothing. The list is rebuilt only when the document's revision or the pane's view changed
    /// (`hidden_is_current`); otherwise the list kept by the pane is handed out again, so the
    /// table is written only when the list changes.
    pub(crate) fn pane_hidden_objects(&mut self, pane: usize) -> Arc<Vec<u64>> {
        let revision = self.doc.revision();
        let held = &self.panes[pane];
        if hidden_is_current(held.hidden_key.as_ref(), revision, held.named.as_deref()) {
            return Arc::clone(&held.hidden);
        }
        let named = self.panes[pane].named.clone();
        let objects = self.hidden_object_ids(pane);
        let held = &mut self.panes[pane];
        held.hidden_key = Some((revision, named));
        // Kept as it is when unchanged, so an empty list stays the pane's shared empty one.
        if *held.hidden != objects {
            held.hidden = Arc::new(objects);
        }
        Arc::clone(&held.hidden)
    }

    /// What a pick takes in a pane that hides `hidden`: the visible objects found, with their
    /// groups, and no hidden object, even one that belongs to a group that was picked.
    pub(crate) fn visible_picks_with_groups(&self, ids: Vec<u64>, hidden: &[u64]) -> Vec<u64> {
        let visible = self.filtered_picks(ids, hidden);
        without_hidden(self.picked_with_groups(&visible), hidden)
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

/// The ids, sorted, that every list in `lists` hides (each list sorted): the objects no open pane
/// shows. Empty when there is no open pane.
pub(crate) fn hidden_in_every_pane(lists: &[&[u64]]) -> Vec<u64> {
    let Some((first, rest)) = lists.split_first() else {
        return Vec::new();
    };
    first
        .iter()
        .copied()
        .filter(|id| rest.iter().all(|list| list.binary_search(id).is_ok()))
        .collect()
}

impl Curva {
    /// Tells the document which objects no open pane shows (`open`, the panes drawn this frame),
    /// and clears from the selection those, so that a view change does not leave a hidden object
    /// selected. An object any open pane shows stays selected.
    pub(crate) fn sync_unshown_selection(&mut self, open: &[usize]) {
        let lists: Vec<Arc<Vec<u64>>> = open
            .iter()
            .map(|&pane| Arc::clone(&self.panes[pane].hidden))
            .collect();
        let refs: Vec<&[u64]> = lists.iter().map(|list| list.as_slice()).collect();
        let unshown: std::collections::BTreeSet<u64> =
            hidden_in_every_pane(&refs).into_iter().collect();
        if *self.doc.unshown() != unshown {
            self.doc.set_unshown(unshown.clone());
        }
        let selection = self.doc.selection();
        let kept = selection_shown(&selection, &unshown);
        if kept.len() != selection.len() {
            self.doc.select(&kept);
        }
    }
}

/// `selection` without the objects in `unshown`, in its order.
pub(crate) fn selection_shown(
    selection: &[u64],
    unshown: &std::collections::BTreeSet<u64>,
) -> Vec<u64> {
    selection
        .iter()
        .copied()
        .filter(|id| !unshown.contains(id))
        .collect()
}

/// Whether the list a pane holds was built for the current document revision and the view it now
/// shows: `held` is the revision and view name it was built with, `None` when never built.
pub(crate) fn hidden_is_current(
    held: Option<&(u64, Option<String>)>,
    revision: u64,
    named: Option<&str>,
) -> bool {
    held.is_some_and(|(built, name)| *built == revision && name.as_deref() == named)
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
    use super::{hidden_in_every_pane, hidden_is_current, hidden_objects, without_hidden};

    #[test]
    fn a_selected_object_no_open_pane_shows_leaves_the_selection() {
        let unshown: std::collections::BTreeSet<u64> = [5].into_iter().collect();
        assert_eq!(super::selection_shown(&[5, 7], &unshown), vec![7]);
        assert_eq!(super::selection_shown(&[7], &unshown), vec![7]);
        assert!(super::selection_shown(&[5], &unshown).is_empty());
    }

    #[test]
    fn only_what_every_open_pane_hides_is_unshown() {
        let plan: &[u64] = &[3, 5, 9];
        let model: &[u64] = &[5, 7];
        assert_eq!(hidden_in_every_pane(&[plan, model]), vec![5]);
        assert_eq!(hidden_in_every_pane(&[plan]), vec![3, 5, 9]);
        assert!(hidden_in_every_pane(&[]).is_empty());
    }

    #[test]
    fn a_list_is_rebuilt_when_never_built_or_when_the_revision_or_the_view_changed() {
        let held = (5, Some("Plan".to_owned()));
        assert!(!hidden_is_current(None, 5, Some("Plan")));
        assert!(hidden_is_current(Some(&held), 5, Some("Plan")));
        assert!(!hidden_is_current(Some(&held), 6, Some("Plan")));
        assert!(!hidden_is_current(Some(&held), 5, Some("Section")));
        assert!(!hidden_is_current(Some(&held), 5, None));
        let plain = (5, None);
        assert!(hidden_is_current(Some(&plain), 5, None));
    }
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

    /// What a typed box, Select Visible or a boundary takes in a view that hides the note: the
    /// note is taken out of what they found, and the rest stays, as `visible_picks_with_groups`
    /// does after the groups are added.
    #[test]
    fn a_note_of_another_view_is_not_taken_by_a_box_in_the_plain_model() {
        let (doc, drawn, plain, line) = annotated();
        let hidden = hidden_objects(&doc.state().objects, &[], None);
        assert_eq!(
            without_hidden(vec![drawn, plain, line], &hidden),
            vec![plain, line]
        );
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
