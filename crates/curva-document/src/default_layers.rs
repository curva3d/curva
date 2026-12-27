//! The default layer of each kind of OPO object: a new one of the kind goes on it, unless a layer is
//! typed for it. A kind with no default, or whose layer is gone, goes on the current layer.

use crate::Document;

impl Document {
    /// The layer a new object of this OPO type goes on by default, when one is set and still exists.
    #[must_use]
    pub fn default_layer_for(&self, opo_type: &str) -> Option<u64> {
        let layer = *self.state.default_layers.get(opo_type)?;
        self.state.layer(layer).map(|_| layer)
    }

    /// Sets the default layer of a kind of OPO object, or clears it with `None` so that new ones go on
    /// the current layer. False, changing nothing, when the layer does not exist.
    pub fn set_default_layer(&mut self, opo_type: &str, layer: Option<u64>) -> bool {
        match layer {
            Some(id) if self.state.layer(id).is_none() => false,
            Some(id) => {
                self.state.default_layers.insert(opo_type.to_owned(), id);
                true
            }
            None => {
                self.state.default_layers.remove(opo_type);
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use crate::opo::OpoObject;

    /// The layer of the object `id`.
    fn layer_of(doc: &Document, id: u64) -> u64 {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .map_or(u64::MAX, |o| o.layer)
    }

    #[test]
    fn new_walls_go_on_their_kinds_layer_and_other_kinds_on_the_current_one() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        let current = doc.current_layer();
        assert!(doc.set_default_layer("IfcWall", Some(walls)));
        let wall = doc.add_opo(OpoObject::new("IfcWall"));
        let door = doc.add_opo(OpoObject::new("door-single-swing"));
        assert_eq!(layer_of(&doc, wall), walls);
        assert_eq!(layer_of(&doc, door), current);
    }

    #[test]
    fn a_typed_layer_beats_the_default_and_clearing_it_returns_to_the_current_layer() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        let typed = doc.add_layer("Typed".to_owned());
        let current = doc.current_layer();
        assert!(doc.set_default_layer("IfcWall", Some(walls)));
        let placed = doc.add_opo_on(OpoObject::new("IfcWall"), Some(typed));
        assert_eq!(layer_of(&doc, placed), typed);
        assert!(doc.set_default_layer("IfcWall", None));
        let later = doc.add_opo(OpoObject::new("IfcWall"));
        assert_eq!(layer_of(&doc, later), current);
    }

    #[test]
    fn a_default_on_a_layer_that_does_not_exist_is_refused() {
        let mut doc = Document::default();
        assert!(!doc.set_default_layer("IfcWall", Some(999)));
        assert_eq!(doc.default_layer_for("IfcWall"), None);
    }
}
