//! User aliases: a short name typed in place of a command, or of a whole macro (see `macro_text`).
//! Names are case-insensitive, have no spaces, and never take the name of a command. As text, each
//! alias is one line, `name = expansion`, with a line break in a macro written as ` | `. Plain
//! functions: the app keeps the map with the settings.

use std::collections::BTreeMap;

/// Why an alias was not set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The name is empty or has a space in it.
    BadName,
    /// The expansion is empty.
    EmptyExpansion,
    /// The name is a command's own name or short name.
    Taken,
}

/// The aliases, by name in lower case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Aliases {
    map: BTreeMap<String, String>,
}

impl Aliases {
    /// The aliases from a saved map, as kept in the settings.
    #[must_use]
    pub fn from_map(map: &BTreeMap<String, String>) -> Self {
        Self { map: map.clone() }
    }

    /// The aliases as the settings keep them.
    #[must_use]
    pub fn to_map(&self) -> BTreeMap<String, String> {
        self.map.clone()
    }

    /// Sets an alias. `taken` says whether a name is already a command's; such a name is refused.
    ///
    /// # Errors
    /// The name or the expansion is empty or badly formed, or the name is taken.
    pub fn set(
        &mut self,
        name: &str,
        expansion: &str,
        taken: impl Fn(&str) -> bool,
    ) -> Result<(), Refused> {
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err(Refused::BadName);
        }
        if taken(name) {
            return Err(Refused::Taken);
        }
        let expansion = expansion.trim();
        if expansion.is_empty() {
            return Err(Refused::EmptyExpansion);
        }
        self.map.insert(name.to_lowercase(), expansion.to_owned());
        Ok(())
    }

    /// Takes an alias away, if there is one.
    pub fn remove(&mut self, name: &str) {
        self.map.remove(&name.trim().to_lowercase());
    }

    /// What a typed line runs as, when it is an alias: its expansion, with line breaks.
    #[must_use]
    pub fn expand(&self, typed: &str) -> Option<&str> {
        self.map
            .get(&typed.trim().to_lowercase())
            .map(String::as_str)
    }

    /// The aliases as text, one per line, sorted by name.
    #[must_use]
    pub fn to_text(&self) -> String {
        self.map
            .iter()
            .map(|(name, expansion)| format!("{name} = {}\n", expansion.replace('\n', " | ")))
            .collect()
    }

    /// Reads aliases from text as `to_text` writes them. Returns them with the lines that were
    /// not read, so the person can see what was left out.
    #[must_use]
    pub fn from_text(text: &str, taken: impl Fn(&str) -> bool) -> (Self, Vec<String>) {
        let mut aliases = Self::default();
        let mut skipped = Vec::new();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let read = line.split_once('=').and_then(|(name, expansion)| {
                let expansion = expansion.trim().replace(" | ", "\n");
                aliases.set(name, &expansion, &taken).ok()
            });
            if read.is_none() {
                skipped.push(line.to_owned());
            }
        }
        (aliases, skipped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn free(_: &str) -> bool {
        false
    }

    #[test]
    fn an_alias_is_found_whatever_the_case_of_the_typed_name() {
        let mut aliases = Aliases::default();
        aliases.set("Z", "Zoom", free).unwrap();
        assert_eq!(aliases.expand("z"), Some("Zoom"));
        assert_eq!(aliases.expand(" Z "), Some("Zoom"));
        aliases.remove("z");
        assert_eq!(aliases.expand("z"), None);
    }

    #[test]
    fn a_command_name_or_a_name_with_a_space_is_refused() {
        let mut aliases = Aliases::default();
        assert_eq!(
            aliases.set("Line", "Circle", |n| n == "Line"),
            Err(Refused::Taken)
        );
        assert_eq!(
            aliases.set("Two words", "Circle", free),
            Err(Refused::BadName)
        );
        assert_eq!(aliases.set("", "Circle", free), Err(Refused::BadName));
        assert_eq!(aliases.set("C", "  ", free), Err(Refused::EmptyExpansion));
    }

    #[test]
    fn a_macro_alias_survives_the_text_form() {
        let mut aliases = Aliases::default();
        aliases
            .set("Box2", "Box 0,0 5,5 3\nEnter\nPause", free)
            .unwrap();
        let text = aliases.to_text();
        assert_eq!(text, "box2 = Box 0,0 5,5 3 | Enter | Pause\n");
        let (read, skipped) = Aliases::from_text(&text, free);
        assert_eq!(read, aliases);
        assert!(skipped.is_empty());
    }

    #[test]
    fn a_line_that_does_not_read_is_reported_and_left_out() {
        let (aliases, skipped) =
            Aliases::from_text("Z = Zoom\nno equals here\nLine = Circle\n", |n| n == "Line");
        assert_eq!(aliases.expand("z"), Some("Zoom"));
        assert_eq!(aliases.expand("line"), None);
        assert_eq!(skipped, ["no equals here", "Line = Circle"]);
    }

    #[test]
    fn the_map_round_trips_for_the_settings() {
        let mut aliases = Aliases::default();
        aliases.set("Z", "Zoom", free).unwrap();
        assert_eq!(Aliases::from_map(&aliases.to_map()), aliases);
    }
}
