//! The profiles the designer draws for columns and beams (`ProfileFromCurve`). Each is a closed
//! outline with its holes, kept in the document with a stable id and a name, so columns and beams
//! can choose it beside the library profiles. Saved in the file and part of undo, as objects are.
//!
//! Coordinates are in millimetres, in the profile's own plane (as `curva_architecture::own_profile`
//! gives them), whatever the model's unit is. A member that uses a profile names it by its id.

use crate::Document;
use crate::state::State;
use serde::{Deserialize, Serialize};

/// The locale key for a profile name that is empty.
pub const NAME_EMPTY: &str = "error.profile_name_empty";
/// The locale key for a profile name another profile already has.
pub const NAME_TAKEN: &str = "error.profile_name_taken";

/// One profile the designer drew.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnProfile {
    /// Its stable id: members name it by this, and it is never reused.
    pub id: u64,
    /// The name it has in the lists.
    pub name: String,
    /// The outline in order, in millimetres in the profile's plane.
    pub outline: Vec<[f64; 2]>,
    /// The holes, each in order, in millimetres in the same plane. Files leave out none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<[f64; 2]>>,
    /// The base point, in millimetres in the same plane: the point a member is placed by.
    pub base: [f64; 2],
}

/// The profile's name, trimmed, or the key of why it is not allowed: empty,
/// or the same as another profile's name (case ignored).
fn checked_name(state: &State, name: &str, except: Option<u64>) -> Result<String, &'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(NAME_EMPTY);
    }
    let taken = state
        .own_profiles
        .iter()
        .any(|p| Some(p.id) != except && p.name.eq_ignore_ascii_case(name));
    if taken {
        return Err(NAME_TAKEN);
    }
    Ok(name.to_owned())
}

impl Document {
    /// The profiles the designer drew, in the order they were made.
    #[must_use]
    pub fn own_profiles(&self) -> &[OwnProfile] {
        &self.state.own_profiles
    }

    /// The profile with `id`, if there is one.
    #[must_use]
    pub fn own_profile(&self, id: u64) -> Option<&OwnProfile> {
        self.state.own_profiles.iter().find(|p| p.id == id)
    }

    /// Adds a profile and records it as one undo step. Returns its new id.
    ///
    /// # Errors
    ///
    /// The locale key ([`NAME_EMPTY`] or [`NAME_TAKEN`]) when the name cannot be used.
    pub fn add_own_profile(
        &mut self,
        name: &str,
        outline: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        base: [f64; 2],
    ) -> Result<u64, &'static str> {
        let name = checked_name(&self.state, name, None)?;
        let before = self.state.clone();
        self.state.next_own_profile += 1;
        let id = self.state.next_own_profile;
        self.state.own_profiles.push(OwnProfile {
            id,
            name,
            outline,
            holes,
            base,
        });
        self.record_change(before);
        Ok(id)
    }

    /// Changes a profile's outline, holes and base point (after its curve was picked again) as
    /// one undo step, so the members that use it are remade from one change. Returns false when
    /// there is no profile with `id`.
    pub fn set_own_profile_shape(
        &mut self,
        id: u64,
        outline: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        base: [f64; 2],
    ) -> bool {
        if self.own_profile(id).is_none() {
            return false;
        }
        let before = self.state.clone();
        if let Some(profile) = self.state.own_profiles.iter_mut().find(|p| p.id == id) {
            profile.outline = outline;
            profile.holes = holes;
            profile.base = base;
        }
        // The members that name the profile are remade with it, within the same undo step.
        self.refresh_history();
        self.record_change(before);
        true
    }

    /// Renames a profile as one undo step.
    ///
    /// # Errors
    ///
    /// The locale key when the name cannot be used. Returns `Ok(false)` when there is no profile
    /// with `id`.
    pub fn rename_own_profile(&mut self, id: u64, name: &str) -> Result<bool, &'static str> {
        if self.own_profile(id).is_none() {
            return Ok(false);
        }
        let name = checked_name(&self.state, name, Some(id))?;
        let before = self.state.clone();
        if let Some(profile) = self.state.own_profiles.iter_mut().find(|p| p.id == id) {
            profile.name = name;
        }
        self.record_change(before);
        Ok(true)
    }

    /// How many objects use the profile `id` (columns and beams that name it).
    #[must_use]
    pub fn own_profile_members(&self, id: u64) -> usize {
        self.state
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, crate::Shape::Opo(opo) if opo.own_profile == Some(id)))
            .count()
    }

    /// Deletes a profile as one undo step.
    ///
    /// # Errors
    ///
    /// The number of members that use it, which refuses the delete. Returns `Ok(false)` when
    /// there is no profile with `id`.
    pub fn delete_own_profile(&mut self, id: u64) -> Result<bool, usize> {
        if self.own_profile(id).is_none() {
            return Ok(false);
        }
        let members = self.own_profile_members(id);
        if members > 0 {
            return Err(members);
        }
        let before = self.state.clone();
        self.state.own_profiles.retain(|p| p.id != id);
        self.record_change(before);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opo::OpoObject;

    /// A 300 x 300 mm square outline with no holes, based at its centre.
    fn square() -> (Vec<[f64; 2]>, Vec<Vec<[f64; 2]>>, [f64; 2]) {
        (
            vec![[0.0, 0.0], [300.0, 0.0], [300.0, 300.0], [0.0, 300.0]],
            Vec::new(),
            [150.0, 150.0],
        )
    }

    #[test]
    fn a_profile_is_kept_with_its_id_and_name_and_is_one_undo_step() {
        let mut doc = Document::default();
        let (outline, holes, base) = square();
        let id = doc
            .add_own_profile(" Panel ", outline, holes, base)
            .unwrap();
        assert_eq!(id, 1);
        assert_eq!(doc.own_profile(id).unwrap().name, "Panel");
        assert_eq!(doc.own_profiles().len(), 1);
        assert!(doc.undo());
        assert!(doc.own_profiles().is_empty());
    }

    #[test]
    fn an_empty_or_repeated_name_is_refused_with_its_key() {
        let mut doc = Document::default();
        let (outline, holes, base) = square();
        assert_eq!(
            doc.add_own_profile("  ", outline.clone(), holes.clone(), base),
            Err(NAME_EMPTY)
        );
        doc.add_own_profile("Panel", outline.clone(), holes.clone(), base)
            .unwrap();
        assert_eq!(
            doc.add_own_profile("panel", outline, holes, base),
            Err(NAME_TAKEN)
        );
    }

    #[test]
    fn ids_are_not_reused_after_a_delete() {
        let mut doc = Document::default();
        let (outline, holes, base) = square();
        let first = doc
            .add_own_profile("A", outline.clone(), holes.clone(), base)
            .unwrap();
        assert_eq!(doc.delete_own_profile(first), Ok(true));
        let second = doc.add_own_profile("B", outline, holes, base).unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn a_profile_in_use_is_not_deleted_and_the_refusal_counts_its_members() {
        let mut doc = Document::default();
        let (outline, holes, base) = square();
        let id = doc.add_own_profile("Panel", outline, holes, base).unwrap();
        let mut column = OpoObject::new("IfcColumn");
        column.own_profile = Some(id);
        doc.add_opo(column);
        doc.add_opo(column_using(id + 1));
        doc.add_opo(OpoObject::new("IfcColumn"));
        assert_eq!(doc.own_profile_members(id), 1);
        assert_eq!(doc.delete_own_profile(id), Err(1));
        assert!(doc.own_profile(id).is_some());
    }

    /// A column that names a profile with the id `profile`, which no profile may have.
    fn column_using(profile: u64) -> OpoObject {
        let mut column = OpoObject::new("IfcColumn");
        column.own_profile = Some(profile);
        column
    }

    #[test]
    fn re_picking_the_curve_changes_the_shape_in_one_undo_step() {
        let mut doc = Document::default();
        let (outline, holes, base) = square();
        let id = doc.add_own_profile("Panel", outline, holes, base).unwrap();
        let round = vec![[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]];
        assert!(doc.set_own_profile_shape(id, round.clone(), Vec::new(), [0.0, 0.0]));
        assert_eq!(doc.own_profile(id).unwrap().outline, round);
        assert!(doc.undo());
        assert_eq!(doc.own_profile(id).unwrap().outline.len(), 4);
    }
}
