//! How much undo keeps, and how much each undo step is counted to hold (#undo budget).

use crate::{Document, Object, Shape, State};
use curva_kernel::Body;
use serde::{Deserialize, Serialize};

/// How much undo keeps, as Rhino's two Undo options: at least `min_steps`, and older steps are
/// dropped once the steps hold more than `max_bytes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoLimits {
    /// Steps kept whatever they hold.
    pub min_steps: usize,
    /// About how many bytes the steps may hold together beyond that.
    pub max_bytes: usize,
}

impl Default for UndoLimits {
    fn default() -> Self {
        Self {
            min_steps: 10,
            max_bytes: 256 * 1024 * 1024,
        }
    }
}

/// About how many bytes a mesh holds: its points and its faces' corners.
fn mesh_bytes(mesh: &curva_mesh::Mesh) -> usize {
    std::mem::size_of_val(mesh.vertices()) + mesh.faces().map(|f| f.len() * 4 + 16).sum::<usize>()
}

/// About how many bytes `state` holds that `beside` does not share with it: the objects it
/// does not have in common (solids counted only if their faces are not shared too), and the
/// list of objects itself.
pub(crate) fn weigh(state: &State, beside: &State) -> usize {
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
    /// Where the undo history stands, for [`Self::squash_undo`].
    #[must_use]
    pub fn undo_mark(&self) -> usize {
        self.undo_dropped + self.undo.len()
    }

    /// How much undo may keep.
    #[must_use]
    pub fn undo_limits(&self) -> UndoLimits {
        self.undo_limits
    }

    /// Sets how much undo may keep, dropping the oldest steps if it now holds too much.
    pub fn set_undo_limits(&mut self, limits: UndoLimits) {
        self.undo_limits = limits;
        self.trim_undo();
    }

    /// How many steps undo holds, and about how many bytes they hold together.
    #[must_use]
    pub fn undo_held(&self) -> (usize, usize) {
        (self.undo.len(), self.undo.iter().map(|s| s.bytes).sum())
    }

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

    /// Makes everything undoable since `mark` a single undo step back to `before`, so that a
    /// group of commands can be undone as one. Does nothing if the model did not change.
    pub fn squash_undo(&mut self, mark: usize, before: State) {
        self.touch();
        let mark = mark.saturating_sub(self.undo_dropped);
        // A step keeps the styles and views its change replaced, when it replaced any: walking back
        // from now through the group finds what they were at its start.
        let (styles, views, selection, name) = match self.undo.get(mark) {
            Some(first) => {
                let group = &self.undo[mark..];
                let styles = group.iter().rev().fold(self.styles.clone(), |now, step| {
                    step.styles.clone().unwrap_or(now)
                });
                let views = group.iter().rev().fold(self.views.clone(), |now, step| {
                    step.views.clone().unwrap_or(now)
                });
                (styles, views, first.selection.clone(), first.name.clone())
            }
            None => (
                self.styles.clone(),
                self.views.clone(),
                self.selection.clone(),
                String::new(),
            ),
        };
        if self.state == before && self.styles == styles && self.views == views {
            self.undo.truncate(mark);
            return;
        }
        self.undo.truncate(mark);
        let styles = self.kept_styles(styles);
        let views = self.kept_views(views);
        let mut step = self.step(before, styles, views, selection);
        step.name = name;
        self.undo.push(step);
        self.trim_undo();
    }
}
