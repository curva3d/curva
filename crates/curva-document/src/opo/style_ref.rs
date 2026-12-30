use serde::{Deserialize, Serialize};

/// The style an object takes its section from: a style's name, and the named size of that style
/// it takes, or none when it has its own numbers (`Other`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyleRef {
    /// The style, by name, within its kind.
    pub name: String,
    /// The named size of the style, or `None` for `Other`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
}
