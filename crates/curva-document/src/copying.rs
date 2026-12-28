//! Copies, paste and the way a copy's openings and details follow it.

use super::*;

impl Document {
    /// Adds turned, mirrored or resized copies of objects and returns the new ids.
    pub fn copy_transformed(&mut self, ids: &[u64], change: &Similarity) -> Vec<u64> {
        let ids = self.count_left(ids);
        let how = crate::history::Placement::Turn(*change);
        self.copy_with(&ids, |shape| shape.mapped(change), |p| change.point(p), how)
    }

    /// Adds moved copies of objects and returns the new ids.
    pub fn copy(&mut self, ids: &[u64], by: Point) -> Vec<u64> {
        let ids = self.count_left(ids);
        self.copy_with(
            &ids,
            |shape| shape.translated(by),
            |p| [p[0] + by[0], p[1] + by[1], p[2] + by[2]],
            crate::history::Placement::Move(by),
        )
    }

    /// Adds copies of objects, changed by `change`, and gives every copy its memory (#loft memory,
    /// and every kind since). Returns the new ids.
    fn copy_with(
        &mut self,
        ids: &[u64],
        change: impl Fn(&Shape) -> Shape,
        move_point: impl Fn(Point) -> Point,
        how: crate::history::Placement,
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
        self.copy_memory(&originals, &new, &how);
        self.copy_details(&originals, &new);
        self.detach_followers(&originals, &new);
        self.keep_covers(&originals, &new);
        new
    }

    /// A copy of a roof or slab that follows walls follows the copies of those walls when they are
    /// copied with it. Otherwise it stands free: its record would name the originals, so moving
    /// them would move the copy too.
    fn detach_followers(&mut self, originals: &[u64], copies: &[u64]) {
        let pairs: Vec<(u64, u64)> = originals
            .iter()
            .copied()
            .zip(copies.iter().copied())
            .collect();
        for &(_, copy) in &pairs {
            let Some(record) = self
                .state
                .object(copy)
                .and_then(|object| match &object.shape {
                    Shape::Opo(opo) => {
                        opo.values
                            .get(follows_walls::FOLLOWS_KEY)
                            .and_then(|value| {
                                serde_json::from_value::<follows_walls::FollowsWalls>(value.clone())
                                    .ok()
                            })
                    }
                    _ => None,
                })
            else {
                continue;
            };
            let walls: Option<Vec<u64>> = record
                .walls
                .iter()
                .map(|wall| {
                    pairs
                        .iter()
                        .find(|(old, _)| old == wall)
                        .map(|(_, new)| *new)
                })
                .collect();
            let kept = walls.and_then(|walls| {
                serde_json::to_value(follows_walls::FollowsWalls { walls, ..record }).ok()
            });
            let Some(object) = self.state.object_mut(copy) else {
                continue;
            };
            let object = std::sync::Arc::make_mut(object);
            if let Shape::Opo(opo) = &mut object.shape {
                match kept {
                    Some(value) => {
                        opo.values
                            .insert(follows_walls::FOLLOWS_KEY.to_owned(), value);
                    }
                    None => {
                        opo.values.remove(follows_walls::FOLLOWS_KEY);
                    }
                }
            }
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
            self.relink_holes(copy, |curve| {
                pairs
                    .iter()
                    .find(|(old, _)| *old == curve)
                    .map(|(_, new)| *new)
            });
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

#[cfg(test)]
mod follower_copy_tests {
    use super::*;
    use crate::floor_area::Measure;
    use crate::follows_walls::{FOLLOWS_KEY, FollowsWalls};
    use crate::opo::OpoObject;

    fn follower(walls: Vec<u64>) -> OpoObject {
        let mut roof = OpoObject::new("test-roof");
        let record = FollowsWalls {
            walls,
            measure: Measure::Outer,
            offset: 0.0,
        };
        roof.values.insert(
            FOLLOWS_KEY.to_owned(),
            serde_json::to_value(record).expect("a record"),
        );
        roof
    }

    fn record_of(doc: &Document, id: u64) -> Option<FollowsWalls> {
        doc.opo_object(id)?
            .values
            .get(FOLLOWS_KEY)
            .and_then(|value| serde_json::from_value(value.clone()).ok())
    }

    #[test]
    fn a_copy_of_a_follower_alone_stands_free_of_its_walls() {
        let mut doc = Document::default();
        let wall = doc.add_opo(OpoObject::new("test-wall"));
        let roof = doc.add_opo(follower(vec![wall]));
        let copy = doc.copy(&[roof], [1000.0, 0.0, 0.0])[0];
        assert!(
            record_of(&doc, copy).is_none(),
            "the copy keeps no record of the original walls"
        );
        assert!(
            record_of(&doc, roof).is_some(),
            "the original keeps its record"
        );
    }

    #[test]
    fn a_copy_of_a_follower_with_its_walls_follows_the_copied_walls() {
        let mut doc = Document::default();
        let wall = doc.add_opo(OpoObject::new("test-wall"));
        let roof = doc.add_opo(follower(vec![wall]));
        let copies = doc.copy(&[wall, roof], [1000.0, 0.0, 0.0]);
        let (wall_copy, roof_copy) = (copies[0], copies[1]);
        let record = record_of(&doc, roof_copy).expect("the copy keeps a record");
        assert_eq!(record.walls, vec![wall_copy]);
    }
}
