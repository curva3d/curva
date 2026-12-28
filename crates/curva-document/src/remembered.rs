//! Values a command remembers for the next run: numbers, lengths, areas and text, by key.
//! Split out of `lib.rs` to keep that file under the size limit.

use super::*;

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

    /// A length kept for later runs, in the model's unit: the kept value is in millimetres, so
    /// a length typed in a millimetre model reads back as the same size in a metre model.
    #[must_use]
    pub fn remembered_length(&self, key: &str) -> Option<f64> {
        self.remembered(key)
            .map(|millimetres| millimetres / self.state().unit.millimetres())
    }

    /// Keeps a length given in the model's unit, as millimetres, for later runs (see
    /// [`Document::remembered_length`]).
    pub fn remember_length(&mut self, key: &str, value: f64) {
        self.remember(key, value * self.state().unit.millimetres());
    }

    /// An area kept for later runs, in the model's unit squared: the kept value is in square
    /// millimetres, so an area typed in a metre model reads back as the same size in millimetres.
    #[must_use]
    pub fn remembered_area(&self, key: &str) -> Option<f64> {
        let per_unit = self.state().unit.millimetres();
        self.remembered(key)
            .map(|square_mm| square_mm / (per_unit * per_unit))
    }

    /// Keeps an area given in the model's unit squared, as square millimetres, for later runs
    /// (see [`Document::remembered_area`]).
    pub fn remember_area(&mut self, key: &str, value: f64) {
        let per_unit = self.state().unit.millimetres();
        self.remember(key, value * per_unit * per_unit);
    }

    /// A name kept for later runs of a command, such as a chosen hatch pattern.
    #[must_use]
    pub fn remembered_text(&self, key: &str) -> Option<&str> {
        self.remembered_text.get(key).map(String::as_str)
    }

    /// Drops a value kept for later runs of a command, as if it had never been kept.
    pub fn forget(&mut self, key: &str) {
        self.remembered.remove(key);
    }

    /// Keeps a name for later runs of a command.
    pub fn remember_text(&mut self, key: &str, value: &str) {
        self.remembered_text
            .insert(key.to_owned(), value.to_owned());
    }
}
