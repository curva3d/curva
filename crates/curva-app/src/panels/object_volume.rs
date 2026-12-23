//! An object's volume for the Properties panel, from its built copy. The volume is worked out on a
//! thread of its own and kept (see `VolumeCache`), so a row asks and shows "working it out" until
//! the answer comes.

use curva_document::Unit;
use curva_document::units::format_volume;
use curva_document::volume::Volume;

/// The volume as a row shows it, in the model's unit cubed.
pub(crate) fn volume_text(volume: Volume, unit: Unit) -> String {
    match volume {
        Volume::Working => "working it out".to_owned(),
        Volume::Ready(v) => format_volume(v, unit),
        Volume::Unknown => "—".to_owned(),
    }
}

impl crate::Curva {
    /// The volume of an object's built copy, asked once and kept. `None` when the object has no
    /// built copy (a free-standing or unbuilt object).
    pub(crate) fn object_volume(&mut self, id: u64) -> Option<Volume> {
        let built = self.doc.opo_object(id)?.built?;
        let live: Vec<u64> = self.doc.definitions().iter().map(|d| d.id).collect();
        self.volumes.tidy(&live);
        let definition = self.doc.definitions().iter().find(|d| d.id == built)?;
        Some(self.volumes.volume(definition))
    }

    /// The text a volume row shows for an object, in the document's unit.
    pub(crate) fn object_volume_text(&mut self, id: u64) -> Option<String> {
        let unit = self.doc.state().unit;
        self.object_volume(id).map(|v| volume_text(v, unit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_volume_reads_in_the_models_unit_cubed_and_says_when_it_is_working() {
        assert_eq!(volume_text(Volume::Working, Unit::Metres), "working it out");
        assert_eq!(volume_text(Volume::Unknown, Unit::Metres), "—");
        let metres = volume_text(Volume::Ready(3.105), Unit::Metres);
        assert!(
            metres.contains("3.105") && metres.contains("m³"),
            "{metres}"
        );
        let mm = volume_text(Volume::Ready(3.105e9), Unit::Millimetres);
        assert!(mm.contains("3105000000") || mm.contains("3.105"), "{mm}");
    }
}
