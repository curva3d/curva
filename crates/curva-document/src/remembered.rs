//! Values and names that commands keep for their next runs, such as the last distance typed.

use crate::Document;

impl Document {
    /// A value a command kept from an earlier run.
    #[must_use]
    pub fn remembered(&self, key: &str) -> Option<f64> {
        self.remembered.get(key).copied()
    }

    /// Keeps a value for later runs of a command.
    pub fn remember(&mut self, key: &str, value: f64) {
        self.remembered.insert(key.to_owned(), value);
    }

    /// A name kept for later runs of a command, such as a chosen hatch pattern.
    #[must_use]
    pub fn remembered_text(&self, key: &str) -> Option<&str> {
        self.remembered_text.get(key).map(String::as_str)
    }

    /// Keeps a name for later runs of a command.
    pub fn remember_text(&mut self, key: &str, value: &str) {
        self.remembered_text
            .insert(key.to_owned(), value.to_owned());
    }
}
