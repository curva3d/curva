//! The profiles the designer draws for columns and beams (`ProfileFromCurve`). Each is a closed
//! outline with its holes, kept in the document with a stable id and a name, so columns and beams
//! can choose it beside the library profiles. Saved in the file and part of undo, as objects are.
//!
//! Coordinates are in millimetres, in the profile's own plane (as `curva_architecture::own_profile`
//! gives them), whatever the model's unit is. A member that uses a profile names it by its id.

use crate::Document;
use crate::profile_curve::ProfileCurve;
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
    /// The outline: the closed curve as it was picked, in millimetres in the profile's plane.
    pub outline: ProfileCurve,
    /// The holes, each a closed curve as picked, in millimetres in the same plane. Files leave out none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<ProfileCurve>,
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
        outline: ProfileCurve,
        holes: Vec<ProfileCurve>,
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
        outline: ProfileCurve,
        holes: Vec<ProfileCurve>,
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

/// The document-text key that holds the own profiles in a file. A key with a full stop first is
/// hidden from lists, as Rhino hides its own.
pub const FILE_KEY: &str = ".CurvaOwnProfiles";

/// The profiles as a file keeps them: JSON, or `None` when there are none.
#[must_use]
pub fn file_text(profiles: &[OwnProfile]) -> Option<String> {
    (!profiles.is_empty())
        .then(|| serde_json::to_string(profiles).ok())
        .flatten()
}

/// The profiles a file kept with [`file_text`]; `None` for text that is not of them.
#[must_use]
pub fn from_file_text(text: &str) -> Option<Vec<OwnProfile>> {
    serde_json::from_str(text).ok()
}

/// Whether two outlines are the same within 0.01 mm: the same points in order, and the same holes.
fn same_outline(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(p, q)| (p[0] - q[0]).abs() <= 0.01 && (p[1] - q[1]).abs() <= 0.01)
}

/// Whether `a` and `b` are the same profile: the same name (case ignored), outline and holes, as
/// drawn points within 0.01 mm.
fn same_profile(a: &OwnProfile, b: &OwnProfile) -> bool {
    a.name.eq_ignore_ascii_case(&b.name)
        && same_outline(&a.outline.ring(), &b.outline.ring())
        && a.holes.len() == b.holes.len()
        && a.holes
            .iter()
            .zip(&b.holes)
            .all(|(x, y)| same_outline(&x.ring(), &y.ring()))
}

impl Document {
    /// Makes the profiles `from` (copied from this or another document) available here for the
    /// members that name them, `used` by their old ids. A profile of the same name and outline is
    /// reused; one of the same name with another outline is added as "Name 2" (or the next free
    /// number); any other is added under its name. Returns each old id's id here, for the members
    /// to name. Changes the document, so it belongs in the step that pastes or imports them.
    pub fn adopt_own_profiles(
        &mut self,
        from: &[OwnProfile],
        used: &[u64],
    ) -> std::collections::BTreeMap<u64, u64> {
        let mut map = std::collections::BTreeMap::new();
        for old in used {
            let Some(source) = from.iter().find(|p| p.id == *old) else {
                continue;
            };
            if let Some(found) = self
                .state
                .own_profiles
                .iter()
                .find(|p| same_profile(p, source))
            {
                map.insert(*old, found.id);
                continue;
            }
            let name = self.free_profile_name(&source.name);
            self.state.next_own_profile += 1;
            let id = self.state.next_own_profile;
            self.state.own_profiles.push(OwnProfile {
                id,
                name,
                outline: source.outline.clone(),
                holes: source.holes.clone(),
                base: source.base,
            });
            map.insert(*old, id);
        }
        map
    }

    /// `name`, or the first of "name 2", "name 3" ... that no profile has, when `name` is taken.
    fn free_profile_name(&self, name: &str) -> String {
        let taken = |candidate: &str| {
            self.state
                .own_profiles
                .iter()
                .any(|p| p.name.eq_ignore_ascii_case(candidate))
        };
        if !taken(name) {
            return name.to_owned();
        }
        (2..)
            .map(|n| format!("{name} {n}"))
            .find(|candidate| !taken(candidate))
            .unwrap_or_else(|| name.to_owned())
    }
}

/// The own profile a copied object names, if it names one.
fn own_profile_of(object: &crate::Object) -> Option<u64> {
    match &object.shape {
        crate::Shape::Opo(opo) => opo.own_profile,
        _ => None,
    }
}

impl Document {
    /// Makes the profiles that the members in `copied` name, which were copied from `from`, available
    /// here, and names them as they now are (see [`Self::adopt_own_profiles`]). A member whose profile
    /// is not in `from` stands with none.
    pub fn adopt_for_paste(
        &mut self,
        from: &[OwnProfile],
        copied: &mut [(crate::Object, Option<crate::Recipe>)],
    ) {
        let used: Vec<u64> = copied
            .iter()
            .filter_map(|(object, _)| own_profile_of(object))
            .collect();
        let map = self.adopt_own_profiles(from, &used);
        for (object, _) in copied.iter_mut() {
            if let (Some(old), crate::Shape::Opo(opo)) = (own_profile_of(object), &mut object.shape)
            {
                opo.own_profile = map.get(&old).copied();
            }
        }
    }
}

impl OwnProfile {
    /// The profile's area in square millimetres: its outline less its holes. A loop that cannot be
    /// measured counts as no area; a picked curve is checked before it is stored, so this does not
    /// happen for a stored profile.
    #[must_use]
    pub fn area_mm2(&self) -> f64 {
        let area = |c: &ProfileCurve| c.area().unwrap_or(0.0);
        area(&self.outline) - self.holes.iter().map(area).sum::<f64>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opo::OpoObject;

    /// A closed polyline through `points`, in millimetres.
    fn loop_of(points: &[[f64; 2]]) -> ProfileCurve {
        ProfileCurve::from_points(points, true).unwrap()
    }

    /// A 300 x 300 mm square outline with no holes, based at its centre.
    fn square() -> (ProfileCurve, Vec<ProfileCurve>, [f64; 2]) {
        (
            loop_of(&[[0.0, 0.0], [300.0, 0.0], [300.0, 300.0], [0.0, 300.0]]),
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
    fn an_unused_profile_is_removed_and_undo_brings_it_back() {
        let mut doc = Document::default();
        let (outline, holes, base) = square();
        let id = doc.add_own_profile("Panel", outline, holes, base).unwrap();
        assert_eq!(doc.own_profile_members(id), 0);
        assert_eq!(doc.delete_own_profile(id), Ok(true));
        assert!(doc.own_profile(id).is_none());
        assert!(doc.undo());
        assert!(
            doc.own_profile(id).is_some(),
            "undo brings the unused profile back"
        );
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
        let triangle = loop_of(&[[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]]);
        assert!(doc.set_own_profile_shape(id, triangle.clone(), Vec::new(), [0.0, 0.0]));
        assert_eq!(doc.own_profile(id).unwrap().outline, triangle);
        assert!(doc.undo());
        assert_eq!(doc.own_profile(id).unwrap().outline.ring().len(), 4);
    }

    #[test]
    fn a_circle_is_kept_as_a_circle_and_is_round() {
        // A circle of radius 100 mm, so the area is pi x 100 x 100 = 31 415.9 mm2 and a column of
        // it 3 000 mm long is pi x 100^2 x 3000 = 94 247 780 mm3.
        let circle =
            ProfileCurve::new(curva_kernel::Curve::circle([0.0, 0.0, 0.0], 100.0).unwrap())
                .unwrap();
        assert!(matches!(circle.curve(), curva_kernel::Curve::Circle { .. }));
        assert!(circle.closed().unwrap());
        let expected = std::f64::consts::PI * 100.0 * 100.0;
        assert!((circle.area().unwrap() - expected).abs() / expected < 1e-4);
    }

    #[test]
    fn an_old_record_of_points_is_read_back_as_a_closed_polyline() {
        let text = r#"{"id":1,"name":"Old","outline":[[0,0],[10,0],[10,10]],"base":[0,0]}"#;
        let profile: OwnProfile = serde_json::from_str(text).unwrap();
        assert!(profile.outline.closed().unwrap());
        assert_eq!(profile.outline.ring().len(), 3);
    }
}

#[cfg(test)]
mod adopt_tests {
    use super::*;

    fn profile(id: u64, name: &str, side: f64) -> OwnProfile {
        OwnProfile {
            id,
            name: name.to_owned(),
            outline: crate::ProfileCurve::from_points(
                &[[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]],
                true,
            )
            .expect("a square"),
            holes: Vec::new(),
            base: [side / 2.0, side / 2.0],
        }
    }

    #[test]
    fn the_same_name_and_outline_is_reused() {
        let mut doc = Document::default();
        let here = doc
            .add_own_profile(
                "Panel",
                profile(0, "Panel", 300.0).outline,
                Vec::new(),
                [0.0, 0.0],
            )
            .unwrap();
        let copied = vec![profile(7, "panel", 300.0)];
        let map = doc.adopt_own_profiles(&copied, &[7]);
        assert_eq!(map.get(&7), Some(&here));
        assert_eq!(doc.own_profiles().len(), 1);
    }

    #[test]
    fn the_same_name_with_another_outline_is_added_as_name_2() {
        let mut doc = Document::default();
        doc.add_own_profile(
            "Panel",
            profile(0, "Panel", 300.0).outline,
            Vec::new(),
            [0.0, 0.0],
        )
        .unwrap();
        let copied = vec![profile(7, "Panel", 200.0)];
        let map = doc.adopt_own_profiles(&copied, &[7]);
        let new = doc.own_profile(map[&7]).expect("added");
        assert_eq!(new.name, "Panel 2");
        assert_eq!(doc.own_profiles().len(), 2);
    }

    #[test]
    fn a_new_profile_gets_a_new_id_and_members_name_it() {
        let mut doc = Document::default();
        let copied = vec![profile(7, "Beam", 100.0)];
        let map = doc.adopt_own_profiles(&copied, &[7, 7]);
        assert_eq!(map.len(), 1);
        assert_eq!(doc.own_profiles().len(), 1);
        assert_eq!(doc.own_profiles()[0].id, map[&7]);
    }
}

#[cfg(test)]
mod file_text_tests {
    use super::*;

    #[test]
    fn the_profiles_of_a_file_come_back_with_their_ids() {
        let square = vec![[0.0, 0.0], [300.0, 0.0], [300.0, 300.0], [0.0, 300.0]];
        let kept = vec![OwnProfile {
            id: 3,
            name: "Panel".to_owned(),
            outline: crate::ProfileCurve::from_points(&square, true).expect("a square"),
            holes: Vec::new(),
            base: [150.0, 150.0],
        }];
        let text = file_text(&kept).expect("one profile");
        assert_eq!(from_file_text(&text), Some(kept));
        assert_eq!(file_text(&[]), None);
    }
}

/// A loop mirrored across the profile's vertical axis: each point's x changes sign, and the order
/// is reversed so the loop keeps its turn. A closing point that repeats the first is dropped first.
#[must_use]
pub fn mirrored_outline(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut open = points.to_vec();
    if open.len() > 1 && open.first() == open.last() {
        open.pop();
    }
    open.iter().rev().map(|p| [-p[0], p[1]]).collect()
}

/// Whether two loops have the same corners, in any order.
fn same_loop(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    let near =
        |p: &[f64; 2], q: &[f64; 2]| (p[0] - q[0]).abs() < 1e-6 && (p[1] - q[1]).abs() < 1e-6;
    a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| near(p, q)))
}

impl Document {
    /// The profile a member uses after a mirror: the same profile when it is its own mirror image,
    /// else a profile named after it with the mirrored outline, made once and reused. The original
    /// stays as it was, so members that share it do not change. `None` if it cannot be made.
    pub fn mirrored_profile(&mut self, id: u64) -> Option<u64> {
        let profile = self.own_profile(id)?.clone();
        let outline_points = profile.outline.ring();
        let outline = mirrored_outline(&outline_points);
        let hole_points: Vec<Vec<[f64; 2]>> = profile.holes.iter().map(|h| h.ring()).collect();
        let holes: Vec<Vec<[f64; 2]>> = hole_points.iter().map(|h| mirrored_outline(h)).collect();
        let symmetric = same_loop(&outline, &outline_points)
            && holes.iter().zip(&hole_points).all(|(m, h)| same_loop(m, h));
        if symmetric {
            return Some(id);
        }
        // A profile already with this outline, the mirror image of this one, is reused whichever
        // way it was made, so mirroring twice gives the original back.
        let is_mirror = |p: &OwnProfile| {
            same_loop(&outline, &p.outline.ring())
                && p.holes.len() == holes.len()
                && p.holes
                    .iter()
                    .zip(&holes)
                    .all(|(h, m)| same_loop(m, &h.ring()))
        };
        if let Some(existing) = self.own_profiles().iter().find(|p| is_mirror(p)) {
            return Some(existing.id);
        }
        let name = format!("{} mirrored", profile.name);
        let outline = ProfileCurve::from_points(&outline, true).ok()?;
        let holes = holes
            .iter()
            .map(|h| ProfileCurve::from_points(h, true))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        self.add_own_profile(&name, outline, holes, [-profile.base[0], profile.base[1]])
            .ok()
    }
}

#[cfg(test)]
mod mirror_tests {
    use super::mirrored_outline;

    #[test]
    fn an_l_outline_mirrors_to_its_corners_by_hand_and_mirrors_back() {
        // The L of 300 × 50 and 50 × 300 mm, corners in order. Reversed, with x negated:
        let l = [
            [0.0, 0.0],
            [300.0, 0.0],
            [300.0, 50.0],
            [50.0, 50.0],
            [50.0, 300.0],
            [0.0, 300.0],
        ];
        assert_eq!(
            mirrored_outline(&l),
            vec![
                [0.0, 300.0],
                [-50.0, 300.0],
                [-50.0, 50.0],
                [-300.0, 50.0],
                [-300.0, 0.0],
                [0.0, 0.0]
            ]
        );
        assert_eq!(mirrored_outline(&mirrored_outline(&l)), l.to_vec());
    }
}

#[cfg(test)]
mod mirror_transform_tests {
    use crate::Document;
    use crate::opo::{OpoObject, PATH};
    use crate::profile_curve::ProfileCurve;
    use curva_kernel::Similarity;

    #[test]
    fn mirroring_a_member_gives_it_the_mirrored_profile_and_its_roll_back_on_a_second_mirror() {
        let mut doc = Document::default();
        let l = ProfileCurve::from_points(
            &[
                [0.0, 0.0],
                [300.0, 0.0],
                [300.0, 50.0],
                [50.0, 50.0],
                [50.0, 300.0],
                [0.0, 300.0],
            ],
            true,
        )
        .expect("an L");
        let original = doc
            .add_own_profile("L", l, Vec::new(), [25.0, 25.0])
            .expect("a name");
        let mut column =
            OpoObject::new("IfcColumn").with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]]);
        column.own_profile = Some(original);
        column.values.insert("roll".into(), serde_json::json!(30.0));
        let id = doc.add_opo(column);
        let mirror = Similarity::mirror([0.0; 3], [1.0, 0.0, 0.0]);

        doc.transform(&[id], &mirror);
        let once = doc.opo_object(id).expect("the column").clone();
        let mirrored = once.own_profile.expect("a profile");
        assert_ne!(mirrored, original, "the L is not its own mirror image");
        assert_eq!(
            doc.own_profile(mirrored).map(|p| p.name.as_str()),
            Some("L mirrored")
        );
        assert_eq!(
            once.values.get("roll").and_then(|v| v.as_f64()),
            Some(-30.0)
        );
        // The original profile is unchanged, so members that share it do not move.
        assert!(doc.own_profile(original).is_some());

        doc.transform(&[id], &mirror);
        let twice = doc.opo_object(id).expect("the column").clone();
        assert_eq!(
            twice.own_profile,
            Some(original),
            "a second mirror gives the original back"
        );
        assert_eq!(
            twice.values.get("roll").and_then(|v| v.as_f64()),
            Some(30.0)
        );
    }
}

#[cfg(test)]
mod mirror_sloped_tests {
    use crate::Document;
    use crate::opo::{OpoObject, PATH};
    use crate::profile_curve::ProfileCurve;
    use curva_kernel::Similarity;

    #[test]
    fn a_sloped_l_beam_mirrors_its_path_profile_justification_and_roll_by_hand() {
        let mut doc = Document::default();
        let l = ProfileCurve::from_points(
            &[
                [0.0, 0.0],
                [300.0, 0.0],
                [300.0, 50.0],
                [50.0, 50.0],
                [50.0, 300.0],
                [0.0, 300.0],
            ],
            true,
        )
        .expect("an L");
        let original = doc
            .add_own_profile("L", l, Vec::new(), [0.0, 0.0])
            .expect("a name");
        let mut beam = OpoObject::new("IfcBeam")
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 3000.0]]);
        beam.own_profile = Some(original);
        beam.values
            .insert("justification_h".into(), serde_json::json!("left"));
        beam.values.insert("roll".into(), serde_json::json!(20.0));
        let id = doc.add_opo(beam);

        // A mirror across the plane x = 0, a vertical plane.
        doc.transform(&[id], &Similarity::mirror([0.0; 3], [1.0, 0.0, 0.0]));
        let mirrored = doc.opo_object(id).expect("the beam").clone();

        // The sloped path reflects: its high end goes to x = -3000, z unchanged.
        assert_eq!(
            mirrored.inputs.get(PATH).expect("a path"),
            &vec![[0.0, 0.0, 0.0], [-3000.0, 0.0, 3000.0]]
        );
        // The L's outline, by hand: x negated, order reversed (see mirror_tests).
        let profile = mirrored.own_profile.expect("a profile");
        assert_ne!(profile, original);
        let ring = doc
            .own_profile(profile)
            .expect("the mirrored profile")
            .outline
            .ring();
        assert!(ring.contains(&[-50.0, 300.0]) && ring.contains(&[-300.0, 0.0]));
        // Left becomes right; the roll turns the other way.
        assert_eq!(
            mirrored
                .values
                .get("justification_h")
                .and_then(|v| v.as_str()),
            Some("right")
        );
        assert_eq!(
            mirrored.values.get("roll").and_then(|v| v.as_f64()),
            Some(-20.0)
        );
    }
}
