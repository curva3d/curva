//! Flipping one side of a door or window in its wall: the hinge side or the swing side. The arrows
//! on screen and the Flip command both call `Document::flip_opening`, so the behaviour is in one place.

use crate::Document;

/// Which side of a hosted opening a flip turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpeningSide {
    /// The hinge: the leaf is hung on its other edge.
    Hinge,
    /// The swing: the leaf opens to the other side of the wall.
    Swing,
}

impl Document {
    /// Flips one side of a door or window in its wall, as one undo step. False when the object is
    /// not hosted in a wall, and nothing changes.
    pub fn flip_opening(&mut self, id: u64, side: OpeningSide) -> bool {
        if self.opo_object(id).and_then(|o| o.host).is_none() {
            return false;
        }
        self.edit_opo(id, |o| {
            if let Some(host) = o.host.as_mut() {
                match side {
                    OpeningSide::Hinge => host.hinge_flipped = !host.hinge_flipped,
                    OpeningSide::Swing => host.swing_flipped = !host.swing_flipped,
                }
            }
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::OpeningSide;
    use crate::Document;
    use crate::opo::{Host, OpoObject};

    fn hosted_door(doc: &mut Document) -> u64 {
        let wall = doc.add_opo(
            OpoObject::new("IfcWall")
                .with_input(crate::opo::PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]),
        );
        doc.add_opo(OpoObject::new("door-single-swing").hosted(Host::new(wall, 500.0)))
    }

    #[test]
    fn each_side_toggles_on_its_own_and_twice_gives_back_the_door() {
        let mut doc = Document::default();
        let door = hosted_door(&mut doc);
        assert!(doc.flip_opening(door, OpeningSide::Swing));
        let host = doc.opo_object(door).unwrap().host.unwrap();
        assert!(host.swing_flipped && !host.hinge_flipped);
        assert!(doc.flip_opening(door, OpeningSide::Hinge));
        assert!(doc.flip_opening(door, OpeningSide::Swing));
        let host = doc.opo_object(door).unwrap().host.unwrap();
        assert!(!host.swing_flipped && host.hinge_flipped);
    }

    #[test]
    fn an_object_not_hosted_in_a_wall_is_left_alone() {
        let mut doc = Document::default();
        let free = doc.add_opo(OpoObject::new("door-single-swing"));
        assert!(!doc.flip_opening(free, OpeningSide::Swing));
        assert!(doc.opo_object(free).unwrap().host.is_none());
    }
}
