//! What OPO keeps of an object it cannot read: kept as it was, and written back with it.

use super::*;

/// An OPO object as another file keeps it, beside the instance of its built copy that the file
/// shows: other programs see the object's solids and curves, and Curva reads the object back
/// (#988). It holds what the object is built from, the key its copy is kept under, and its wall,
/// named by the file's own id for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// The key its built copy is kept under.
    pub key: String,
    /// Its wall's id in the file, when the wall went into the file too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<String>,
    /// The object, without its built copy or its wall's number in the model. Its placement is
    /// where the copy sat when the file was written, so a move made in another program shows
    /// against it.
    pub object: OpoObject,
}

impl Kept {
    /// What a file keeps of `object`, whose built copy is kept under `key`, with its wall's id in
    /// the file.
    #[must_use]
    pub fn of(object: &OpoObject, key: &str, wall: Option<String>) -> Self {
        let mut object = object.clone();
        object.built = None;
        object.built_from = 0;
        if let Some(host) = &mut object.host {
            host.wall = 0;
        }
        Self {
            key: key.to_owned(),
            wall,
            object,
        }
    }

    /// As user text.
    #[must_use]
    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Read back from user text; `None` when the text is not one.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// The object again, shown by its built copy `definition` at `placement`, in the wall
    /// numbered `wall` (in no wall when its wall did not come with it). Its lengths are scaled by
    /// `scale` from the file's unit to the model's first; its values stay as written. A move made
    /// in another program since the file was written moves what it is built from too, so a
    /// wall's path follows its instance; a door keeps where it was when written, so one moved on
    /// its own slides back onto its wall when the model refreshes. It is rebuilt then too, where
    /// a builder is set.
    #[must_use]
    pub fn object_in(
        &self,
        definition: u64,
        placement: &Placement,
        wall: Option<u64>,
        scale: f64,
    ) -> OpoObject {
        let kept = lengths_scaled(&self.object, scale);
        let host = kept.host;
        let mut object = match inverse(&kept.placement) {
            Some(undo) if *placement != kept.placement => {
                kept.placed(&followed_by(&undo, placement))
            }
            _ => kept,
        };
        object.placement = *placement;
        object.built = Some(definition);
        object.built_from = 0;
        object.host = host.zip(wall).map(|(host, wall)| Host { wall, ..host });
        object
    }
}
