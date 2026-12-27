//! Whether the model has been drawn yet.

/// Set once the model has been drawn for the first time (#1190): background repairs then use the
/// cores the opening does not need.
pub static OPENING_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
