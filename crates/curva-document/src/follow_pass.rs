//! The one place followers are brought up to date.
//!
//! A follower is an object whose shape comes from another object: a door or window in its wall, a
//! slab or roof made from walls, a column or beam that follows an object's underside, a cover's
//! columns, a slab's hole made from a curve. They are all brought up to date here, in
//! [`Document::refresh_opo`], and nowhere else. A change calls refresh once, inside its own undo
//! step, so the whole change is one step; undo and redo restore without following; a file that is
//! opened does not change by itself.
//!
//! How the pass works: each refresh compares every OPO object's fingerprint with the one it had when
//! followers were last brought up to date (`Document::follow_seen`). The objects that differ, and
//! those gone since, are the touched ids. The follower hook (set by the architecture crate with
//! [`set_follower_hook`](crate::set_follower_hook)) is called once with them, and updates the
//! followers that depend on them. The rebuild then runs once for everything stale, after the
//! followers are up to date, so a chain of followers (wall, roof, column, beam) is rebuilt in one
//! pass, each once. Objects that follow each other in a circle, found among the touched ids, are
//! marked with [`CYCLE_KEY`] and left as they are.
//!
//! How a new kind of follower is added: do not call it from an edit. Give the follower a record
//! that names what it follows (in its values, or in its `follows` field), then have the follower
//! hook update it from the touched ids: the hook gets the ids of every object that changed, and
//! updates a follower only when one of the objects it names is among them. Its built copy follows
//! from the rebuild, which the document runs after the hook. Add a test in the architecture crate
//! that counts the rebuilds of each object in a chain.

use crate::{Document, Shape};
use std::collections::BTreeMap;

/// The user text key an object carries when it follows an object that follows it back.
pub const CYCLE_KEY: &str = ".curva.follow.cycle";

/// The objects of the state as they were when followers were last brought up to date.
pub type FollowSnapshot = BTreeMap<u64, std::sync::Arc<crate::Object>>;

impl Document {
    /// Every object now, by id, as the state holds it. An object a change touched is a new value in
    /// the state (its `Arc` is new), so comparing these is a pointer check, not a read of geometry.
    pub(crate) fn follow_snapshot(&self) -> FollowSnapshot {
        self.state
            .objects
            .iter()
            .map(|o| (o.id, o.clone()))
            .collect()
    }

    /// Takes the current state as the one followers were last brought up to date to, without
    /// following anything. Used when a file is opened, and after undo and redo, which restore
    /// followers as they were.
    pub(crate) fn seed_followers(&mut self) {
        self.follow_seen = Some(self.follow_snapshot());
    }

    /// The ids whose object is not the same value as in `seen`, and those `seen` has that are gone.
    fn followers_touched(&self, seen: &FollowSnapshot) -> Vec<u64> {
        let now = self.follow_snapshot();
        let mut touched: Vec<u64> = now
            .iter()
            .filter(|(id, object)| {
                seen.get(id)
                    .is_none_or(|before| !std::sync::Arc::ptr_eq(before, object))
            })
            .map(|(id, _)| *id)
            .collect();
        touched.extend(seen.keys().filter(|id| !now.contains_key(id)));
        touched
    }

    /// Marks each object on a circle of `follows` among the touched ids, and leaves its shape as it
    /// is. A chain that leads into a circle is not marked, only the circle.
    fn break_follow_cycles(&mut self, touched: &[u64]) {
        let mut marked: Vec<u64> = Vec::new();
        for &start in touched {
            let mut path = vec![start];
            let mut current = start;
            while let Some(next) = self.opo_object(current).and_then(|o| o.follows) {
                if let Some(at) = path.iter().position(|&p| p == next) {
                    marked.extend_from_slice(&path[at..]);
                    break;
                }
                path.push(next);
                current = next;
            }
        }
        marked.sort_unstable();
        marked.dedup();
        for id in &marked {
            let Some(mut object) = self.opo_object(*id).cloned() else {
                continue;
            };
            object.values.insert(CYCLE_KEY.to_owned(), true.into());
            self.replace_shape_all(*id, Shape::Opo(object));
        }
        if !marked.is_empty() {
            crate::log_file::say("ui.follow.cycle", Vec::new(), "followers in a circle");
        }
    }

    /// Brings every follower up to date, once, from what changed since the last pass. Called by
    /// [`Document::refresh_opo`] only; a pass with no seen state (a file just opened) follows
    /// nothing and only records the state.
    pub(crate) fn follow_pass(&mut self) {
        let Some(seen) = self.follow_seen.take() else {
            return;
        };
        let touched = self.followers_touched(&seen);
        if touched.is_empty() {
            return;
        }
        self.break_follow_cycles(&touched);
        // An object that follows another has its geometry from the rebuild, not from its inputs, so
        // what it follows is rebuilt first when it changed: a roof made from such a wall then reads
        // the wall as it now is. Each object is rebuilt once here and once after the hook, at most.
        if touched
            .iter()
            .any(|id| self.opo_object(*id).is_some_and(|o| o.follows.is_some()))
        {
            self.rebuild_opo();
        }
        if let Some(hook) = crate::FOLLOWER_HOOK.get() {
            hook(self, &touched);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opo::OpoObject;

    #[test]
    fn a_circle_of_followers_is_marked_and_left_as_it_is() {
        let mut doc = Document::default();
        let a = doc.add_opo(OpoObject::new("IfcColumn"));
        let b = doc.add_opo(OpoObject::new("IfcColumn"));
        // The first refresh of a document only records the state, as on open.
        doc.seed_followers();
        doc.edit_opo(a, |o| o.follows = Some(b));
        assert!(!doc.opo_object(a).unwrap().values.contains_key(CYCLE_KEY));
        doc.edit_opo(b, |o| o.follows = Some(a));
        let marked = |id| doc.opo_object(id).unwrap().values.contains_key(CYCLE_KEY);
        assert!(
            marked(a) && marked(b),
            "both members of the circle are marked"
        );
        assert_eq!(
            doc.opo_object(a).unwrap().follows,
            Some(b),
            "its follow is kept"
        );
    }
}
