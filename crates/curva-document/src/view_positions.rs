//! The viewpoints saved under a view (plan `ui-frame.md` §7e): places to look from that belong to
//! one saved view and fold under it in the Views panel, as a perspective keeps "From the street"
//! and "Courtyard". Like the views they are saved in the file and are not part of undo.
//!
//! Not to be confused with [`crate::viewpoints`], what in the model a view looks from (a level's
//! cut, a section line), which several views may share.

use std::collections::BTreeMap;

use curva_kernel::Point;
use serde::{Deserialize, Serialize};

use crate::clone_folders::CloneFolder;
use crate::{Document, SavedView};

/// A place to look from, saved under a view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewPosition {
    /// Its name, its own among the view's.
    pub name: String,
    /// The point looked at.
    pub target: Point,
    /// Turn around the vertical, in radians.
    pub yaw: f64,
    /// Height above the horizon, in radians.
    pub pitch: f64,
    /// Distance from the target.
    pub distance: f64,
    /// Forward, right and up for a view along a fixed direction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axes: Option<[Point; 3]>,
    /// The lens length in millimetres, if not the standard one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens: Option<f64>,
}

impl ViewPosition {
    /// Where `view` looks from, called `name`.
    #[must_use]
    pub fn of(view: &SavedView, name: String) -> Self {
        Self {
            name,
            target: view.target,
            yaw: view.yaw,
            pitch: view.pitch,
            distance: view.distance,
            axes: view.axes,
            lens: view.lens,
        }
    }

    /// `view`, looking from here.
    #[must_use]
    pub fn seen_in(&self, view: &SavedView) -> SavedView {
        SavedView {
            target: self.target,
            yaw: self.yaw,
            pitch: self.pitch,
            distance: self.distance,
            axes: self.axes,
            lens: self.lens,
            ..view.clone()
        }
    }
}

/// What the file keeps of the Views panel beside the views themselves.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct ViewExtras {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) clone_folders: Vec<CloneFolder>,
    /// The viewpoints under each view, by its id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) positions: BTreeMap<u64, Vec<ViewPosition>>,
}

impl ViewExtras {
    pub(crate) fn is_empty(&self) -> bool {
        self.clone_folders.is_empty() && self.positions.is_empty()
    }
}

impl Document {
    /// The viewpoints saved under a view, oldest first.
    #[must_use]
    pub fn view_positions(&self, view: u64) -> &[ViewPosition] {
        self.view_extras
            .positions
            .get(&view)
            .map_or(&[], Vec::as_slice)
    }

    /// Saves a viewpoint under a view, replacing its viewpoint of that name. False if there is no
    /// view with that id.
    pub fn save_view_position(&mut self, view: u64, position: ViewPosition) -> bool {
        if self.view_by_id(view).is_none() {
            return false;
        }
        let kept = self.view_extras.positions.entry(view).or_default();
        match kept
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(&position.name))
        {
            Some(held) => *held = position,
            None => kept.push(position),
        }
        true
    }

    /// Renames a viewpoint. False if the name is empty or another of the view's viewpoints has it.
    pub fn rename_view_position(&mut self, view: u64, old: &str, new: &str) -> bool {
        let new = new.trim();
        let Some(kept) = self.view_extras.positions.get_mut(&view) else {
            return false;
        };
        let taken = kept
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(new) && !p.name.eq_ignore_ascii_case(old));
        match kept.iter_mut().find(|p| p.name.eq_ignore_ascii_case(old)) {
            Some(held) if !taken && !new.is_empty() => {
                new.clone_into(&mut held.name);
                true
            }
            _ => false,
        }
    }

    /// Deletes a viewpoint of a view.
    pub fn delete_view_position(&mut self, view: u64, name: &str) {
        if let Some(kept) = self.view_extras.positions.get_mut(&view) {
            kept.retain(|p| !p.name.eq_ignore_ascii_case(name));
            if kept.is_empty() {
                self.view_extras.positions.remove(&view);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(name: &str) -> SavedView {
        serde_json::from_value(serde_json::json!({
            "name": name, "kind": "Perspective", "target": [0.0, 0.0, 0.0], "yaw": 1.0,
            "pitch": 0.5, "distance": 5.0, "parallel": false, "lens": 35.0,
        }))
        .unwrap()
    }

    #[test]
    fn viewpoints_are_kept_under_their_view_and_go_with_it() {
        let mut doc = Document::default();
        doc.save_view(view("Street"));
        let held = doc.saved_view("Street").unwrap().clone();
        let at = |name: &str, yaw: f64| ViewPosition {
            yaw,
            ..ViewPosition::of(&held, name.to_owned())
        };
        assert!(doc.save_view_position(held.id, at("Corner", 2.0)));
        assert!(doc.save_view_position(held.id, at("Gate", 3.0)));
        assert!(!doc.save_view_position(99, at("Nowhere", 0.0)));
        // The same name again moves it.
        assert!(doc.save_view_position(held.id, at("corner", 2.5)));
        assert_eq!(doc.view_positions(held.id).len(), 2);
        let seen = doc.view_positions(held.id)[0].seen_in(&held);
        assert_eq!((seen.yaw, seen.id, seen.lens), (2.5, held.id, Some(35.0)));
        assert!(!doc.rename_view_position(held.id, "Gate", "corner"));
        assert!(doc.rename_view_position(held.id, "Gate", "Entrance"));
        doc.delete_view_position(held.id, "corner");
        assert_eq!(doc.view_positions(held.id)[0].name, "Entrance");
        doc.delete_view("Street");
        assert!(doc.view_positions(held.id).is_empty());
    }
}
