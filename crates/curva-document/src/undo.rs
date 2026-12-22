//! Undo and redo: the steps a change leaves behind, how much they hold, and taking them back.

use crate::view_folders::ViewChangeError;
use crate::{Document, Object, SavedView, Shape, State};
use curva_kernel::{Body, Point};
use std::collections::BTreeSet;

/// One undo or redo step: the state to go back to, the selection with it, and about how many
/// bytes it holds that the state next to it does not share. A pan of a linked detail also carries
/// the camera it changed, so that undo puts it back without touching the rest of the views.
#[derive(Debug)]
pub(crate) struct Step {
    pub(crate) state: State,
    pub(crate) selection: BTreeSet<u64>,
    pub(crate) bytes: usize,
    view: Option<ViewCameraChange>,
}

/// The camera of a saved view: what a pan or a turn changes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Camera {
    target: Point,
    yaw: f64,
    pitch: f64,
    distance: f64,
    axes: Option<[Point; 3]>,
    parallel: bool,
    lens: Option<f64>,
}

impl Camera {
    fn of(view: &SavedView) -> Self {
        Self {
            target: view.target,
            yaw: view.yaw,
            pitch: view.pitch,
            distance: view.distance,
            axes: view.axes,
            parallel: view.parallel,
            lens: view.lens,
        }
    }

    fn put(&self, view: &mut SavedView) {
        view.target = self.target;
        view.yaw = self.yaw;
        view.pitch = self.pitch;
        view.distance = self.distance;
        view.axes = self.axes;
        view.parallel = self.parallel;
        view.lens = self.lens;
    }
}

/// The camera a pan changed on one saved view, from before to after.
#[derive(Clone, Debug)]
pub(crate) struct ViewCameraChange {
    view: u64,
    before: Camera,
    after: Camera,
}

/// About how many bytes a mesh holds: its points and its faces' corners.
fn mesh_bytes(mesh: &curva_mesh::Mesh) -> usize {
    std::mem::size_of_val(mesh.vertices()) + mesh.faces().map(|f| f.len() * 4 + 16).sum::<usize>()
}

/// About how many bytes `state` holds that `beside` does not share with it: the objects it
/// does not have in common (solids counted only if their faces are not shared too), and the
/// list of objects itself.
fn weigh(state: &State, beside: &State) -> usize {
    let objects: std::collections::HashSet<*const Object> =
        beside.objects.iter().map(std::sync::Arc::as_ptr).collect();
    let faces: std::collections::HashSet<usize> = beside
        .objects
        .iter()
        .filter_map(|o| o.shape.body().map(Body::faces_key))
        .collect();
    let object_bytes = |o: &Object| {
        std::mem::size_of::<Object>()
            + o.name.len()
            + o.user_text
                .iter()
                .map(|(k, v)| k.len() + v.len())
                .sum::<usize>()
            + match &o.shape {
                Shape::Curve(curve) => curve.heap_bytes(),
                Shape::Body(body) if !faces.contains(&body.faces_key()) => body.held_bytes(),
                Shape::Mesh(mesh) => mesh_bytes(mesh),
                Shape::SubD(subd) => mesh_bytes(subd.cage()),
                Shape::Opo(opo) => (opo.inputs.values())
                    .map(|points| std::mem::size_of_val(points.as_slice()))
                    .sum(),
                Shape::Body(_) | Shape::Instance(_) | Shape::Annotation(_) => 0,
            }
    };
    let own: usize = state
        .objects
        .iter()
        .filter(|o| !objects.contains(&std::sync::Arc::as_ptr(o)))
        .map(|o| object_bytes(o))
        .sum();
    let blocks: usize = state
        .blocks
        .iter()
        .flat_map(|b| &b.objects)
        .map(object_bytes)
        .sum();
    own + blocks + state.objects.len() * std::mem::size_of::<std::sync::Arc<Object>>()
}

impl Document {
    /// Drops the oldest undo steps while there are more than the least kept and they hold more
    /// than allowed.
    pub(crate) fn trim_undo(&mut self) {
        let mut held: usize = self.undo.iter().map(|s| s.bytes).sum();
        let mut drop = 0;
        while self.undo.len() - drop > self.undo_limits.min_steps
            && held > self.undo_limits.max_bytes
        {
            held -= self.undo[drop].bytes;
            drop += 1;
        }
        self.undo.drain(..drop);
        self.undo_dropped += drop;
    }

    /// `before` as an undo step, weighed against the state now.
    pub(crate) fn step(&self, before: State, selection: BTreeSet<u64>) -> Step {
        Step {
            bytes: weigh(&before, &self.state),
            state: before,
            selection,
            view: None,
        }
    }

    /// Makes everything undoable since `mark` a single undo step back to `before`, so that a
    /// group of commands can be undone as one. Does nothing if the model did not change.
    pub fn squash_undo(&mut self, mark: usize, before: State) {
        let mark = mark.saturating_sub(self.undo_dropped);
        if self.state == before {
            self.undo.truncate(mark);
            return;
        }
        let selection = self
            .undo
            .get(mark)
            .map_or_else(|| self.selection.clone(), |step| step.selection.clone());
        self.undo.truncate(mark);
        let step = self.step(before, selection);
        self.undo.push(step);
        self.trim_undo();
    }

    /// Puts the camera of the view `view` to `to`, if it still has the camera `from`: a view
    /// changed since then keeps what it has. Returns false when it did not change.
    fn move_camera(&mut self, view: u64, from: &Camera, to: &Camera) -> bool {
        match self.views.iter_mut().find(|v| v.id == view) {
            Some(held) if Camera::of(held) == *from => {
                to.put(held);
                true
            }
            _ => false,
        }
    }

    /// Pans or turns the view a linked detail shows (see `change_linked_view`) as one undo step:
    /// undo puts the view's camera back, and the views saved since are left as they are.
    pub fn pan_linked_view(
        &mut self,
        frame: u64,
        change: impl FnOnce(&mut SavedView),
    ) -> Result<usize, ViewChangeError> {
        let id = *self
            .state
            .detail_views
            .get(&frame)
            .ok_or(ViewChangeError::NotLinked)?;
        let before = Camera::of(self.view_by_id(id).ok_or(ViewChangeError::MissingView)?);
        let followers = self.change_linked_view(frame, change)?;
        let after = Camera::of(self.view_by_id(id).ok_or(ViewChangeError::MissingView)?);
        if before != after {
            let mut step = self.step(self.state.clone(), self.selection.clone());
            step.view = Some(ViewCameraChange {
                view: id,
                before,
                after,
            });
            self.undo.push(step);
            self.redo.clear();
            self.trim_undo();
        }
        Ok(followers)
    }

    /// Steps back one change. Returns false when there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        let Some(Step {
            state,
            selection,
            view,
            ..
        }) = self.undo.pop()
        else {
            return false;
        };
        let now = std::mem::replace(&mut self.state, state);
        let selection = std::mem::replace(&mut self.selection, selection);
        if let Some(change) = &view {
            self.move_camera(change.view, &change.after, &change.before);
        }
        let mut step = self.step(now, selection);
        step.view = view;
        self.redo.push(step);
        self.drop_missing_selection();
        true
    }

    /// Repeats one undone change. Returns false when there is nothing to redo.
    pub fn redo(&mut self) -> bool {
        let Some(Step {
            state,
            selection,
            view,
            ..
        }) = self.redo.pop()
        else {
            return false;
        };
        let now = std::mem::replace(&mut self.state, state);
        let selection = std::mem::replace(&mut self.selection, selection);
        if let Some(change) = &view {
            self.move_camera(change.view, &change.before, &change.after);
        }
        let mut step = self.step(now, selection);
        step.view = view;
        self.undo.push(step);
        self.trim_undo();
        self.drop_missing_selection();
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::layouts::{Detail, paper_size};
    use crate::{Document, SavedView};

    fn view(name: &str) -> SavedView {
        SavedView {
            id: 0,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0, 0.0, 0.0],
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
            scale: None,
        }
    }

    fn detail(frame: u64) -> Detail {
        Detail {
            frame,
            projection: "Top".to_owned(),
            target: [0.0, 0.0, 0.0],
            distance: 5.0,
            scale: Some(0.02),
            display: "Shaded".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        }
    }

    #[test]
    fn a_pan_of_a_linked_detail_is_one_undo_step_and_keeps_a_later_view() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.add_detail(sheet, detail(40));
        doc.save_view(view("Plan"));
        let plan = doc.saved_view("Plan").unwrap().id;
        assert!(doc.link_detail_to_view(40, Some(plan)));
        assert_eq!(
            doc.pan_linked_view(40, |v| v.target = [5.0, 0.0, 0.0]),
            Ok(0)
        );
        doc.save_view(view("Later"));
        assert!(doc.undo());
        assert_eq!(doc.saved_view("Plan").unwrap().target, [0.0, 0.0, 0.0]);
        assert!(doc.saved_view("Later").is_some());
        assert!(doc.redo());
        assert_eq!(doc.saved_view("Plan").unwrap().target, [5.0, 0.0, 0.0]);
    }

    #[test]
    fn undo_leaves_a_view_alone_that_changed_since_the_pan() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.add_detail(sheet, detail(40));
        doc.save_view(view("Plan"));
        let plan = doc.saved_view("Plan").unwrap().id;
        assert!(doc.link_detail_to_view(40, Some(plan)));
        assert!(
            doc.pan_linked_view(40, |v| v.target = [5.0, 0.0, 0.0])
                .is_ok()
        );
        let mut moved = doc.saved_view("Plan").unwrap().clone();
        moved.target = [9.0, 0.0, 0.0];
        doc.save_view(moved);
        assert!(doc.undo());
        assert_eq!(doc.saved_view("Plan").unwrap().target, [9.0, 0.0, 0.0]);
    }
}
