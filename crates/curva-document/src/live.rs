//! Live booleans (spec `docs/specs/live-booleans.md`): a boolean's result keeps its input solids,
//! hidden, and is remade when they change.

use crate::{Document, Shape};
use serde::{Deserialize, Serialize};

/// Which boolean a live result is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiveHow {
    /// Every input joined.
    Union,
    /// The first inputs with the second ones cut away.
    Difference,
    /// Only what is inside both groups.
    Intersection,
}

/// How long a remake may take on the spot before it runs in the background.
pub(crate) const REMAKE_WAIT: std::time::Duration = std::time::Duration::from_millis(100);

/// A remake running on its own thread, for the inputs as they were when it began.
#[derive(Debug)]
pub(crate) struct PendingRemake {
    result: u64,
    inputs_print: u64,
    /// A mutex keeps the document shareable between threads; the receiver is only read here.
    receiver: std::sync::Mutex<std::sync::mpsc::Receiver<Option<curva_kernel::Body>>>,
    /// The undo mark when the remake began: if it is still the latest, nothing was edited since.
    mark: usize,
}

/// How long a save waits for the remakes still running before it writes the last good shapes.
pub(crate) const SAVE_REMAKE_WAIT: std::time::Duration = std::time::Duration::from_secs(1);

/// How a live boolean's result is made, and what it was made from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiveBoolean {
    /// The operation.
    pub how: LiveHow,
    /// The first group of inputs (all of them for a union).
    pub first: Vec<u64>,
    /// The second group (cut away, or intersected with).
    pub second: Vec<u64>,
    /// A fingerprint of the inputs when the result was last made.
    pub inputs_print: u64,
    /// A fingerprint of the result as last made, to tell when it was edited.
    pub result_print: u64,
    /// Whether the inputs can no longer be combined, so the result is the last good one.
    #[serde(default)]
    pub stale: bool,
}

fn print_of(shapes: &[&Shape]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for shape in shapes {
        let text = match shape {
            Shape::Curve(c) => serde_json::to_string(c),
            Shape::Body(b) => serde_json::to_string(b),
            Shape::Instance(i) => serde_json::to_string(i),
            Shape::Annotation(a) => serde_json::to_string(a),
            Shape::Mesh(m) => serde_json::to_string(m),
            Shape::SubD(s) => serde_json::to_string(s),
            Shape::Opo(o) => serde_json::to_string(o),
        };
        text.unwrap_or_default().hash(&mut hasher);
    }
    hasher.finish()
}

impl Document {
    fn shape_of(&self, id: u64) -> Option<&Shape> {
        self.state
            .objects
            .iter()
            .find(|o| o.id == id)
            .map(|o| &o.shape)
    }

    fn inputs_print(&self, live: &LiveBoolean) -> Option<u64> {
        let shapes: Option<Vec<&Shape>> = live
            .first
            .iter()
            .chain(&live.second)
            .map(|id| self.shape_of(*id))
            .collect();
        shapes.map(|s| print_of(&s))
    }

    /// Makes `result` a live boolean of `first` and `second`: the inputs are hidden and kept
    /// with it.
    pub fn make_live(&mut self, result: u64, how: LiveHow, first: Vec<u64>, second: Vec<u64>) {
        for object in &mut self.state.objects {
            if first.contains(&object.id) || second.contains(&object.id) {
                let object = std::sync::Arc::make_mut(object);
                object.hidden = true;
                object.input_of = Some(result);
            }
        }
        self.selection
            .retain(|id| !first.contains(id) && !second.contains(id));
        let mut live = LiveBoolean {
            how,
            first,
            second,
            inputs_print: 0,
            result_print: 0,
            stale: false,
        };
        live.inputs_print = self.inputs_print(&live).unwrap_or(0);
        live.result_print = self.shape_of(result).map_or(0, |s| print_of(&[s]));
        if let Some(object) = self.state.object_mut(result) {
            std::sync::Arc::make_mut(object).live = Some(live);
        }
    }

    /// The inputs of a live boolean.
    #[must_use]
    pub fn inputs_of(&self, result: u64) -> Vec<u64> {
        self.state
            .objects
            .iter()
            .filter(|o| o.input_of == Some(result))
            .map(|o| o.id)
            .collect()
    }

    /// The objects with the inputs of any live booleans among them added, to move them
    /// together.
    #[must_use]
    pub fn with_live_inputs(&self, ids: &[u64]) -> Vec<u64> {
        let mut out = ids.to_vec();
        for object in &self.state.objects {
            if object.input_of.is_some_and(|r| ids.contains(&r)) && !out.contains(&object.id) {
                out.push(object.id);
            }
        }
        out
    }

    /// Shows a live boolean's inputs to edit them, or hides them again; returns whether they are
    /// now shown.
    pub fn toggle_inputs(&mut self, result: u64) -> bool {
        let inputs = self.inputs_of(result);
        let show = self
            .state
            .objects
            .iter()
            .filter(|o| inputs.contains(&o.id))
            .any(|o| o.hidden);
        for object in &mut self.state.objects {
            if inputs.contains(&object.id) {
                std::sync::Arc::make_mut(object).hidden = !show;
            }
        }
        if !show {
            self.selection.retain(|id| !inputs.contains(id));
        }
        show
    }

    /// Drops a live boolean's inputs and link, leaving a plain solid.
    pub fn break_live(&mut self, result: u64) {
        let inputs = self.inputs_of(result);
        self.remove_all(&inputs);
        if let Some(object) = self.state.object_mut(result) {
            std::sync::Arc::make_mut(object).live = None;
        }
    }

    /// Remakes every live boolean whose inputs changed. A result edited by itself, or whose
    /// inputs are gone, becomes a plain solid; inputs whose result is gone go too.
    pub(crate) fn refresh_live(&mut self) {
        // Inputs left without their result.
        let orphans: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|o| {
                o.input_of.is_some_and(|r| {
                    !self
                        .state
                        .objects
                        .iter()
                        .any(|x| x.id == r && x.live.is_some())
                })
            })
            .map(|o| o.id)
            .collect();
        if !orphans.is_empty() {
            self.remove(&orphans);
        }
        let results: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|o| o.live.is_some())
            .map(|o| o.id)
            .collect();
        for result in results {
            let Some(live) = self
                .state
                .objects
                .iter()
                .find(|o| o.id == result)
                .and_then(|o| o.live.clone())
            else {
                continue;
            };
            let Some(inputs_now) = self.inputs_print(&live) else {
                self.break_live(result);
                continue;
            };
            let result_now = self.shape_of(result).map_or(0, |s| print_of(&[s]));
            if inputs_now == live.inputs_print {
                if result_now != live.result_print {
                    // The result was edited by itself: History is broken, as in Rhino.
                    self.break_live(result);
                }
                continue;
            }
            let bodies = |ids: &[u64]| -> Option<Vec<curva_kernel::Body>> {
                ids.iter()
                    .map(|id| self.shape_of(*id).and_then(|s| s.body().cloned()))
                    .collect()
            };
            let (Some(first), Some(second)) = (bodies(&live.first), bodies(&live.second)) else {
                self.break_live(result);
                continue;
            };
            if self
                .pending_remakes
                .iter()
                .any(|p| p.result == result && p.inputs_print == inputs_now)
            {
                // Already being remade for these inputs; the page keeps the last good shape.
                continue;
            }
            self.pending_remakes.retain(|p| p.result != result);
            match self.remake_in_time(live.how, first, second) {
                Ok(remade) => self.apply_remake(result, inputs_now, remade),
                Err(receiver) => self.pending_remakes.push(PendingRemake {
                    result,
                    inputs_print: inputs_now,
                    receiver,
                    mark: self.undo_mark(),
                }),
            }
        }
    }

    /// Remakes a result. A remake that finishes within [`REMAKE_WAIT`] is given back at once
    /// (`Ok`); a slower one runs on its own thread and is handed back as the receiver (`Err`), to
    /// be applied by [`Self::finish_remakes`] while the last good shape stays on screen.
    fn remake_in_time(
        &self,
        how: LiveHow,
        first: Vec<curva_kernel::Body>,
        second: Vec<curva_kernel::Body>,
    ) -> Result<
        Option<curva_kernel::Body>,
        std::sync::Mutex<std::sync::mpsc::Receiver<Option<curva_kernel::Body>>>,
    > {
        let (sender, receiver) = std::sync::mpsc::channel();
        #[cfg(test)]
        let gate = self.remake_gate.clone();
        std::thread::spawn(move || {
            #[cfg(test)]
            if let Some(gate) = gate {
                // A test holds the remake here until it sends a token.
                let _ = gate.lock().map(|rx| rx.recv());
            }
            // If the document has gone, nobody waits for the remake, so it is dropped.
            let _ = sender.send(combine(how, &first, &second));
        });
        let wait = self.remake_wait.unwrap_or(REMAKE_WAIT);
        match receiver.recv_timeout(wait) {
            Ok(remade) => Ok(remade),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(std::sync::Mutex::new(receiver)),
            // The remake thread stopped without an answer: that is a failed remake.
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Ok(None),
        }
    }

    /// Puts a finished remake into its result, or marks the result stale when it failed. A failure
    /// that is new is reported once, through [`Self::take_remake_failures`].
    fn apply_remake(&mut self, result: u64, inputs_now: u64, remade: Option<curva_kernel::Body>) {
        let Some(object) = self.state.object_mut(result) else {
            return;
        };
        let was_stale = object.live.as_ref().is_some_and(|l| l.stale);
        match remade {
            Some(body) => {
                std::sync::Arc::make_mut(object).shape = Shape::Body(body);
                let print = print_of(&[&object.shape]);
                if let Some(l) = std::sync::Arc::make_mut(object).live.as_mut() {
                    l.inputs_print = inputs_now;
                    l.result_print = print;
                    l.stale = false;
                }
            }
            None => {
                if let Some(l) = std::sync::Arc::make_mut(object).live.as_mut() {
                    l.inputs_print = inputs_now;
                    l.stale = true;
                }
                if !was_stale {
                    self.remake_failed.push(result);
                }
            }
        }
    }

    /// Whether a remake is still running in the background.
    #[must_use]
    pub fn has_pending_remakes(&self) -> bool {
        !self.pending_remakes.is_empty()
    }

    /// Applies the background remakes that have finished. With `wait`, it waits for the rest first.
    pub fn finish_remakes(&mut self, wait: bool) {
        if wait {
            self.finish_with(None, |receiver| Some(receiver.recv().ok().flatten()));
        } else {
            self.finish_with(None, |receiver| match receiver.try_recv() {
                Ok(remade) => Some(remade),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
            });
        }
    }

    /// Applies, waiting for them if need be, the background remakes of the results in `ids` and
    /// of results that use one of `ids` as an input. Other remakes keep running in the background,
    /// so an interaction waits only for what it touches.
    pub fn finish_remakes_touching(&mut self, ids: &[u64]) {
        let pending: Vec<(u64, Vec<u64>)> = self
            .pending_remakes
            .iter()
            .map(|p| {
                let inputs = self
                    .state
                    .object(p.result)
                    .and_then(|o| o.live.as_ref())
                    .map(|l| l.first.iter().chain(&l.second).copied().collect())
                    .unwrap_or_default();
                (p.result, inputs)
            })
            .collect();
        let touched = dependents(ids, &pending);
        if !touched.is_empty() {
            self.finish_with(Some(&touched), |receiver| {
                Some(receiver.recv().ok().flatten())
            });
        }
    }

    /// Waits at most [`SAVE_REMAKE_WAIT`] for the remakes still running, applies those that
    /// finish, and marks the rest out of date so their last good shapes are what gets written.
    pub fn finish_remakes_for_save(&mut self) {
        let deadline = std::time::Instant::now() + SAVE_REMAKE_WAIT;
        self.finish_with(None, |receiver| {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match receiver.recv_timeout(left) {
                Ok(remade) => Some(remade),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Some(None),
            }
        });
        let running: Vec<u64> = self.pending_remakes.iter().map(|p| p.result).collect();
        for id in running {
            if let Some(l) = self
                .state
                .object_mut(id)
                .and_then(|o| std::sync::Arc::make_mut(o).live.as_mut())
            {
                l.stale = true;
            }
        }
    }

    /// Settles each background remake that `settle` reports finished. A remake whose inputs have
    /// changed since it began is dropped; the next refresh starts one for the current inputs.
    fn finish_with(
        &mut self,
        only: Option<&[u64]>,
        mut settle: impl FnMut(
            &std::sync::mpsc::Receiver<Option<curva_kernel::Body>>,
        ) -> Option<Option<curva_kernel::Body>>,
    ) {
        let pending = std::mem::take(&mut self.pending_remakes);
        for remake in pending {
            let PendingRemake {
                result,
                inputs_print,
                receiver,
                mark,
            } = remake;
            if only.is_some_and(|ids| !ids.contains(&result)) {
                // Not one of the remakes asked for: it keeps running in the background.
                self.pending_remakes.push(PendingRemake {
                    result,
                    inputs_print,
                    receiver,
                    mark,
                });
                continue;
            }
            let receiver = match receiver.into_inner() {
                Ok(receiver) => receiver,
                Err(poisoned) => poisoned.into_inner(),
            };
            let Some(remade) = settle(&receiver) else {
                self.pending_remakes.push(PendingRemake {
                    result,
                    inputs_print,
                    receiver: std::sync::Mutex::new(receiver),
                    mark,
                });
                continue;
            };
            let current = self
                .state
                .objects
                .iter()
                .find(|o| o.id == result)
                .and_then(|o| o.live.clone())
                .and_then(|live| self.inputs_print(&live));
            if current == Some(inputs_print) {
                self.apply_remake(result, inputs_print, remade);
            }
        }
    }

    /// Escape during a remake: when the remake began after the latest edit, that edit is undone,
    /// so the inputs and the result match again (`Some(true)`). Otherwise the remake is dropped
    /// and its result is marked out of date (`Some(false)`). `None` when no remake is running.
    pub fn escape_remakes(&mut self) -> Option<bool> {
        if self.pending_remakes.is_empty() {
            return None;
        }
        let latest = self.undo_mark();
        // The newest move's remake still runs: that move is taken back, and only the remakes that
        // belong to it are dropped and marked out of date. Remakes from earlier moves keep running,
        // so each further Escape takes back one more pending step in the same way.
        if self.pending_remakes.iter().any(|p| p.mark == latest) {
            self.pending_remakes.retain(|p| p.mark != latest);
            self.undo();
            // The undone move's remake never reached the result, so its stored inputs still match
            // the restored ones: nothing is out of date.
            self.refresh_history();
            return Some(true);
        }
        let running: Vec<u64> = self.pending_remakes.iter().map(|p| p.result).collect();
        self.pending_remakes.clear();
        self.mark_out_of_date(&running);
        Some(false)
    }

    /// Marks the results of dropped remakes as out of date.
    fn mark_out_of_date(&mut self, ids: &[u64]) {
        for &id in ids {
            if let Some(l) = self
                .state
                .object_mut(id)
                .and_then(|o| std::sync::Arc::make_mut(o).live.as_mut())
            {
                l.stale = true;
            }
        }
    }
}

/// The boolean of the two groups, or `None` when it cannot be made or leaves nothing.
fn combine(
    how: LiveHow,
    first: &[curva_kernel::Body],
    second: &[curva_kernel::Body],
) -> Option<curva_kernel::Body> {
    use curva_kernel::Combine;
    let fold = |bodies: &[curva_kernel::Body]| -> Option<curva_kernel::Body> {
        let mut whole = bodies.first()?.clone();
        for body in &bodies[1..] {
            whole = whole.combined(body, Combine::Union).ok()??;
        }
        Some(whole)
    };
    match how {
        LiveHow::Union => {
            let all: Vec<curva_kernel::Body> = first.iter().chain(second).cloned().collect();
            fold(&all)
        }
        LiveHow::Difference => {
            let mut whole = fold(first)?;
            for cut in second {
                whole = whole.combined(cut, Combine::Difference).ok()??;
            }
            Some(whole)
        }
        LiveHow::Intersection => fold(first)?
            .combined(&fold(second)?, Combine::Intersection)
            .ok()?,
    }
}

#[cfg(test)]
mod tests {
    use super::LiveHow;
    use crate::{Document, Shape};
    use curva_kernel::{Body, Combine};

    fn two_boxes() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let a = Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap();
        let b = Body::cuboid([1.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap();
        let union = a.combined(&b, Combine::Union).unwrap().unwrap();
        let ia = doc.add_body(a);
        let ib = doc.add_body(b);
        let r = doc.add_body(union);
        doc.make_live(r, LiveHow::Union, vec![ia, ib], Vec::new());
        (doc, ia, ib, r)
    }

    fn volume(doc: &Document, id: u64) -> f64 {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap()
    }

    #[test]
    fn moving_an_input_remakes_the_result() {
        let (mut doc, _, ib, r) = two_boxes();
        assert!((volume(&doc, r) - 12.0).abs() < 1e-6);
        // The inputs are hidden until shown: a user moves them only once they are shown.
        doc.toggle_inputs(r);
        doc.translate(&[ib], [2.0, 0.0, 0.0]);
        doc.refresh_history();
        // The remake runs in the background: wait for it, not for a time.
        doc.finish_remakes(true);
        // Now just touching: 8 + 8.
        assert!((volume(&doc, r) - 16.0).abs() < 1e-6, "{}", volume(&doc, r));
    }

    #[test]
    fn inputs_are_hidden_kept_and_shown_on_request() {
        let (mut doc, ia, ib, r) = two_boxes();
        assert!(!doc.selectable().contains(&ia));
        assert_eq!(doc.show_all(), 0, "Show does not bring inputs back");
        assert!(doc.toggle_inputs(r));
        assert!(doc.selectable().contains(&ib));
        assert!(!doc.toggle_inputs(r));
    }

    #[test]
    fn editing_the_result_or_breaking_it_leaves_a_plain_solid() {
        let (mut doc, ia, _, r) = two_boxes();
        let moved = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == r)
            .unwrap()
            .shape
            .translated([0.0, 0.0, 5.0]);
        doc.replace_shape(r, moved);
        doc.refresh_history();
        assert!(
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == r)
                .unwrap()
                .live
                .is_none()
        );
        assert!(!doc.state().objects.iter().any(|o| o.id == ia));
        let (mut doc, _, _, r) = two_boxes();
        doc.break_live(r);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(matches!(doc.state().objects[0].shape, Shape::Body(_)));
    }

    #[test]
    fn a_failed_remake_keeps_the_last_result() {
        let mut doc = Document::default();
        let a = Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap();
        let b = Body::cuboid([1.0, 1.0, 1.0], [2.0, 2.0, 2.0]).unwrap();
        let both = a.combined(&b, Combine::Intersection).unwrap().unwrap();
        let (ia, ib) = (doc.add_body(a), doc.add_body(b));
        let r = doc.add_body(both);
        doc.make_live(r, LiveHow::Intersection, vec![ia], vec![ib]);
        // The inputs are hidden until shown: a user moves them only once they are shown.
        doc.toggle_inputs(r);
        doc.translate(&[ib], [10.0, 0.0, 0.0]);
        doc.refresh_history();
        // Wait for the failing remake itself, so its outcome is known.
        doc.finish_remakes(true);
        assert!((volume(&doc, r) - 1.0).abs() < 1e-6);
        assert!(
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == r)
                .unwrap()
                .live
                .as_ref()
                .unwrap()
                .stale
        );
        // Reported once, not again for the same failure.
        assert_eq!(doc.take_remake_failures(), vec![r]);
        doc.refresh_history();
        doc.finish_remakes(true);
        assert!(doc.take_remake_failures().is_empty());
    }

    /// Two overlapping boxes made live, with the intersection as the result, and background
    /// remakes forced: every remake now runs on its own thread.
    fn overlapping_pair() -> (Document, u64, u64, u64) {
        let mut doc = Document {
            left_out: 0,
            remake_wait: Some(std::time::Duration::ZERO),
            ..Document::default()
        };
        let a = Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap();
        let b = Body::cuboid([1.0, 1.0, 1.0], [2.0, 2.0, 2.0]).unwrap();
        let both = a.combined(&b, Combine::Intersection).unwrap().unwrap();
        let (ia, ib) = (doc.add_body(a), doc.add_body(b));
        let r = doc.add_body(both);
        doc.make_live(r, LiveHow::Intersection, vec![ia], vec![ib]);
        (doc, ia, ib, r)
    }

    #[test]
    fn a_remake_slower_than_the_wait_shows_the_last_shape_until_it_finishes() {
        let (mut doc, _ia, ib, r) = overlapping_pair();
        // The inputs are hidden until shown: a user moves them only once they are shown.
        doc.toggle_inputs(r);
        doc.translate(&[ib], [0.5, 0.0, 0.0]);
        doc.refresh_history();
        assert!(doc.has_pending_remakes());
        // The last good shape is on screen while the remake runs.
        assert!((volume(&doc, r) - 1.0).abs() < 1e-6);
        doc.finish_remakes(true);
        assert!(!doc.has_pending_remakes());
        assert!((volume(&doc, r) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_newer_edit_replaces_the_remake_in_progress() {
        let (mut doc, _ia, ib, r) = overlapping_pair();
        // The inputs are hidden until shown: a user moves them only once they are shown.
        doc.toggle_inputs(r);
        doc.translate(&[ib], [0.5, 0.0, 0.0]);
        doc.refresh_history();
        doc.translate(&[ib], [0.25, 0.0, 0.0]);
        doc.refresh_history();
        doc.finish_remakes(true);
        // The overlap is for the latest position only: 0.25 wide, not the 0.5 of the first edit.
        assert!((volume(&doc, r) - 0.25).abs() < 1e-6);
        assert!(!doc.has_pending_remakes());
    }

    #[test]
    fn an_interaction_waits_only_for_the_remakes_it_touches() {
        let (mut doc, _ia, ib, r) = overlapping_pair();
        // The inputs are hidden until shown: a user moves them only once they are shown.
        doc.toggle_inputs(r);
        doc.translate(&[ib], [0.5, 0.0, 0.0]);
        doc.refresh_history();
        assert!(doc.has_pending_remakes());
        // An object with nothing to do with the boolean: the remake keeps running.
        let other = doc.add_body(Body::cuboid([9.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.finish_remakes_touching(&[other]);
        assert!(doc.has_pending_remakes());
        // Its input is touched: the remake is waited for and applied.
        doc.finish_remakes_touching(&[ib]);
        assert!(!doc.has_pending_remakes());
        assert!((volume(&doc, r) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn escape_during_a_remake_undoes_the_edit_it_follows() {
        let (mut doc, _ia, ib, r) = overlapping_pair();
        let before = doc.state().clone();
        doc.record_change(before);
        // The inputs are hidden until shown: a user moves them only once they are shown.
        doc.toggle_inputs(r);
        doc.translate(&[ib], [0.5, 0.0, 0.0]);
        doc.refresh_history();
        assert!(doc.has_pending_remakes());
        assert_eq!(doc.escape_remakes(), Some(true));
        assert!(!doc.has_pending_remakes());
        assert!((volume(&doc, r) - 1.0).abs() < 1e-6);
        assert!(
            doc.state()
                .objects
                .iter()
                .all(|o| o.live.as_ref().is_none_or(|l| !l.stale))
        );
    }

    #[test]
    fn escape_takes_back_the_last_move_while_an_older_remake_still_runs() {
        let (mut doc, ia, ib, r) = overlapping_pair();
        let ic = doc.add_body(Body::cuboid([0.5; 3], [2.0, 2.0, 2.0]).unwrap());
        let second = Body::cuboid([0.0; 3], [2.0, 2.0, 2.0])
            .unwrap()
            .combined(
                &Body::cuboid([0.5; 3], [2.0, 2.0, 2.0]).unwrap(),
                Combine::Intersection,
            )
            .unwrap()
            .unwrap();
        let r2 = doc.add_body(second);
        doc.make_live(r2, LiveHow::Intersection, vec![ia], vec![ic]);
        // Hold each background remake until the test lets it finish, so the pending ones stay pending.
        let (release, gate) = std::sync::mpsc::channel();
        doc.remake_gate = Some(std::sync::Arc::new(std::sync::Mutex::new(gate)));
        // The inputs are hidden until shown: a user moves them only once they are shown.
        doc.toggle_inputs(r);
        doc.toggle_inputs(r2);
        doc.translate(&[ib], [0.5, 0.0, 0.0]);
        doc.refresh_history();
        let before = doc.state().clone();
        doc.record_change(before);
        doc.translate(&[ic], [0.25, 0.0, 0.0]);
        doc.refresh_history();
        assert!(doc.has_pending_remakes());
        assert_eq!(doc.escape_remakes(), Some(true));
        // Only the earlier move's remake still runs: the undone move leaves none behind.
        assert_eq!(doc.pending_remakes.len(), 1);
        assert_eq!(doc.pending_remakes[0].result, r);
        // Let both held remakes go on; the undone one is no longer pending and is dropped.
        let _ = release.send(());
        let _ = release.send(());
        doc.finish_remakes(true);
        assert!(!doc.has_pending_remakes());
        // The result matches the earlier position alone, as a document with only that move gives.
        let (mut reference, _ia2, ib2, r_ref) = overlapping_pair();
        reference.toggle_inputs(r_ref);
        reference.translate(&[ib2], [0.5, 0.0, 0.0]);
        reference.refresh_history();
        reference.finish_remakes(true);
        assert!((volume(&doc, r) - volume(&reference, r_ref)).abs() < 1e-6);
        // The last move is taken back: the second boolean is its first size again, 1.5 cubed.
        assert!((volume(&doc, r2) - 3.375).abs() < 1e-6);
    }

    #[test]
    fn a_second_escape_takes_back_the_earlier_move_too() {
        let (mut doc, ia, ib, r) = overlapping_pair();
        let ic = doc.add_body(Body::cuboid([0.5; 3], [2.0, 2.0, 2.0]).unwrap());
        let second = Body::cuboid([0.0; 3], [2.0, 2.0, 2.0])
            .unwrap()
            .combined(
                &Body::cuboid([0.5; 3], [2.0, 2.0, 2.0]).unwrap(),
                Combine::Intersection,
            )
            .unwrap()
            .unwrap();
        let r2 = doc.add_body(second);
        doc.make_live(r2, LiveHow::Intersection, vec![ia], vec![ic]);
        let before = doc.state().clone();
        doc.record_change(before);
        let (release, gate) = std::sync::mpsc::channel();
        doc.remake_gate = Some(std::sync::Arc::new(std::sync::Mutex::new(gate)));
        doc.toggle_inputs(r);
        doc.toggle_inputs(r2);
        doc.translate(&[ib], [0.5, 0.0, 0.0]);
        doc.refresh_history();
        let before = doc.state().clone();
        doc.record_change(before);
        doc.translate(&[ic], [0.25, 0.0, 0.0]);
        doc.refresh_history();
        assert!(doc.has_pending_remakes());
        // The first Escape takes back the second move; the earlier remake keeps running.
        assert_eq!(doc.escape_remakes(), Some(true));
        assert_eq!(doc.pending_remakes.len(), 1);
        // The second Escape takes back the earlier move as well: nothing is left running.
        assert_eq!(doc.escape_remakes(), Some(true));
        assert!(!doc.has_pending_remakes());
        // The result is back to the shape it had before either move.
        let _ = release.send(());
        let _ = release.send(());
        doc.finish_remakes(true);
        let (reference, _ia2, _ib2, r_ref) = overlapping_pair();
        assert!((volume(&doc, r) - volume(&reference, r_ref)).abs() < 1e-6);
    }

    #[test]
    fn escape_after_a_later_edit_drops_the_remake_and_marks_the_result_out_of_date() {
        let (mut doc, _ia, ib, r) = overlapping_pair();
        let before = doc.state().clone();
        doc.record_change(before);
        // The inputs are hidden until shown: a user moves them only once they are shown.
        doc.toggle_inputs(r);
        doc.translate(&[ib], [0.5, 0.0, 0.0]);
        doc.refresh_history();
        let before = doc.state().clone();
        doc.record_change(before);
        doc.translate(&[ib], [0.25, 0.0, 0.0]);
        assert_eq!(doc.escape_remakes(), Some(false));
        assert!(!doc.has_pending_remakes());
        assert!((volume(&doc, r) - 1.0).abs() < 1e-6);
        assert!(
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == r)
                .unwrap()
                .live
                .as_ref()
                .unwrap()
                .stale
        );
    }

    #[test]
    fn a_result_saved_before_its_remake_is_remade_when_the_file_opens() {
        let (mut doc, _ia, ib, r) = overlapping_pair();
        // The inputs are hidden until shown: a user moves them only once they are shown.
        doc.toggle_inputs(r);
        doc.translate(&[ib], [0.5, 0.0, 0.0]);
        let path = std::env::temp_dir().join("curva-live-reopen-test.curva");
        doc.save(&path).expect("save");
        let mut reopened = Document::open(&path).expect("open");
        let _ = std::fs::remove_file(&path);
        // The remake on open runs in the background too: wait for it.
        reopened.finish_remakes(true);
        assert!((volume(&reopened, r) - 0.5).abs() < 1e-6);
    }
}

/// The results among `pending` (each a result with its inputs) that depend on `ids`, through any
/// number of results: a result built on one built on `ids` is waited for too. Each pass adds at
/// least one result, so a loop of dependencies ends the walk.
fn dependents(ids: &[u64], pending: &[(u64, Vec<u64>)]) -> Vec<u64> {
    let mut touched: Vec<u64> = ids.to_vec();
    loop {
        let more: Vec<u64> = pending
            .iter()
            .filter(|(result, inputs)| {
                !touched.contains(result) && inputs.iter().any(|i| touched.contains(i))
            })
            .map(|(result, _)| *result)
            .collect();
        if more.is_empty() {
            break;
        }
        touched.extend(more);
    }
    pending
        .iter()
        .map(|(result, _)| *result)
        .filter(|result| touched.contains(result))
        .collect()
}

#[cfg(test)]
mod dependents_tests {
    use super::dependents;

    #[test]
    fn a_result_built_on_a_result_built_on_the_edit_is_waited_for() {
        // 2 is built on 1, which is edited; 3 on 2; 9 on something else.
        let pending = vec![(3, vec![2]), (2, vec![1]), (9, vec![8])];
        let mut got = dependents(&[1], &pending);
        got.sort_unstable();
        assert_eq!(got, vec![2, 3]);
    }

    #[test]
    fn a_loop_of_dependencies_ends_the_walk() {
        let pending = vec![(2, vec![3]), (3, vec![2])];
        assert!(dependents(&[1], &pending).is_empty());
        let mut got = dependents(&[2], &pending);
        got.sort_unstable();
        assert_eq!(got, vec![2, 3]);
    }
}
