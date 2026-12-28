//! Copies, paste and the way a copy's openings and details follow it.

use super::*;
use crate::guarded::id_set;

impl Document {
    /// Adds turned, mirrored or resized copies of objects and returns the new ids.
    pub fn copy_transformed(&mut self, ids: &[u64], change: &Similarity) -> Vec<u64> {
        self.copy_with(ids, |shape| shape.mapped(change), |p| change.point(p))
    }

    /// Adds moved copies of objects and returns the new ids.
    pub fn copy(&mut self, ids: &[u64], by: Point) -> Vec<u64> {
        let new = self.copy_with(
            ids,
            |shape| shape.translated(by),
            |p| [p[0] + by[0], p[1] + by[1], p[2] + by[2]],
        );
        self.relevel_copies(ids, &new, by[2]);
        new
    }

    /// Adds copies of objects, changed by `change`, and gives loft copies their memory (#loft
    /// memory). Returns the new ids.
    fn copy_with(
        &mut self,
        ids: &[u64],
        change: impl Fn(&Shape) -> Shape,
        move_point: impl Fn(Point) -> Point,
    ) -> Vec<u64> {
        let places = self.places_of(ids);
        let ids = id_set(ids);
        let copies: Vec<(u64, Shape, u64)> = self
            .state
            .objects
            .iter()
            .filter(|object| ids.contains(&object.id))
            .map(|object| (object.id, change(&object.shape), object.layer))
            .collect();
        let originals: Vec<u64> = copies.iter().map(|(id, ..)| *id).collect();
        let new: Vec<u64> = copies
            .into_iter()
            .map(|(_, shape, layer)| self.add_shape_on(shape, Some(layer)))
            .collect();
        self.copy_memory(&originals, &new, &change);
        self.copy_details(&originals, &new);
        // A copy takes the place its original's place gives it, on the wall it is hosted by now.
        let copied: Vec<(u64, opening_transform::Place)> = places
            .iter()
            .filter_map(|(old, place)| {
                originals
                    .iter()
                    .position(|id| id == old)
                    .map(|i| (new[i], *place))
            })
            .collect();
        self.openings_stayed = self.rehost_places(&copied, move_point);
        self.keep_covers(&originals, &new);
        let made: Vec<(u64, u64)> = originals.iter().copied().zip(new.iter().copied()).collect();
        self.copy_section_lines(&made);
        self.keep_joints(&made);
        new
    }

    /// A joint copied with its beams points at the copy of its partner, when that is copied too.
    /// A joint whose partner is left behind is taken off, and the cut kept with it comes back.
    fn keep_joints(&mut self, made: &[(u64, u64)]) {
        use crate::joints::{JointRecord, clear_joint, joints_of, set_joint};
        for &(_, copy) in made {
            self.edit_opo(copy, |object| {
                for end in 0..2 {
                    let Some(record) = joints_of(&object.values)[end] else {
                        continue;
                    };
                    match made.iter().find(|(original, _)| *original == record.with) {
                        Some(&(_, partner)) => set_joint(
                            &mut object.values,
                            end,
                            JointRecord {
                                with: partner,
                                ..record
                            },
                        ),
                        None => clear_joint(&mut object.values, end),
                    }
                }
            });
        }
    }

    /// Gives each copy what its original has that the copy does not get from its shape: name,
    /// colour, line type, print width and user text. A door or window copied with its wall is
    /// hosted by the copy of that wall; one copied alone stays in the wall it was in.
    fn copy_details(&mut self, originals: &[u64], copies: &[u64]) {
        let pairs: Vec<(u64, u64)> = originals
            .iter()
            .copied()
            .zip(copies.iter().copied())
            .collect();
        for &(original, copy) in &pairs {
            let Some(source) = self.state.object(original).cloned() else {
                continue;
            };
            self.apply_details(copy, &source);
            self.rehost(copy, |wall| {
                pairs
                    .iter()
                    .find(|(old, _)| *old == wall)
                    .map(|(_, new)| *new)
            });
        }
    }

    /// Gives object `copy` the name, colour, line type, print width and user text of `source`.
    fn apply_details(&mut self, copy: u64, source: &Object) {
        let Some(object) = self.state.object_mut(copy) else {
            return;
        };
        let object = std::sync::Arc::make_mut(object);
        object.name.clone_from(&source.name);
        object.colour = source.colour;
        object.linetype = source.linetype;
        object.print_width = source.print_width;
        object.user_text.clone_from(&source.user_text);
    }

    /// Moves a door or window's host to the wall `map` gives for its current wall, when `map` gives
    /// one; otherwise the host is kept.
    fn rehost(&mut self, object_id: u64, map: impl Fn(u64) -> Option<u64>) {
        let Some(object) = self.state.object_mut(object_id) else {
            return;
        };
        let object = std::sync::Arc::make_mut(object);
        if let Shape::Opo(opo) = &mut object.shape
            && let Some(host) = opo.host.as_mut()
            && let Some(wall) = map(host.wall)
        {
            host.wall = wall;
        }
    }

    /// Pastes copied objects, each with the object it was copied from and its memory. From
    /// the same document, a door or window keeps its wall if that wall is still there, and one
    /// pasted with its wall is hosted by the pasted wall. From another document, one not pasted
    /// with its wall stands free. Returns the new ids in order.
    pub fn paste(&mut self, source: u64, copied: &[(Object, Option<Recipe>)]) -> Vec<u64> {
        let same_document = source == self.identity();
        let made: Vec<(u64, u64)> = copied
            .iter()
            .map(|(object, memory)| {
                let new = self.add_shape_with_memory(
                    object.shape.clone(),
                    Some(object.layer),
                    memory.clone(),
                );
                (object.id, new)
            })
            .collect();
        for ((object, _), (_, new)) in copied.iter().zip(&made) {
            self.apply_details(*new, object);
        }
        self.keep_joints(&made);
        for (_, new) in &made {
            let copied_wall = |wall: u64| {
                made.iter()
                    .find(|(old, _)| *old == wall)
                    .map(|(_, new)| *new)
            };
            let kept =
                |wall: u64| (same_document && self.state.object(wall).is_some()).then_some(wall);
            let Some(object) = self.state.object(*new) else {
                continue;
            };
            let host = match &object.shape {
                Shape::Opo(opo) => opo.host,
                _ => None,
            };
            let Some(host) = host else {
                continue;
            };
            match copied_wall(host.wall).or_else(|| kept(host.wall)) {
                Some(wall) => self.rehost(*new, |_| Some(wall)),
                None => self.set_free(*new),
            }
        }
        made.into_iter().map(|(_, new)| new).collect()
    }

    /// Takes an opening off its wall, so that it stands free.
    fn set_free(&mut self, id: u64) {
        let Some(object) = self.state.object_mut(id) else {
            return;
        };
        let object = std::sync::Arc::make_mut(object);
        if let Shape::Opo(opo) = &mut object.shape {
            opo.host = None;
        }
    }
}

impl Document {
    /// Gives each object copied from another document the layer of its name in this one, made
    /// when this document has none. `from` holds the layers the objects were copied from, so an
    /// object's layer id is read there, never trusted as this document's.
    pub fn adopt_layers_for_paste(
        &mut self,
        from: &[crate::layers::Layer],
        copied: &mut [(Object, Option<Recipe>)],
    ) {
        for (object, _) in copied.iter_mut() {
            let Some(source) = from.iter().find(|l| l.id == object.layer) else {
                continue;
            };
            object.layer = match self.state.layer_named(&source.name) {
                Some(id) => id,
                None => self.add_layer_like(source),
            };
        }
    }
}

#[cfg(test)]
mod layer_paste_tests {
    use super::*;
    use crate::opo::OpoObject;

    #[test]
    fn a_pasted_object_takes_the_layer_of_its_name_in_the_other_document_and_it_is_made_when_missing()
     {
        let mut source = Document::default();
        let walls = source.add_layer("Walls".into());
        let id = source.add_opo(OpoObject::new("IfcColumn"));
        let mut object = (**source.state().object(id).expect("the column")).clone();
        object.layer = walls;
        let from: Vec<crate::layers::Layer> =
            source.state().layer(walls).cloned().into_iter().collect();

        let mut target = Document::default();
        let mut copied = vec![(object, None)];
        target.adopt_layers_for_paste(&from, &mut copied);
        let layer = copied[0].0.layer;
        assert_eq!(
            target.state().layer(layer).map(|l| l.name.as_str()),
            Some("Walls")
        );

        // A second paste finds the layer it made by name, instead of making another.
        let mut again = copied.clone();
        target.adopt_layers_for_paste(&from, &mut again);
        assert_eq!(again[0].0.layer, layer);
    }
}

#[cfg(test)]
mod copy_style_tests {
    use super::*;
    use crate::opo::{OpoObject, PATH};
    use crate::profile_curve::ProfileCurve;

    #[test]
    fn a_copied_member_keeps_its_layer_and_its_own_profile() {
        let mut doc = Document::default();
        doc.set_unit(crate::Unit::Millimetres, false);
        let structure = doc.add_layer("Structure".into());
        let square = ProfileCurve::from_points(
            &[[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]],
            true,
        )
        .expect("a square");
        let profile = doc
            .add_own_profile("Beam", square, Vec::new(), [100.0, 100.0])
            .expect("a name");
        let mut beam =
            OpoObject::new("IfcBeam").with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]);
        beam.own_profile = Some(profile);
        let id = doc.add_shape_on(Shape::Opo(beam), Some(structure));

        let copy = doc.copy(&[id], [0.0, 1000.0, 0.0])[0];
        let object = doc.state().object(copy).expect("the copy");
        assert_eq!(object.layer, structure, "the copy stays on its layer");
        let Shape::Opo(opo) = &object.shape else {
            panic!("the copy is a member");
        };
        assert_eq!(
            opo.own_profile,
            Some(profile),
            "the copy keeps its own profile"
        );
    }
}

#[cfg(test)]
mod joint_copy_tests {
    use super::*;
    use crate::joints::{Joint, JointRecord, joints_of, set_joint};
    use crate::opo::{OpoObject, PATH};

    #[test]
    fn copying_two_joined_beams_joins_the_copies_and_copying_one_leaves_it_unjoined() {
        let mut doc = Document::default();
        let a = doc.add_opo(
            OpoObject::new("IfcBeam").with_input(PATH, vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]),
        );
        let b = doc.add_opo(
            OpoObject::new("IfcBeam")
                .with_input(PATH, vec![[1000.0, 0.0, 0.0], [1000.0, -1000.0, 0.0]]),
        );
        doc.edit_opo(a, |o| {
            set_joint(
                &mut o.values,
                1,
                JointRecord {
                    with: b,
                    kind: Joint::Mitre,
                    butted: false,
                },
            );
        });
        doc.edit_opo(b, |o| {
            set_joint(
                &mut o.values,
                0,
                JointRecord {
                    with: a,
                    kind: Joint::Mitre,
                    butted: false,
                },
            );
        });
        let copies = doc.copy(&[a, b], [0.0, 5000.0, 0.0]);
        let (copy_a, copy_b) = (copies[0], copies[1]);
        let joint = joints_of(&doc.opo_object(copy_a).expect("a copy").values)[1].expect("a joint");
        assert_eq!(
            joint.with, copy_b,
            "the copy points at the copy of its partner"
        );

        let alone = doc.copy(&[a], [0.0, 9000.0, 0.0])[0];
        assert!(joints_of(&doc.opo_object(alone).expect("a copy").values)[1].is_none());
    }
}
