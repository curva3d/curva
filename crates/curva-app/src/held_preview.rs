//! Previews held over the plans after an edit (live-plans spec §3, decision B). When an edit commits,
//! its preview is kept on screen until a plan page that contains the edit is shown, so the edited
//! object never jumps back to where it was. A page is compared with the edit by the objects' `Arc`s:
//! an object that a page shows as a different `Arc` from the one before the edit has been changed at
//! or after the edit, which is all the hold needs.

use curva_document::Object;
use curva_viewport::MeshVertex;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The previews drawn over the plans: the ghost lines and faces of the current command or drag.
#[derive(Clone, Default)]
pub(crate) struct Preview {
    pub(crate) overlay: Arc<Vec<curva_viewport::Vertex>>,
    pub(crate) preview_faces: Arc<Vec<MeshVertex>>,
}

impl Preview {
    fn is_empty(&self) -> bool {
        self.overlay.is_empty() && self.preview_faces.is_empty()
    }
}

/// An edit's preview, held until a page that contains the edit is shown.
pub(crate) struct HeldPreview {
    preview: Preview,
    /// Each object the edit changed, with the `Arc` it had before the edit (`None` when it was added).
    edits: Vec<(u64, Option<Arc<Object>>)>,
    started: Instant,
}

/// Whether two object lists are the same objects, each the same `Arc`. This is the usual frame's
/// check, so it makes no allocation.
pub(crate) fn same_objects(before: &[Arc<Object>], after: &[Arc<Object>]) -> bool {
    before.len() == after.len() && before.iter().zip(after).all(|(a, b)| Arc::ptr_eq(a, b))
}

/// The objects an edit changed, from the list before it and the list after: each edited or removed
/// object with the `Arc` it had before, and each added one with `None`.
pub(crate) fn edits_since(
    before: &[Arc<Object>],
    after: &[Arc<Object>],
) -> Vec<(u64, Option<Arc<Object>>)> {
    let old: HashMap<u64, &Arc<Object>> = before.iter().map(|object| (object.id, object)).collect();
    let now: HashMap<u64, &Arc<Object>> = after.iter().map(|object| (object.id, object)).collect();
    let mut edits = Vec::new();
    for object in before {
        if now
            .get(&object.id)
            .is_none_or(|new| !Arc::ptr_eq(new, object))
        {
            edits.push((object.id, Some(Arc::clone(object))));
        }
    }
    for object in after {
        if !old.contains_key(&object.id) {
            edits.push((object.id, None));
        }
    }
    edits
}

/// Whether a page showing `shown` contains the edits: each object that an edit changed is shown as
/// something other than it was before, or is removed or added as the edit made it.
pub(crate) fn shows_edits(edits: &[(u64, Option<Arc<Object>>)], shown: &[Arc<Object>]) -> bool {
    let now: HashMap<u64, &Arc<Object>> = shown.iter().map(|object| (object.id, object)).collect();
    edits
        .iter()
        .all(|(id, before)| match (before, now.get(id)) {
            (Some(before), Some(now)) => !Arc::ptr_eq(before, now),
            // Removed by the edit, and no longer shown.
            (Some(_), None) => true,
            // Added by the edit, and shown.
            (None, Some(_)) => true,
            (None, None) => false,
        })
}

/// Decides what the frame draws over the plans. A live preview is drawn as it is. When none is, a
/// held one is drawn, until every shown plan page contains its edits. An edit that commits with a
/// preview on screen before it starts a hold. Returns what to draw.
pub(crate) fn frame_preview(
    held: &mut Option<HeldPreview>,
    last: &mut Option<Preview>,
    edits: Vec<(u64, Option<Arc<Object>>)>,
    live: Preview,
    shown: &[&[Arc<Object>]],
    now: Instant,
) -> Preview {
    if !edits.is_empty()
        && let Some(preview) = last.clone()
    {
        *held = Some(HeldPreview {
            preview,
            edits,
            started: now,
        });
    }
    if !live.is_empty() {
        *last = Some(live.clone());
        return live;
    }
    match held {
        Some(hold)
            if shown
                .iter()
                .any(|objects| !shows_edits(&hold.edits, objects)) =>
        {
            hold.preview.clone()
        }
        _ => {
            *held = None;
            Preview::default()
        }
    }
}

/// Whether the plan is still updating for the edit held: the status line says so after 0.3 s.
pub(crate) fn updating(held: Option<&HeldPreview>, now: Instant) -> bool {
    held.is_some_and(|hold| now.duration_since(hold.started) > Duration::from_millis(300))
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn line(doc: &mut Document, end: f64) {
        doc.add(Curve::line([0.0; 3], [end, 0.0, 0.0]).unwrap());
    }

    fn with_preview() -> Preview {
        Preview {
            overlay: Arc::new(vec![curva_viewport::Vertex {
                position: [0.0; 3],
                colour: [1.0; 3],
                width: 1.0,
                object: 0,
                kind: Default::default(),
                pattern: 0,
            }]),
            preview_faces: Arc::default(),
        }
    }

    #[test]
    fn an_edit_holds_the_preview_until_a_page_contains_it() {
        let mut doc = Document::default();
        line(&mut doc, 1000.0);
        let before = doc.state().objects.clone();
        let mut held = None;
        let mut last = Some(with_preview());
        // The edit: the object is replaced by a changed one.
        let mut after = before.clone();
        Arc::make_mut(&mut after[0]).hidden = true;
        let edits = edits_since(&before, &after);
        let now = Instant::now();
        let stale = [before.as_slice()];
        let drawn = frame_preview(
            &mut held,
            &mut last,
            edits.clone(),
            Preview::default(),
            &stale,
            now,
        );
        assert!(
            !drawn.is_empty(),
            "the preview is held over the page without the edit"
        );
        let fresh = [after.as_slice()];
        let drawn = frame_preview(
            &mut held,
            &mut last,
            Vec::new(),
            Preview::default(),
            &fresh,
            now,
        );
        assert!(drawn.is_empty(), "a page with the edit releases the hold");
        assert!(held.is_none());
    }

    #[test]
    fn a_live_preview_is_drawn_as_it_is() {
        let mut held = None;
        let mut last = None;
        let live = with_preview();
        let drawn = frame_preview(&mut held, &mut last, Vec::new(), live, &[], Instant::now());
        assert!(!drawn.is_empty());
    }

    #[test]
    fn no_shown_plan_releases_the_hold_at_once() {
        let mut doc = Document::default();
        line(&mut doc, 1000.0);
        let before = doc.state().objects.clone();
        let mut after = before.clone();
        Arc::make_mut(&mut after[0]).hidden = true;
        let mut held = None;
        let mut last = Some(with_preview());
        frame_preview(
            &mut held,
            &mut last,
            edits_since(&before, &after),
            Preview::default(),
            &[],
            Instant::now(),
        );
        assert!(
            held.is_none(),
            "with no plan shown there is nothing to wait for"
        );
    }

    #[test]
    fn a_page_from_before_the_edit_does_not_release_it() {
        let mut doc = Document::default();
        line(&mut doc, 1000.0);
        let before = doc.state().objects.clone();
        let mut after = before.clone();
        Arc::make_mut(&mut after[0]).hidden = true;
        let edits = edits_since(&before, &after);
        assert!(!shows_edits(&edits, &before));
        assert!(shows_edits(&edits, &after));
    }

    #[test]
    fn an_added_object_is_held_until_it_is_shown() {
        let mut doc = Document::default();
        let before = doc.state().objects.clone();
        line(&mut doc, 1000.0);
        let after = doc.state().objects.clone();
        let edits = edits_since(&before, &after);
        assert_eq!(edits.len(), 1);
        assert!(!shows_edits(&edits, &before));
        assert!(shows_edits(&edits, &after));
    }

    #[test]
    fn a_removed_object_releases_once_the_page_lacks_it() {
        let mut doc = Document::default();
        line(&mut doc, 1000.0);
        let before = doc.state().objects.clone();
        let edits = edits_since(&before, &[]);
        assert!(!shows_edits(&edits, &before));
        assert!(shows_edits(&edits, &[]));
    }

    #[test]
    fn the_marker_waits_for_a_third_of_a_second() {
        let mut doc = Document::default();
        line(&mut doc, 1000.0);
        let before = doc.state().objects.clone();
        let started = Instant::now();
        let hold = HeldPreview {
            preview: with_preview(),
            edits: edits_since(&before, &[]),
            started,
        };
        assert!(!updating(Some(&hold), started + Duration::from_millis(100)));
        assert!(updating(Some(&hold), started + Duration::from_millis(400)));
        assert!(!updating(None, started + Duration::from_secs(1)));
    }

    #[test]
    fn quick_edits_keep_the_latest_hold() {
        let mut doc = Document::default();
        line(&mut doc, 1000.0);
        let one = doc.state().objects.clone();
        let mut two = one.clone();
        Arc::make_mut(&mut two[0]).hidden = true;
        let mut three = two.clone();
        Arc::make_mut(&mut three[0]).layer = 9;
        let mut held = None;
        let mut last = Some(with_preview());
        let now = Instant::now();
        frame_preview(
            &mut held,
            &mut last,
            edits_since(&one, &two),
            Preview::default(),
            &[one.as_slice()],
            now,
        );
        frame_preview(
            &mut held,
            &mut last,
            edits_since(&two, &three),
            Preview::default(),
            &[one.as_slice()],
            now,
        );
        let hold = held.as_ref().expect("a hold for the newest edit");
        let held_before = hold.edits[0]
            .1
            .as_ref()
            .expect("the edit changed an object");
        assert!(
            Arc::ptr_eq(held_before, &two[0]),
            "the hold is for the second edit, not the first"
        );
        frame_preview(
            &mut held,
            &mut last,
            Vec::new(),
            Preview::default(),
            &[three.as_slice()],
            now,
        );
        assert!(
            held.is_none(),
            "the page at the newest state releases every hold"
        );
    }
}
