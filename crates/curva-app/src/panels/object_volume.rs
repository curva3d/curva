//! An object's volume for the Properties panel, from its built copy. The volume is worked out on a
//! thread of its own and kept (see `VolumeCache`), so a row asks and shows "working it out" until
//! the answer comes.

use curva_document::volume::Volume;

/// The volume as a row shows it: cubic metres, from the model's millimetres.
pub(crate) fn volume_text(volume: Volume) -> String {
    match volume {
        Volume::Working => "working it out".to_owned(),
        Volume::Ready(mm3) => format!("{:.3} m³", mm3 / 1.0e9),
        Volume::Unknown => "—".to_owned(),
    }
}

impl crate::Curva {
    /// The volume of an object's built copy, asked once and kept. `None` when the object has no
    /// built copy (a free-standing or unbuilt object).
    pub(crate) fn object_volume(&mut self, id: u64) -> Option<Volume> {
        let built = self.doc.opo_object(id)?.built?;
        let definition = self.doc.definitions().iter().find(|d| d.id == built)?;
        Some(self.volumes.volume(definition))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_volume_reads_in_cubic_metres_and_says_when_it_is_still_working() {
        assert_eq!(volume_text(Volume::Working), "working it out");
        assert_eq!(volume_text(Volume::Ready(2.5e9)), "2.500 m³");
        assert_eq!(volume_text(Volume::Unknown), "—");
    }
}
