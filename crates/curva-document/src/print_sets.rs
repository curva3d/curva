//! Print sets and file names (spec `print-panel.md` §2, steps 2 and 3, #491): whether a print
//! writes one file or one per layout, the pattern those files are named by, and the print sets
//! saved in the model. The panel itself is not here.

use crate::Document;
use serde::{Deserialize, Serialize};

/// Whether a print is one file holding all its layouts, or one file per layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Output {
    /// One file, with the layouts in order.
    #[default]
    OneFile,
    /// One file per layout, each named by the pattern.
    OnePerLayout,
}

/// The pattern the panel starts with: the project, the sheet's number, then its name.
pub const DEFAULT_PATTERN: &str = "[Proj]_[number]_[name]";

/// How a print writes its files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrintOptions {
    /// One file or one per layout.
    pub output: Output,
    /// The pattern the file names come from: `[Proj]`, `[number]` and `[name]`.
    pub name_pattern: String,
}

impl Default for PrintOptions {
    fn default() -> Self {
        Self {
            output: Output::OneFile,
            name_pattern: DEFAULT_PATTERN.to_owned(),
        }
    }
}

/// A print set: the layouts to print, in order, and how they are printed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrintSet {
    /// Its name, as the panel lists it.
    pub name: String,
    /// The ids of its layouts, in print order. A layout deleted since is left out when the set is
    /// read.
    pub layouts: Vec<u64>,
    /// How it is printed.
    #[serde(default)]
    pub options: PrintOptions,
}

/// The file name for one layout, or for a whole print with no number and an empty name: each
/// `[Proj]`, `[number]` and `[name]` in the pattern is filled in (a filled-in value is not searched
/// for tokens again), characters a file name cannot have turned into `_`, runs of `_` cut to one
/// (so a missing number leaves no double `_`), and the ends trimmed. Nothing left gives `print`.
#[must_use]
pub fn file_name(pattern: &str, project: &str, number: Option<&str>, name: &str) -> String {
    let tokens = [
        ("[Proj]", project),
        ("[number]", number.unwrap_or_default()),
        ("[name]", name),
    ];
    let mut filled = String::new();
    let mut rest = pattern;
    while !rest.is_empty() {
        match tokens.iter().find(|(token, _)| rest.starts_with(*token)) {
            Some((token, value)) => {
                filled.push_str(value);
                rest = &rest[token.len()..];
            }
            None => {
                let c = rest.chars().next().unwrap_or_default();
                filled.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    let cleaned: String = filled
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut joined = String::with_capacity(cleaned.len());
    for c in cleaned.chars() {
        if !(c == '_' && joined.ends_with('_')) {
            joined.push(c);
        }
    }
    let trimmed = joined.trim_matches(|c: char| c == '_' || c == ' ' || c == '.');
    if trimmed.is_empty() {
        "print".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// The names with a number after any that repeats an earlier one, ignoring case as Windows does:
/// `A`, `A 2`, `A 3`.
#[must_use]
pub fn unique_names(names: &[String]) -> Vec<String> {
    let mut taken = std::collections::BTreeSet::new();
    names
        .iter()
        .map(|name| {
            let unique = (1_usize..)
                .map(|n| {
                    if n == 1 {
                        name.clone()
                    } else {
                        format!("{name} {n}")
                    }
                })
                .find(|candidate| !taken.contains(&candidate.to_lowercase()))
                .unwrap_or_default();
            taken.insert(unique.to_lowercase());
            unique
        })
        .collect()
}

impl Document {
    /// The print sets saved in the model, in the order they were made.
    #[must_use]
    pub fn print_sets(&self) -> &[PrintSet] {
        &self.state.print_sets
    }

    /// The layouts of a print set that still exist, in print order. Empty if there is no set of
    /// that name.
    #[must_use]
    pub fn print_set_layouts(&self, name: &str) -> Vec<u64> {
        self.print_set_named(name).map_or_else(Vec::new, |set| {
            set.layouts
                .iter()
                .copied()
                .filter(|id| self.layout(*id).is_some())
                .collect()
        })
    }

    /// Saves a new print set of these layouts (those that exist, each once, in the order given)
    /// with these options. Returns whether it was saved: not with a blank name, nor with the name
    /// of another set (names ignore case).
    pub fn add_print_set(&mut self, name: &str, layouts: &[u64], options: PrintOptions) -> bool {
        let name = name.trim();
        if name.is_empty() || self.print_set_named(name).is_some() {
            return false;
        }
        let layouts = self.existing_layouts(layouts);
        self.state.print_sets.push(PrintSet {
            name: name.to_owned(),
            layouts,
            options,
        });
        true
    }

    /// Changes the layouts and options of a print set already made, as Save does. Returns whether
    /// there was a set of that name.
    pub fn set_print_set(&mut self, name: &str, layouts: &[u64], options: PrintOptions) -> bool {
        let layouts = self.existing_layouts(layouts);
        let Some(set) = self
            .state
            .print_sets
            .iter_mut()
            .find(|set| set.name.eq_ignore_ascii_case(name.trim()))
        else {
            return false;
        };
        set.layouts = layouts;
        set.options = options;
        true
    }

    /// Renames a print set. Returns whether it could: not to a blank name, nor to another set's
    /// name.
    pub fn rename_print_set(&mut self, from: &str, to: &str) -> bool {
        let to = to.trim();
        let Some(index) = self
            .state
            .print_sets
            .iter()
            .position(|set| set.name.eq_ignore_ascii_case(from.trim()))
        else {
            return false;
        };
        let clash = self
            .state
            .print_sets
            .iter()
            .enumerate()
            .any(|(i, set)| i != index && set.name.eq_ignore_ascii_case(to));
        if to.is_empty() || clash {
            return false;
        }
        to.clone_into(&mut self.state.print_sets[index].name);
        true
    }

    /// Deletes a print set. Returns whether there was one of that name.
    pub fn delete_print_set(&mut self, name: &str) -> bool {
        let before = self.state.print_sets.len();
        self.state
            .print_sets
            .retain(|set| !set.name.eq_ignore_ascii_case(name.trim()));
        self.state.print_sets.len() != before
    }

    /// The layouts among these that exist, each once, in the order given.
    fn existing_layouts(&self, layouts: &[u64]) -> Vec<u64> {
        let mut kept: Vec<u64> = Vec::new();
        for id in layouts {
            if self.layout(*id).is_some() && !kept.contains(id) {
                kept.push(*id);
            }
        }
        kept
    }

    fn print_set_named(&self, name: &str) -> Option<&PrintSet> {
        self.state
            .print_sets
            .iter()
            .find(|set| set.name.eq_ignore_ascii_case(name.trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::PaperUnit;

    fn two_sheets() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let first = doc.add_layout_sized(
            "Ground floor".to_owned(),
            [420.0, 297.0],
            PaperUnit::Millimetres,
        );
        let second = doc.add_layout_sized(
            "Sections".to_owned(),
            [420.0, 297.0],
            PaperUnit::Millimetres,
        );
        (doc, first, second)
    }

    #[test]
    fn the_file_name_fills_the_pattern_and_leaves_out_what_is_missing() {
        assert_eq!(
            file_name(DEFAULT_PATTERN, "Client", Some("A-101"), "Ground floor"),
            "Client_A-101_Ground floor"
        );
        assert_eq!(
            file_name(DEFAULT_PATTERN, "Client", None, "Ground floor"),
            "Client_Ground floor"
        );
        assert_eq!(file_name("[name]", "Client", None, ""), "print");
    }

    #[test]
    fn a_file_name_has_no_character_a_file_cannot_have_and_a_value_is_not_filled_again() {
        assert_eq!(
            file_name("[name]", "P", Some("1"), "Plan / 1:100"),
            "Plan _ 1_100"
        );
        assert_eq!(file_name("[name]", "P", None, "[number]"), "[number]");
        assert_eq!(
            file_name("[Proj]", "Office [name]", None, "x"),
            "Office [name]"
        );
    }

    #[test]
    fn repeated_names_get_a_number_after_the_first_ignoring_case() {
        let names = [
            "A".to_owned(),
            "a".to_owned(),
            "B".to_owned(),
            "A".to_owned(),
        ];
        assert_eq!(unique_names(&names), ["A", "a 2", "B", "A 3"]);
    }

    #[test]
    fn a_print_set_keeps_its_layouts_in_order_once_each_and_drops_a_deleted_one_when_read() {
        let (mut doc, first, second) = two_sheets();
        assert!(doc.add_print_set(
            "Licensing",
            &[second, first, 999, second],
            PrintOptions::default()
        ));
        assert_eq!(doc.print_sets()[0].layouts, [second, first]);
        assert_eq!(doc.print_set_layouts("licensing"), [second, first]);
        doc.delete_layout(first);
        assert_eq!(doc.print_set_layouts("Licensing"), [second]);
        assert!(doc.print_set_layouts("Missing").is_empty());
    }

    #[test]
    fn print_set_names_are_kept_clear_of_each_other_and_of_blank_names() {
        let (mut doc, first, _) = two_sheets();
        assert!(!doc.add_print_set("   ", &[first], PrintOptions::default()));
        assert!(doc.add_print_set("  Licensing  ", &[first], PrintOptions::default()));
        assert!(!doc.add_print_set("licensing", &[first], PrintOptions::default()));
        assert!(doc.add_print_set("Client", &[first], PrintOptions::default()));
        assert!(!doc.rename_print_set("Licensing", "Client"));
        assert!(doc.rename_print_set("Licensing", "LICENSING"));
        assert_eq!(doc.print_sets()[0].name, "LICENSING");
        assert!(doc.delete_print_set("client"));
        assert!(!doc.delete_print_set("Client"));
        assert_eq!(doc.print_sets().len(), 1);
    }

    #[test]
    fn a_print_set_can_be_changed_and_prints_one_file_with_the_default_pattern_at_first() {
        let (mut doc, first, second) = two_sheets();
        assert_eq!(PrintOptions::default().output, Output::OneFile);
        assert_eq!(PrintOptions::default().name_pattern, DEFAULT_PATTERN);
        assert!(doc.add_print_set("Plans", &[first], PrintOptions::default()));
        let per_layout = PrintOptions {
            output: Output::OnePerLayout,
            name_pattern: "[number] [name]".to_owned(),
        };
        assert!(doc.set_print_set("plans", &[first, second], per_layout.clone()));
        assert_eq!(doc.print_sets()[0].layouts, [first, second]);
        assert_eq!(doc.print_sets()[0].options, per_layout);
        assert!(!doc.set_print_set("Missing", &[first], PrintOptions::default()));
    }

    #[test]
    fn print_sets_are_saved_with_the_model_and_come_back_as_they_were() {
        let (mut doc, first, second) = two_sheets();
        doc.add_print_set("Licensing", &[second, first], PrintOptions::default());
        let folder = std::env::temp_dir().join(format!("curva-print-sets-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("sets.curva");
        doc.save(&path).unwrap();
        let opened = Document::open(&path).unwrap();
        assert_eq!(opened.print_sets(), doc.print_sets());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
