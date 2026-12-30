//! The format of a saved model file: its contents and the names it is kept under.

use serde::{Deserialize, Serialize};

use crate::style;
use crate::{SavedCPlane, SavedView, State};

/// Marks files of this early format, so a later Curva can recognise and convert them.
pub(crate) const FORMAT: &str = "curva-first-slice";
/// The entry inside a `.curva` package that holds the model.
pub(crate) const MODEL_ENTRY: &str = "model.json";

#[derive(Serialize, Deserialize)]
pub(crate) struct FileContents {
    pub(crate) format: String,
    /// The version of the format, which `migrate` brings older files up to.
    pub(crate) version: u64,
    pub(crate) state: State,
    pub(crate) views: Vec<SavedView>,
    pub(crate) cplanes: Vec<SavedCPlane>,
    /// The model's own styles, each as its `.curvastyle` text; none in files saved before
    /// styles were kept.
    #[serde(default, with = "style::kept::as_text")]
    pub(crate) styles: Vec<style::ViewStyle>,
}
