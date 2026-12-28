//! Locking and grouping objects, as Rhino's Lock, Unlock, Group and Ungroup.

use crate::{Document, Shape};

impl Document {
    /// Locks objects: they stay in sight but cannot be picked or changed until unlocked.
    pub fn lock(&mut self, ids: &[u64]) -> usize {
        let mut count = 0;
        for object in &mut self.state.objects {
            if ids.contains(&object.id) && !object.locked {
                std::sync::Arc::make_mut(object).locked = true;
                count += 1;
            }
        }
        self.selection.retain(|id| !ids.contains(id));
        count
    }

    /// The objects that can be snapped to: as [`Self::selectable`], but locked objects too, since Rhino
    /// snaps to what it cannot pick.
    #[must_use]
    pub fn snappable(&self) -> Vec<u64> {
        let open = |layer: u64| self.state.layer_shown(layer);
        self.state
            .objects
            .iter()
            .filter(|object| !object.hidden && object.space == self.space && open(object.layer))
            .map(|object| object.id)
            .collect()
    }

    /// Unlocks every locked object and returns how many there were.
    pub fn unlock_all(&mut self) -> usize {
        let mut count = 0;
        for object in &mut self.state.objects {
            if object.locked {
                std::sync::Arc::make_mut(object).locked = false;
                count += 1;
            }
        }
        count
    }

    /// Puts objects in one new group, out of any group they were in, and returns its id. It is
    /// called by its number, or by the next free one when a named group has that name.
    pub fn group(&mut self, ids: &[u64]) -> u64 {
        let group = self.state.next_group;
        self.state.next_group += 1;
        let ids = self.count_left(ids);
        for object in &mut self.state.objects {
            if ids.contains(&object.id) {
                std::sync::Arc::make_mut(object).group = Some(group);
            }
        }
        self.state.settle_group_names(&[group]);
        group
    }

    /// Takes objects out of their groups and returns how many groups were broken up.
    pub fn ungroup(&mut self, ids: &[u64]) -> usize {
        let groups: std::collections::BTreeSet<u64> = self
            .state
            .objects
            .iter()
            .filter(|object| ids.contains(&object.id))
            .filter_map(|object| object.group)
            .collect();
        for object in &mut self.state.objects {
            if object.group.is_some_and(|group| groups.contains(&group)) {
                std::sync::Arc::make_mut(object).group = None;
            }
        }
        for group in &groups {
            self.state.group_names.remove(group);
        }
        groups.len()
    }

    /// Sets objects' linetype.
    pub fn set_linetype(&mut self, ids: &[u64], linetype: crate::Linetype) {
        for object in &mut self.state.objects {
            if ids.contains(&object.id) {
                std::sync::Arc::make_mut(object).linetype = linetype;
            }
        }
    }

    /// Sets objects' own colour, or `None` to take their layer's again.
    pub fn set_colour(&mut self, ids: &[u64], colour: Option<[f32; 3]>) {
        for object in &mut self.state.objects {
            if ids.contains(&object.id) {
                std::sync::Arc::make_mut(object).colour = colour;
            }
        }
    }

    /// A linetype with this name and pattern (lengths drawn and left out in turn, in
    /// millimetres on paper), as files bring them: one of Curva's own of that name, the
    /// document's of that name, or a new one of the document's.
    pub fn add_linetype(&mut self, name: &str, pattern: &[f64]) -> crate::Linetype {
        self.state.add_linetype(name, pattern)
    }

    /// Sets a layer's linetype (`ByLayer` means continuous for a layer).
    pub fn set_layer_linetype(&mut self, id: u64, linetype: crate::Linetype) {
        let linetype = if linetype.is_by_layer() {
            crate::Linetype::Continuous
        } else {
            linetype
        };
        if let Some(layer) = self.state.layers.iter_mut().find(|l| l.id == id) {
            layer.linetype = linetype;
        }
    }

    /// Sets an object's name; an empty name removes it.
    pub fn set_object_name(&mut self, id: u64, name: &str) {
        if self.count_left(&[id]).is_empty() {
            return;
        }
        for object in &mut self.state.objects {
            if object.id == id {
                std::sync::Arc::make_mut(object).name = name.to_owned();
            }
        }
    }

    /// Sets (or, with an empty value, removes) a key of user text on objects.
    pub fn set_user_text(&mut self, ids: &[u64], key: &str, value: &str) {
        for object in &mut self.state.objects {
            if ids.contains(&object.id) {
                if value.is_empty() {
                    std::sync::Arc::make_mut(object).user_text.remove(key);
                } else {
                    std::sync::Arc::make_mut(object)
                        .user_text
                        .insert(key.to_owned(), value.to_owned());
                }
            }
        }
    }

    /// Sets one key of the document user text; an empty value removes the key, as in Rhino's
    /// SetDocumentUserText.
    pub fn set_document_text(&mut self, key: &str, value: &str) {
        if value.is_empty() {
            self.state.document_text.remove(key);
        } else {
            self.state
                .document_text
                .insert(key.to_owned(), value.to_owned());
        }
    }

    /// Replaces the model's notes.
    pub fn set_notes(&mut self, notes: &str) {
        notes.clone_into(&mut self.state.notes);
    }

    /// Sets one key of a layout's user text; an empty value removes it. Returns whether the
    /// layout exists.
    pub fn set_layout_text(&mut self, layout: u64, key: &str, value: &str) -> bool {
        let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == layout) else {
            return false;
        };
        if value.is_empty() {
            layout.user_text.remove(key);
        } else {
            layout.user_text.insert(key.to_owned(), value.to_owned());
        }
        true
    }

    /// Adds a row to a layout's revision table and makes its mark the layout's `Revision` user
    /// text, which title blocks show. Returns whether the layout exists.
    pub fn add_revision(&mut self, layout: u64, revision: crate::sheet::Revision) -> bool {
        let Some(sheet) = self.state.layouts.iter_mut().find(|l| l.id == layout) else {
            return false;
        };
        sheet
            .user_text
            .insert("Revision".to_owned(), revision.mark.clone());
        sheet.revisions.push(revision);
        true
    }

    /// Adds a hatch pattern to the document's own, replacing one of the same name (as a `.pat`
    /// file or a drawing brings them in).
    pub fn add_hatch_pattern(&mut self, pattern: crate::hatch::Pattern) {
        match self
            .state
            .hatch_patterns
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(&pattern.name))
        {
            Some(held) => *held = pattern,
            None => self.state.hatch_patterns.push(pattern),
        }
    }

    /// Copies layer, colour, print width, linetype and name from one object to others. When the
    /// source is an architecture object, its own settings (its values, such as a wall's layers and
    /// height or a door's size) go to the objects of its own type; objects of other types keep
    /// theirs.
    ///
    /// Never copied, because they are positions or placement: an object's inputs (a wall's path,
    /// a slab's boundary and holes, a stair's points), its host (a door's distance along its wall
    /// and the side it opens to), its level and its built copy. The style is not on main yet;
    /// when it lands it is a setting and joins the copied list.
    pub fn match_properties(&mut self, from: u64, to: &[u64]) -> usize {
        let Some(source) = self.state.object(from).cloned() else {
            return 0;
        };
        let settings = match &source.shape {
            Shape::Opo(opo) => Some((opo.opo_type.clone(), opo.values.clone())),
            _ => None,
        };
        let mut count = 0;
        for object in &mut self.state.objects {
            if to.contains(&object.id) && object.id != from {
                let object = std::sync::Arc::make_mut(object);
                object.layer = source.layer;
                object.print_width = source.print_width;
                object.linetype = source.linetype;
                object.colour = source.colour;
                object.name.clone_from(&source.name);
                if let (Some((kind, values)), Shape::Opo(target)) = (&settings, &mut object.shape)
                    && target.opo_type == *kind
                {
                    target.values.clone_from(values);
                }
                count += 1;
            }
        }
        count
    }

    /// Locks every unlocked object in sight and unlocks every locked one.
    pub fn lock_swap(&mut self) -> usize {
        let mut count = 0;
        for object in &mut self.state.objects {
            if !object.hidden && object.input_of.is_none() {
                std::sync::Arc::make_mut(object).locked = !object.locked;
                count += 1;
            }
        }
        self.selection
            .retain(|id| self.state.objects.iter().any(|o| o.id == *id && !o.locked));
        count
    }

    /// Unlocks some objects.
    pub fn unlock(&mut self, ids: &[u64]) -> usize {
        let mut count = 0;
        for object in &mut self.state.objects {
            if ids.contains(&object.id) && object.locked {
                std::sync::Arc::make_mut(object).locked = false;
                count += 1;
            }
        }
        count
    }

    /// Moves objects in the drawing order: to the front (drawn last) or back, or one step.
    pub fn reorder(&mut self, ids: &[u64], to_front: bool, all_the_way: bool) {
        let objects = &mut self.state.objects;
        if all_the_way {
            let (moving, mut rest): (Vec<_>, Vec<_>) =
                objects.drain(..).partition(|o| ids.contains(&o.id));
            if to_front {
                rest.extend(moving);
                *objects = rest;
            } else {
                let mut out = moving;
                out.extend(rest);
                *objects = out;
            }
            return;
        }
        let order: Vec<usize> = (0..objects.len()).collect();
        let indices: Vec<usize> = order
            .into_iter()
            .filter(|i| ids.contains(&objects[*i].id))
            .collect();
        if to_front {
            for i in indices.into_iter().rev() {
                if i + 1 < objects.len() {
                    objects.swap(i, i + 1);
                }
            }
        } else {
            for i in indices {
                if i > 0 {
                    objects.swap(i, i - 1);
                }
            }
        }
    }

    /// The objects whose geometry the engine finds broken, with why.
    #[must_use]
    pub fn audit(&self) -> Vec<(u64, String)> {
        let mut found = Vec::new();
        for object in &self.state.objects {
            let problem = match &object.shape {
                crate::Shape::Curve(c) => c.sample().err().map(|e| e.to_string()),
                crate::Shape::Body(b) => b.mesh().err().map(|e| e.to_string()),
                crate::Shape::Instance(i) => {
                    (!self.state.blocks.iter().any(|d| d.id == i.definition))
                        .then(|| "a block instance of a missing definition".to_owned())
                }
                crate::Shape::Opo(o) => match o.built {
                    Some(built) if !self.state.blocks.iter().any(|d| d.id == built) => {
                        Some("an OPO object whose built copy is missing".to_owned())
                    }
                    _ => self.opo_type(&o.opo_type).is_none().then(|| {
                        format!(
                            "an OPO object of a type the file does not hold ({})",
                            o.opo_type
                        )
                    }),
                },
                // Checked by `Check` (#273), as Rhino's Audit leaves meshes to it.
                crate::Shape::Annotation(_) | crate::Shape::Mesh(_) | crate::Shape::SubD(_) => None,
            };
            if let Some(why) = problem {
                found.push((object.id, why));
            }
        }
        found
    }

    /// The objects with every other member of their groups added, as picking one member of a
    /// group picks it all.
    #[must_use]
    pub fn with_groups(&self, ids: &[u64]) -> Vec<u64> {
        let groups: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|object| ids.contains(&object.id))
            .filter_map(|object| object.group)
            .collect();
        let mut out = ids.to_vec();
        for object in &self.state.objects {
            if object.group.is_some_and(|group| groups.contains(&group))
                && !out.contains(&object.id)
            {
                out.push(object.id);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use curva_kernel::Curve;

    fn three() -> (Document, [u64; 3]) {
        let mut doc = Document::default();
        let ids =
            [0.0, 1.0, 2.0].map(|y| doc.add(Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap()));
        (doc, ids)
    }

    #[test]
    fn locked_objects_cannot_be_picked_until_unlocked() {
        let (mut doc, [a, b, _]) = three();
        doc.select(&[a, b]);
        assert_eq!(doc.lock(&[a]), 1);
        assert_eq!(doc.selection(), vec![b]);
        assert!(!doc.selectable().contains(&a));
        assert_eq!(doc.unlock_all(), 1);
        assert!(doc.selectable().contains(&a));
    }

    #[test]
    fn a_group_is_picked_whole_and_ungroup_breaks_it() {
        let (mut doc, [a, b, c]) = three();
        doc.group(&[a, b]);
        let mut picked = doc.with_groups(&[b]);
        picked.sort_unstable();
        assert_eq!(picked, vec![a, b]);
        assert_eq!(doc.with_groups(&[c]), vec![c]);
        assert_eq!(doc.ungroup(&[a]), 1);
        assert_eq!(doc.with_groups(&[b]), vec![b]);
    }

    #[test]
    fn matching_an_architecture_object_copies_its_settings_to_its_own_type_only() {
        // Untested in the cloud until the run: written without a build on this PC.
        use crate::opo::OpoObject;
        let mut doc = Document::default();
        let wall =
            doc.add_opo(OpoObject::new("IfcWall").with_value("height", serde_json::json!(3000.0)));
        let other_wall =
            doc.add_opo(OpoObject::new("IfcWall").with_value("height", serde_json::json!(2500.0)));
        let door = doc.add_opo(OpoObject::new("door-single-swing"));
        assert_eq!(doc.match_properties(wall, &[other_wall, door]), 2);
        let height = |id: u64| {
            doc.opo_object(id)
                .and_then(|o| o.values.get("height").cloned())
        };
        assert_eq!(height(other_wall), Some(serde_json::json!(3000.0)));
        assert_eq!(height(door), None, "a door keeps its own settings");
    }

    #[test]
    fn matching_never_moves_a_position_a_path_or_a_host() {
        // Untested in the cloud until the run: written without a build on this PC.
        use crate::opo::{Host, OpoObject, PATH};
        let mut doc = Document::default();
        let source = doc.add_opo(
            OpoObject::new("IfcWall")
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]])
                .with_value("height", serde_json::json!(3000.0)),
        );
        let target = doc.add_opo(
            OpoObject::new("IfcWall")
                .with_input(PATH, vec![[0.0, 5000.0, 0.0], [3000.0, 5000.0, 0.0]]),
        );
        let mut door = OpoObject::new("door-single-swing");
        let mut host = Host::new(target, 500.0);
        host.swing_flipped = true;
        door.host = Some(host);
        let hosted = doc.add_opo(door);
        doc.match_properties(source, &[target, hosted]);
        let path = |id: u64| doc.opo_object(id).and_then(|o| o.inputs.get(PATH).cloned());
        assert_eq!(
            path(target),
            Some(vec![[0.0, 5000.0, 0.0], [3000.0, 5000.0, 0.0]])
        );
        let kept = doc.opo_object(hosted).and_then(|o| o.host).expect("a host");
        assert_eq!(kept.wall, target, "the door stays on its own wall");
        assert!((kept.distance - 500.0).abs() < 1e-9, "at its own distance");
        assert!(kept.swing_flipped, "and on its own side");
    }
}

#[cfg(test)]
mod text_pick_tests {
    use crate::Document;
    use crate::annotation::{Annotation, Text, TextAlign};

    #[test]
    fn a_locked_text_is_not_selectable_and_unlocking_it_makes_it_so() {
        // A text is locked and picked by the same rule as a line: it is not selectable until unlocked.
        let mut doc = Document::default();
        let text = doc.add_annotation(Annotation::Text(Text {
            content: "Kitchen".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 3.5,
            font: None,
            align: TextAlign::Left,
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            style: 0,
        }));
        doc.select(&[text]);
        assert_eq!(doc.lock(&[text]), 1);
        assert_eq!(doc.selection(), Vec::<u64>::new());
        assert!(!doc.selectable().contains(&text));
        assert_eq!(doc.unlock_all(), 1);
        assert!(doc.selectable().contains(&text));
    }
}
