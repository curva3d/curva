//! Lengths a command keeps for its next run, in the model's unit and in millimetres underneath.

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
}
