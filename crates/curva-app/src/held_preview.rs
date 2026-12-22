//! Previews held over the plans after an edit (live-plans spec §3, decision B). When an edit commits,
//! its preview is kept on screen until every shown plan page contains that edit, so the edited object
//! never jumps back to where it was. Each edit has its own hold. A page contains an edit when it shows
//! each object the edit changed as the `Arc` the edit left it as, or does not show a removed object.
//! A page of an older state does not release a hold, however far behind it is.

use curva_document::Object;
use curva_kernel::Point;
use curva_viewport::{MeshVertex, Vertex};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The previews drawn over the plans: the ghost lines and faces of the current command or drag, and
/// the origin of the scene they were built for, so a pane with another origin can move them.
#[derive(Clone, Default)]
pub(crate) struct Preview {
    pub(crate) overlay: Arc<Vec<Vertex>>,
    pub(crate) preview_faces: Arc<Vec<MeshVertex>>,
    pub(crate) origin: Point,
}

impl Preview {
    fn is_empty(&self) -> bool {
        self.overlay.is_empty() && self.preview_faces.is_empty()
    }
}

/// One object an edit changed: its id, and the `Arc` it has after the edit (`None` when removed).
#[derive(Clone)]
pub(crate) struct Edit {
    id: u64,
    after: Option<Arc<Object>>,
}

/// An edit's preview, held until every shown plan page contains the edit.
pub(crate) struct HeldPreview {
    preview: Preview,
    edits: Vec<Edit>,
    started: Instant,
}

impl HeldPreview {
    /// The ids of the objects this preview holds an edit of.
    pub(crate) fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.edits.iter().map(|edit| edit.id)
    }
}

/// Whether two object lists are the same objects, each the same `Arc`. This is the usual frame's
/// check, so it makes no allocation.
pub(crate) fn same_objects(before: &[Arc<Object>], after: &[Arc<Object>]) -> bool {
    before.len() == after.len() && before.iter().zip(after).all(|(a, b)| Arc::ptr_eq(a, b))
}

/// The objects an edit changed, from the list before it and the list after: each changed or removed
/// object (removed ones with `None`), and each added one.
pub(crate) fn edits_since(before: &[Arc<Object>], after: &[Arc<Object>]) -> Vec<Edit> {
    let old: HashMap<u64, &Arc<Object>> = before.iter().map(|object| (object.id, object)).collect();
    let now: HashMap<u64, &Arc<Object>> = after.iter().map(|object| (object.id, object)).collect();
    let mut edits = Vec::new();
    for object in before {
        match now.get(&object.id) {
            None => edits.push(Edit {
                id: object.id,
                after: None,
            }),
            Some(new) if !Arc::ptr_eq(new, object) => edits.push(Edit {
                id: object.id,
                after: Some(Arc::clone(new)),
            }),
            Some(_) => {}
        }
    }
    for object in after {
        if !old.contains_key(&object.id) {
            edits.push(Edit {
                id: object.id,
                after: Some(Arc::clone(object)),
            });
        }
    }
    edits
}

/// Whether a page showing `shown` contains the edits: each changed object is shown as the `Arc` the
/// edit left it as, and each removed one is not shown.
pub(crate) fn page_has(edits: &[Edit], shown: &[Arc<Object>]) -> bool {
    let now: HashMap<u64, &Arc<Object>> = shown.iter().map(|object| (object.id, object)).collect();
    edits
        .iter()
        .all(|edit| match (&edit.after, now.get(&edit.id)) {
            (Some(after), Some(shown)) => Arc::ptr_eq(after, shown),
            (None, None) => true,
            _ => false,
        })
}

/// Decides what the frame draws over the plans. Each edit that commits takes the preview shown just
/// before it, and holds it. A hold is released once every shown plan page contains its edit, and at
/// once when no plan is shown. An object edited again takes its newest preview only: its older hold
/// lets go of it. The live preview is drawn with the holds.
pub(crate) fn update_holds(
    held: &mut Vec<HeldPreview>,
    last: &mut Option<Preview>,
    edits: Vec<Edit>,
    shown: &[&[Arc<Object>]],
    now: Instant,
) {
    if !edits.is_empty() {
        for hold in held.iter_mut() {
            hold.edits
                .retain(|old| !edits.iter().any(|new| new.id == old.id));
        }
        held.retain(|hold| !hold.edits.is_empty());
        // The preview is taken: an edit that comes without one holds nothing, so an old ghost never
        // shows over it.
        if let Some(preview) = last.take() {
            held.push(HeldPreview {
                preview,
                edits,
                started: now,
            });
        }
    }
    held.retain(|hold| shown.iter().any(|objects| !page_has(&hold.edits, objects)));
}

/// Remembers a frame's live preview, which the next edit takes and holds. Nothing is remembered
/// for a frame that draws none.
pub(crate) fn remember_live(last: &mut Option<Preview>, live: &Preview) {
    if !live.is_empty() {
        *last = Some(live.clone());
    }
}

/// What one pane draws over its plan: its live preview, and each hold its own page does not yet
/// contain, moved from the origin it was built with to the pane's `origin`. A pane with no plan
/// (`page` is `None`) draws every hold. The holds are kept as they were built; only what is drawn
/// moves.
pub(crate) fn pane_preview(
    held: &[HeldPreview],
    page: Option<&[Arc<Object>]>,
    origin: Point,
    live: &Preview,
) -> Preview {
    let mut overlay = Vec::new();
    let mut faces = Vec::new();
    for hold in held {
        if page.is_some_and(|objects| page_has(&hold.edits, objects)) {
            continue;
        }
        let moved = shifted(&hold.preview, origin);
        overlay.extend(moved.overlay.iter().copied());
        faces.extend(moved.preview_faces.iter().copied());
    }
    overlay.extend(live.overlay.iter().copied());
    faces.extend(live.preview_faces.iter().copied());
    Preview {
        overlay: Arc::new(overlay),
        preview_faces: Arc::new(faces),
        origin,
    }
}

/// A preview moved from the origin it was built for to `origin`: each position is shifted by the
/// difference of the two origins, worked out in 64 bits and then made 32-bit.
fn shifted(preview: &Preview, origin: Point) -> Preview {
    let by: Point = std::array::from_fn(|i| preview.origin[i] - origin[i]);
    if by == [0.0; 3] {
        return preview.clone();
    }
    let move_by = |p: [f32; 3]| std::array::from_fn(|i| (f64::from(p[i]) + by[i]) as f32);
    Preview {
        overlay: Arc::new(
            preview
                .overlay
                .iter()
                .map(|v| Vertex {
                    position: move_by(v.position),
                    ..*v
                })
                .collect(),
        ),
        preview_faces: Arc::new(
            preview
                .preview_faces
                .iter()
                .map(|v| MeshVertex {
                    position: move_by(v.position),
                    ..*v
                })
                .collect(),
        ),
        origin,
    }
}

/// The whole frame of a single scene: the holds updated, the live preview remembered, and every
/// hold drawn, as the tests of the holds read it.
#[cfg(test)]
pub(crate) fn frame_preview(
    held: &mut Vec<HeldPreview>,
    last: &mut Option<Preview>,
    edits: Vec<Edit>,
    live: Preview,
    shown: &[&[Arc<Object>]],
    now: Instant,
) -> Preview {
    update_holds(held, last, edits, shown, now);
    remember_live(last, &live);
    pane_preview(held, None, live.origin, &live)
}

/// Whether a plan is still updating for an edit held: the status line says so once a hold is 0.3 s old.
pub(crate) fn updating(held: &[HeldPreview], now: Instant) -> bool {
    held.iter()
        .any(|hold| now.duration_since(hold.started) > Duration::from_millis(300))
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn two_lines() -> Vec<Arc<Object>> {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
        doc.add(Curve::line([0.0, 5.0, 0.0], [1000.0, 5.0, 0.0]).unwrap());
        doc.state().objects.clone()
    }

    fn with_preview(object: u32) -> Preview {
        Preview {
            overlay: Arc::new(vec![curva_viewport::Vertex {
                position: [0.0; 3],
                colour: [1.0; 3],
                width: 1.0,
                object,
                kind: Default::default(),
                pattern: 0,
            }]),
            preview_faces: Arc::default(),
            origin: Point::default(),
        }
    }

    /// The objects with the one at `index` changed, as a document edit makes them.
    fn changed(objects: &[Arc<Object>], index: usize) -> Vec<Arc<Object>> {
        let mut after = objects.to_vec();
        Arc::make_mut(&mut after[index]).hidden = true;
        after
    }

    #[test]
    fn a_page_from_before_the_edit_does_not_release_it() {
        let before = two_lines();
        let after = changed(&before, 0);
        let edits = edits_since(&before, &after);
        assert!(!page_has(&edits, &before));
        assert!(page_has(&edits, &after));
    }

    #[test]
    fn an_edit_holds_the_preview_until_a_page_contains_it() {
        let before = two_lines();
        let after = changed(&before, 0);
        let mut held = Vec::new();
        let mut last = Some(with_preview(7));
        let now = Instant::now();
        let stale = [before.as_slice()];
        let drawn = frame_preview(
            &mut held,
            &mut last,
            edits_since(&before, &after),
            Preview::default(),
            &stale,
            now,
        );
        assert!(
            !drawn.overlay.is_empty(),
            "held over the page without the edit"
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
        assert!(drawn.overlay.is_empty(), "a page with the edit releases it");
        assert!(held.is_empty());
    }

    #[test]
    fn a_later_edit_does_not_release_an_earlier_one() {
        // Move wall A, then B quickly. A page showing only A's edit must not let A jump back, and
        // the page with both releases both.
        let zero = two_lines();
        let one = changed(&zero, 0);
        let two = changed(&one, 1);
        let mut held = Vec::new();
        let mut last = Some(with_preview(1));
        let now = Instant::now();
        frame_preview(
            &mut held,
            &mut last,
            edits_since(&zero, &one),
            Preview::default(),
            &[zero.as_slice()],
            now,
        );
        last = Some(with_preview(2));
        frame_preview(
            &mut held,
            &mut last,
            edits_since(&one, &two),
            Preview::default(),
            &[zero.as_slice()],
            now,
        );
        assert_eq!(held.len(), 2, "one hold for each edit");
        // A page of state one: A's edit is in it, B's is not.
        frame_preview(
            &mut held,
            &mut last,
            Vec::new(),
            Preview::default(),
            &[one.as_slice()],
            now,
        );
        assert_eq!(held.len(), 1, "A's hold is released, B's is not");
        assert!(page_has(&held[0].edits, &two));
        assert!(!page_has(&held[0].edits, &one));
        // A page of state two releases the last.
        frame_preview(
            &mut held,
            &mut last,
            Vec::new(),
            Preview::default(),
            &[two.as_slice()],
            now,
        );
        assert!(held.is_empty());
    }

    #[test]
    fn an_object_edited_twice_shows_only_its_newest_preview() {
        let zero = two_lines();
        let one = changed(&zero, 0);
        let mut two = one.clone();
        Arc::make_mut(&mut two[0]).layer = 9;
        let mut held = Vec::new();
        let mut last = Some(with_preview(1));
        let now = Instant::now();
        frame_preview(
            &mut held,
            &mut last,
            edits_since(&zero, &one),
            Preview::default(),
            &[zero.as_slice()],
            now,
        );
        last = Some(with_preview(1));
        frame_preview(
            &mut held,
            &mut last,
            edits_since(&one, &two),
            Preview::default(),
            &[zero.as_slice()],
            now,
        );
        assert_eq!(
            held.len(),
            1,
            "the older hold for A has nothing left and is gone"
        );
        assert!(page_has(&held[0].edits, &two));
    }

    #[test]
    fn a_live_preview_is_drawn_with_the_holds() {
        let zero = two_lines();
        let one = changed(&zero, 0);
        let mut held = Vec::new();
        let mut last = Some(with_preview(1));
        let now = Instant::now();
        let drawn = frame_preview(
            &mut held,
            &mut last,
            edits_since(&zero, &one),
            with_preview(2),
            &[zero.as_slice()],
            now,
        );
        // The held preview and the live one are both drawn.
        assert_eq!(held.len(), 1);
        assert_eq!(drawn.overlay.len(), 2);
    }

    #[test]
    fn no_shown_plan_releases_the_holds_at_once() {
        let zero = two_lines();
        let one = changed(&zero, 0);
        let mut held = Vec::new();
        let mut last = Some(with_preview(1));
        frame_preview(
            &mut held,
            &mut last,
            edits_since(&zero, &one),
            Preview::default(),
            &[],
            Instant::now(),
        );
        assert!(
            held.is_empty(),
            "with no plan shown there is nothing to wait for"
        );
    }

    #[test]
    fn an_edit_without_a_preview_holds_nothing() {
        let zero = two_lines();
        let one = changed(&zero, 0);
        let mut held = Vec::new();
        let mut last = None;
        frame_preview(
            &mut held,
            &mut last,
            edits_since(&zero, &one),
            Preview::default(),
            &[zero.as_slice()],
            Instant::now(),
        );
        assert!(held.is_empty());
    }

    #[test]
    fn an_added_object_is_held_until_it_is_shown() {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
        let before = doc.state().objects.clone();
        doc.add(Curve::line([0.0, 5.0, 0.0], [1000.0, 5.0, 0.0]).unwrap());
        let after = doc.state().objects.clone();
        let edits = edits_since(&before, &after);
        assert_eq!(edits.len(), 1);
        assert!(!page_has(&edits, &before));
        assert!(page_has(&edits, &after));
    }

    #[test]
    fn a_removed_object_releases_once_the_page_lacks_it() {
        let before = two_lines();
        let after: Vec<Arc<Object>> = before[1..].to_vec();
        let edits = edits_since(&before, &after);
        assert!(!page_has(&edits, &before));
        assert!(page_has(&edits, &after));
    }

    #[test]
    fn the_marker_waits_for_a_third_of_a_second() {
        let zero = two_lines();
        let one = changed(&zero, 0);
        let started = Instant::now();
        let hold = HeldPreview {
            preview: with_preview(1),
            edits: edits_since(&zero, &one),
            started,
        };
        assert!(!updating(
            std::slice::from_ref(&hold),
            started + Duration::from_millis(100)
        ));
        assert!(updating(
            std::slice::from_ref(&hold),
            started + Duration::from_millis(400)
        ));
        assert!(!updating(&[], started + Duration::from_secs(1)));
    }

    /// Two plan panes at different states: the pane whose page shows the edit draws no hold, and the
    /// pane whose page is still the old one draws it, and the hold is kept until both have it.
    #[test]
    fn each_pane_stops_drawing_a_hold_once_its_own_page_shows_the_edit() {
        let before = two_lines();
        let after = changed(&before, 0);
        let mut held = Vec::new();
        let mut last = Some(with_preview(7));
        update_holds(
            &mut held,
            &mut last,
            edits_since(&before, &after),
            &[before.as_slice(), after.as_slice()],
            Instant::now(),
        );
        assert_eq!(held.len(), 1, "kept while one page is still the old one");
        let live = Preview::default();
        let old_page = pane_preview(&held, Some(before.as_slice()), [0.0; 3], &live);
        let new_page = pane_preview(&held, Some(after.as_slice()), [0.0; 3], &live);
        assert_eq!(old_page.overlay.len(), 1, "the old page draws the hold");
        assert!(
            new_page.overlay.is_empty(),
            "the new page already shows the edit"
        );
    }

    /// A hold built at one origin is drawn at another, moved by the difference of the two origins.
    #[test]
    fn a_hold_is_drawn_moved_to_the_pane_origin() {
        let before = two_lines();
        let after = changed(&before, 0);
        let mut built = with_preview(7);
        built.origin = [10.0, 0.0, 0.0];
        let mut held = Vec::new();
        let mut last = Some(built);
        update_holds(
            &mut held,
            &mut last,
            edits_since(&before, &after),
            &[before.as_slice()],
            Instant::now(),
        );
        let drawn = pane_preview(&held, None, [4.0, 0.0, 0.0], &Preview::default());
        assert_eq!(drawn.overlay[0].position, [6.0, 0.0, 0.0]);
        assert_eq!(drawn.origin, [4.0, 0.0, 0.0]);
    }
}
