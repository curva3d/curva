//! A shortcut profile as a file (#489, step 3): its keys and its mouse drags, as JSON. Export
//! writes it and Import reads it back. A section the file leaves out is Curva's own.
//!
//! Settings → Shortcuts also keeps a list of named profiles (step 3, second part): Curva's own
//! built-in profile and the ones the user makes, duplicates or renames ([`Profiles`]). The profile
//! in use holds its keys and drags in the settings' own `keys` and `navigation` fields, so every
//! other part of Curva reads them where it always did.

use crate::keymap::{self, KeyRule};
use crate::navigation::{self, Rule};
use serde::{Deserialize, Serialize};

/// The name of Curva's own built-in profile: always in the list, and never renamed or removed.
pub const CURVA: &str = "Curva";

/// The keys and the drags that make up a profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub keys: Vec<KeyRule>,
    pub navigation: Vec<Rule>,
}

impl Default for Profile {
    /// Curva's own profile: the keys and drags Curva had before profiles.
    fn default() -> Self {
        Self {
            keys: keymap::curva_keys(),
            navigation: navigation::curva_rules(),
        }
    }
}

/// The profile as the text a file holds.
pub fn to_json(profile: &Profile) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(profile)
}

/// The profile a file's text holds, or the error when the text is not a profile.
pub fn from_json(text: &str) -> Result<Profile, serde_json::Error> {
    serde_json::from_str(text)
}

/// A profile the user has kept: the name they gave it and what it holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedProfile {
    /// What the user calls it.
    pub name: String,
    /// Its keys and mouse drags.
    pub profile: Profile,
}

/// The profiles Settings → Shortcuts offers: the built-in Curva profile and the user's own, and
/// which of them is in use.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profiles {
    /// The name of the profile in use: [`CURVA`] or one of `own`'s names.
    pub active: String,
    /// The user's own profiles, in the order they were made.
    pub own: Vec<NamedProfile>,
}

impl Default for Profiles {
    fn default() -> Self {
        Self {
            active: CURVA.to_owned(),
            own: Vec::new(),
        }
    }
}

/// Why a profile could not be renamed or switched to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileError {
    /// Curva's own profile is built in: it has no new name and cannot be switched away from by
    /// renaming.
    BuiltIn,
    /// The name is empty.
    Empty,
    /// Another profile already goes by that name.
    Used,
    /// No profile goes by that name.
    Unknown,
}

impl Profiles {
    /// The name of the profile in use, the built-in one when the field is empty.
    #[must_use]
    pub fn active_name(&self) -> &str {
        if self.active.is_empty() {
            CURVA
        } else {
            &self.active
        }
    }

    /// Whether `name` is one of the user's own profiles.
    #[must_use]
    pub fn is_own(&self, name: &str) -> bool {
        self.own.iter().any(|named| named.name == name)
    }

    /// Every profile's name, the built-in Curva first.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        std::iter::once(CURVA.to_owned())
            .chain(self.own.iter().map(|named| named.name.clone()))
            .collect()
    }

    /// What the profile called `name` holds, or `None` when no profile goes by that name.
    #[must_use]
    pub fn stored(&self, name: &str) -> Option<Profile> {
        if name == CURVA {
            return Some(Profile::default());
        }
        self.own
            .iter()
            .find(|named| named.name == name)
            .map(|named| named.profile.clone())
    }

    /// Puts `current` into the profile in use (when that is one of the user's own), then switches
    /// to `to` and gives back what `to` holds.
    ///
    /// # Errors
    /// [`ProfileError::Unknown`] when no profile goes by `to`.
    pub fn switch(&mut self, current: Profile, to: &str) -> Result<Profile, ProfileError> {
        let next = self.stored(to).ok_or(ProfileError::Unknown)?;
        self.keep(current);
        self.active = to.to_owned();
        Ok(next)
    }

    /// Saves `current` as what the profile in use holds, when that is one of the user's own; the
    /// built-in Curva profile always keeps its own defaults.
    pub fn keep(&mut self, current: Profile) {
        let active = self.active_name().to_owned();
        if let Some(named) = self.own.iter_mut().find(|named| named.name == active) {
            named.profile = current;
        }
    }

    /// Copies `current` into a new profile whose name starts from `wanted` (a free numbered name
    /// when that one is taken), makes it the profile in use, and gives its name.
    pub fn duplicate(&mut self, current: Profile, wanted: &str) -> String {
        let wanted = wanted.trim();
        let wanted = if wanted.is_empty() { CURVA } else { wanted };
        let mut name = wanted.to_owned();
        let mut number = 2;
        while name == CURVA || self.is_own(&name) {
            name = format!("{wanted} {number}");
            number += 1;
        }
        self.own.push(NamedProfile {
            name: name.clone(),
            profile: current,
        });
        self.active = name.clone();
        name
    }

    /// Renames the user's own profile in use to `to`, and gives its new name.
    ///
    /// # Errors
    /// [`ProfileError::Empty`] for a blank name, [`ProfileError::BuiltIn`] when Curva's own
    /// profile is in use or `to` is its name, and [`ProfileError::Used`] when another profile
    /// already has the name.
    pub fn rename(&mut self, to: &str) -> Result<String, ProfileError> {
        let name = to.trim();
        if name.is_empty() {
            return Err(ProfileError::Empty);
        }
        if name == CURVA {
            return Err(ProfileError::BuiltIn);
        }
        let from = self.active_name().to_owned();
        if from == CURVA {
            return Err(ProfileError::BuiltIn);
        }
        if name != from && self.is_own(name) {
            return Err(ProfileError::Used);
        }
        if let Some(named) = self.own.iter_mut().find(|named| named.name == from) {
            named.name = name.to_owned();
        }
        self.active = name.to_owned();
        Ok(name.to_owned())
    }

    /// Puts `active` back on the built-in profile when it names none that exists, as an older or
    /// hand-edited settings file might.
    pub fn settle(&mut self) {
        let active = self.active_name().to_owned();
        if active != CURVA && !self.is_own(&active) {
            self.active = CURVA.to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_survives_export_and_import() {
        let mut profile = Profile::default();
        profile.keys.truncate(3);
        profile.navigation.pop();
        let text = to_json(&profile).unwrap();
        assert_eq!(from_json(&text).unwrap(), profile);
    }

    #[test]
    fn a_file_without_a_section_keeps_curvas_for_it() {
        let keys_only = from_json(r#"{"keys": []}"#).unwrap();
        assert!(keys_only.keys.is_empty());
        assert_eq!(keys_only.navigation, navigation::curva_rules());
        assert_eq!(from_json("{}").unwrap(), Profile::default());
    }

    #[test]
    fn text_that_is_not_a_profile_is_refused() {
        assert!(from_json("not a profile").is_err());
    }

    #[test]
    fn switching_profiles_keeps_both_sides() {
        let mut profiles = Profiles::default();
        assert_eq!(profiles.active_name(), CURVA);
        let mut edited = Profile::default();
        edited.keys.truncate(3);
        edited.navigation.pop();
        let copy = profiles.duplicate(edited.clone(), "Curva copy");
        assert_eq!(copy, "Curva copy");
        assert_eq!(profiles.active_name(), "Curva copy");
        // Back to Curva's own: its defaults, while the copy keeps the edits.
        let back = profiles.switch(edited.clone(), CURVA).unwrap();
        assert_eq!(back, Profile::default());
        assert_eq!(profiles.stored("Curva copy"), Some(edited.clone()));
        let again = profiles.switch(Profile::default(), "Curva copy").unwrap();
        assert_eq!(again, edited);
        // Keeping an edited copy in place leaves it stored as it is.
        let mut changed = edited.clone();
        changed.keys.clear();
        profiles.keep(changed.clone());
        assert_eq!(profiles.stored("Curva copy"), Some(changed));
        assert_eq!(profiles.stored("nope"), None);
        assert_eq!(
            profiles.switch(Profile::default(), "nope"),
            Err(ProfileError::Unknown)
        );
    }

    #[test]
    fn a_copy_gets_a_free_numbered_name() {
        let mut profiles = Profiles::default();
        let base = Profile::default();
        assert_eq!(profiles.duplicate(base.clone(), "Curva copy"), "Curva copy");
        assert_eq!(
            profiles.duplicate(base.clone(), "Curva copy"),
            "Curva copy 2"
        );
        // A copy cannot be called Curva itself.
        assert_eq!(profiles.duplicate(base, "Curva"), "Curva 2");
        assert_eq!(
            profiles.names(),
            vec![CURVA, "Curva copy", "Curva copy 2", "Curva 2"]
        );
    }

    #[test]
    fn renaming_refuses_a_blank_built_in_or_taken_name() {
        let mut profiles = Profiles::default();
        assert_eq!(profiles.rename("Mine"), Err(ProfileError::BuiltIn));
        profiles.duplicate(Profile::default(), "Curva copy");
        assert_eq!(profiles.rename("  "), Err(ProfileError::Empty));
        assert_eq!(profiles.rename("Curva"), Err(ProfileError::BuiltIn));
        assert_eq!(profiles.rename("Mine"), Ok("Mine".to_owned()));
        assert_eq!(profiles.active_name(), "Mine");
        assert!(profiles.is_own("Mine"));
        profiles.duplicate(Profile::default(), "Mine copy");
        assert_eq!(profiles.rename("Mine"), Err(ProfileError::Used));
        // Keeping its own name is allowed.
        assert_eq!(profiles.rename("Mine copy"), Ok("Mine copy".to_owned()));
        // Renaming onto the other profile's name is refused.
        profiles.switch(Profile::default(), "Mine").unwrap();
        assert_eq!(profiles.rename("Mine copy"), Err(ProfileError::Used));
    }

    #[test]
    fn an_unknown_active_profile_falls_back_to_curva() {
        let mut profiles: Profiles =
            serde_json::from_str(r#"{"active": "Gone", "own": []}"#).unwrap();
        assert_eq!(profiles.active_name(), "Gone");
        profiles.settle();
        assert_eq!(profiles.active_name(), CURVA);
    }
}
