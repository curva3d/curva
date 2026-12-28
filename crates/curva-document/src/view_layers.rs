//! Which layers are on in a saved view (spec `views-and-styles.md` §1.4): each view keeps its own
//! layers on and off, separate from the modelling layers. A layer hidden in a view hides its
//! sublayers there too, and a sublayer cannot be turned on in a view while its parent is off.

use crate::{Document, Layer};

/// Whether a layer is on in a saved view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewLayer {
    /// On in the view.
    On,
    /// Off in the view by its own switch.
    Off,
    /// Off in the view only because a parent layer is off there: it cannot be turned on alone.
    OffWithParent,
}

/// Whether a parent of `layer` is hidden in a view that hides `hidden`. Walks up the tree, and
/// stops after as many steps as there are layers, so a broken parent chain cannot loop.
fn parent_hidden(layers: &[Layer], hidden: &[u64], layer: u64) -> bool {
    let parent_of = |id: u64| layers.iter().find(|l| l.id == id).and_then(|l| l.parent);
    let mut parent = parent_of(layer);
    for _ in 0..layers.len() {
        let Some(id) = parent else {
            return false;
        };
        if hidden.contains(&id) {
            return true;
        }
        parent = parent_of(id);
    }
    false
}

/// The state of `layer` in a view that hides `hidden`.
#[must_use]
pub fn view_layer(layers: &[Layer], hidden: &[u64], layer: u64) -> ViewLayer {
    if hidden.contains(&layer) {
        ViewLayer::Off
    } else if parent_hidden(layers, hidden, layer) {
        ViewLayer::OffWithParent
    } else {
        ViewLayer::On
    }
}

impl Document {
    /// Whether `layer` is on in the view `name`, or `None` if there is no such view.
    #[must_use]
    pub fn layer_in_view(&self, name: &str, layer: u64) -> Option<ViewLayer> {
        let view = self.saved_view(name)?;
        let hidden = view.hidden_layers.clone().unwrap_or_default();
        Some(view_layer(&self.state().layers, &hidden, layer))
    }

    /// Turns `layer` on or off in the view `name`. Turning on a sublayer whose parent is off in
    /// the view is refused and returns `false`, as does a view that does not exist.
    pub fn set_layer_in_view(&mut self, name: &str, layer: u64, on: bool) -> bool {
        let Some(index) = self
            .views
            .iter()
            .position(|view| view.name.eq_ignore_ascii_case(name))
        else {
            return false;
        };
        let mut hidden = self.views[index].hidden_layers.clone().unwrap_or_default();
        if on && parent_hidden(&self.state().layers, &hidden, layer) {
            return false;
        }
        hidden.retain(|id| *id != layer);
        if !on {
            hidden.push(layer);
        }
        hidden.sort_unstable();
        hidden.dedup();
        let before = self.views[index].hidden_layers.clone();
        let after = Some(hidden);
        if before == after {
            return true;
        }
        // One undo step, holding only this view's layers before and after (see `ViewLayers`).
        let change = ViewLayers {
            name: self.views[index].name.clone(),
            before,
            after: after.clone(),
        };
        self.views[index].hidden_layers = after;
        let mut step = self.step(
            self.state().clone(),
            self.styles.clone(),
            self.selection.clone(),
        );
        step.view_layers = Some(change);
        self.undo.push(step);
        self.redo.clear();
        self.trim_undo();
        true
    }

    /// Sets the hidden layers of the view called `name` to `hidden`, if it still exists: what an
    /// undo or a redo of a change to a view's layers does, and nothing when the view is gone.
    pub(crate) fn set_view_layers(&mut self, name: &str, hidden: Option<Vec<u64>>) {
        if let Some(view) = self
            .views
            .iter_mut()
            .find(|view| view.name.eq_ignore_ascii_case(name))
        {
            view.hidden_layers = hidden;
        }
    }
}

/// Puts back a step's view layers when undone (`redo` false, the `before` list) or repeated
/// (`redo` true, the `after` list). A step with no view change does nothing.
pub(crate) fn replay(doc: &mut Document, change: Option<&ViewLayers>, redo: bool) {
    if let Some(change) = change {
        let hidden = if redo {
            change.after.clone()
        } else {
            change.before.clone()
        };
        doc.set_view_layers(&change.name, hidden);
    }
}

/// One change to a view's hidden layers, held by the undo step that made it: the value before
/// and after. Undo sets `before`, redo sets `after`, and nothing else in the history touches views.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ViewLayers {
    pub(crate) name: String,
    pub(crate) before: Option<Vec<u64>>,
    pub(crate) after: Option<Vec<u64>>,
}

#[cfg(test)]
mod tests {
    use super::{ViewLayer, view_layer};
    use crate::{Document, SavedView};

    fn view(doc: &mut Document, name: &str) {
        doc.save_view(SavedView {
            name: name.to_owned(),
            kind: "Perspective".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 1.0,
            axes: None,
            parallel: false,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            shows_above: false,
            level: None,
        });
    }

    #[test]
    fn a_layer_hidden_in_a_view_is_off_there_and_on_elsewhere() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        view(&mut doc, "Plan");
        view(&mut doc, "Sheet");
        assert!(doc.set_layer_in_view("Plan", walls, false));
        assert_eq!(doc.layer_in_view("Plan", walls), Some(ViewLayer::Off));
        assert_eq!(doc.layer_in_view("Sheet", walls), Some(ViewLayer::On));
    }

    #[test]
    fn a_sublayer_hidden_through_its_parent_shows_so_and_cannot_turn_on_alone() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        let brick = doc.add_sublayer(walls, "Brick".to_owned());
        view(&mut doc, "Plan");
        assert!(doc.set_layer_in_view("Plan", walls, false));
        assert_eq!(
            doc.layer_in_view("Plan", brick),
            Some(ViewLayer::OffWithParent)
        );
        assert!(!doc.set_layer_in_view("Plan", brick, true));
        assert!(doc.set_layer_in_view("Plan", walls, true));
        assert_eq!(doc.layer_in_view("Plan", brick), Some(ViewLayer::On));
    }

    #[test]
    fn a_view_that_does_not_exist_is_not_changed() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        assert!(!doc.set_layer_in_view("Nowhere", walls, false));
        assert_eq!(doc.layer_in_view("Nowhere", walls), None);
    }

    #[test]
    fn a_change_to_a_views_layers_is_one_undo_step_and_redo_brings_it_back() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        view(&mut doc, "Plan");
        assert!(doc.set_layer_in_view("Plan", walls, false));
        assert!(doc.undo());
        assert_eq!(doc.layer_in_view("Plan", walls), Some(ViewLayer::On));
        assert!(doc.redo());
        assert_eq!(doc.layer_in_view("Plan", walls), Some(ViewLayer::Off));
    }

    #[test]
    fn undoing_a_wall_move_keeps_a_view_saved_after_it() {
        let mut doc = Document::default();
        let other = doc.add_layer("Other".to_owned());
        let wall = doc.add(curva_kernel::Curve::line([0.0, 0.0, 0.0], [5.0, 0.0, 0.0]).unwrap());
        let before = doc.state().clone();
        doc.move_to_layer(&[wall], other);
        doc.record_change(before);
        view(&mut doc, "Kept");
        assert!(doc.undo());
        assert!(doc.saved_view("Kept").is_some());
    }

    #[test]
    fn undoing_a_view_layer_change_after_the_view_is_deleted_does_nothing_else() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        view(&mut doc, "Plan");
        assert!(doc.set_layer_in_view("Plan", walls, false));
        assert!(doc.delete_view("Plan"));
        assert!(doc.undo());
        assert!(doc.saved_view("Plan").is_none());
    }

    #[test]
    fn a_copied_view_keeps_its_layers_and_changing_the_copy_leaves_the_original_alone() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        view(&mut doc, "Plan");
        assert!(doc.set_layer_in_view("Plan", walls, false));
        let mut copy = doc.saved_view("Plan").unwrap().clone();
        copy.name = "Plan copy".to_owned();
        doc.save_view(copy);
        assert_eq!(doc.layer_in_view("Plan copy", walls), Some(ViewLayer::Off));
        assert!(doc.set_layer_in_view("Plan copy", walls, true));
        assert_eq!(doc.layer_in_view("Plan copy", walls), Some(ViewLayer::On));
        assert_eq!(doc.layer_in_view("Plan", walls), Some(ViewLayer::Off));
    }

    #[test]
    fn an_old_view_with_no_hidden_layers_shows_every_layer() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        view(&mut doc, "Old");
        assert_eq!(view_layer(&doc.state().layers, &[], walls), ViewLayer::On);
    }

    #[test]
    fn deleting_a_layer_takes_it_out_of_the_views() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        let other = doc.add_layer("Other".to_owned());
        view(&mut doc, "Plan");
        assert!(doc.set_layer_in_view("Plan", walls, false));
        assert!(doc.set_layer_in_view("Plan", other, false));
        assert!(doc.delete_layer(walls));
        assert_eq!(
            doc.saved_view("Plan").unwrap().hidden_layers,
            Some(vec![other])
        );
    }
}
