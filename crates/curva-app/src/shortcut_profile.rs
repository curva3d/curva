//! A shortcut profile as a file (#489, step 3): its keys and its mouse drags, as JSON. Export
//! writes it and Import reads it back. A section the file leaves out is Curva's own.

use crate::keymap::{self, KeyRule};
use crate::navigation::{self, Rule};
use serde::{Deserialize, Serialize};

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
}
