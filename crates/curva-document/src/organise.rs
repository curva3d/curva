//! Locking and grouping objects, as Rhino's Lock, Unlock, Group and Ungroup.

use crate::Document;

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

    /// Copies layer, print width, linetype and name from one object to others.
    pub fn match_properties(&mut self, from: u64, to: &[u64]) -> usize {
        let Some(source) = self.state.objects.iter().find(|o| o.id == from).cloned() else {
            return 0;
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
    fn unlock_takes_only_the_locked_objects_named_and_lock_swap_flips_the_rest() {
        let (mut doc, [a, b, c]) = three();
        assert_eq!(doc.lock(&[a, b]), 2);
        assert_eq!(doc.unlock(&[a, c]), 1);
        assert_eq!(doc.selectable(), vec![a, c]);
        assert_eq!(doc.lock_swap(), 3);
        assert_eq!(doc.selectable(), vec![b]);
        assert_eq!(doc.lock_swap(), 3);
        assert_eq!(doc.selectable(), vec![a, c]);
    }

    #[test]
    fn match_properties_copies_the_colour_linetype_and_print_width_to_the_others() {
        let (mut doc, [a, b, c]) = three();
        let dash = doc.add_linetype("Test dash", &[4.0, 2.0]);
        doc.set_colour(&[a], Some([1.0, 0.0, 0.0]));
        doc.set_linetype(&[a], dash);
        doc.set_print_width(&[a], crate::PrintWidth::Millimetres(0.5));
        assert_eq!(doc.match_properties(a, &[b, a]), 1);
        let copy = doc.state().objects.iter().find(|o| o.id == b).unwrap();
        assert_eq!(copy.colour, Some([1.0, 0.0, 0.0]));
        assert_eq!(copy.linetype, dash);
        assert_eq!(doc.print_width_of(b), Some(0.5));
        assert_eq!(doc.print_width_of(c), None);
        assert_eq!(doc.match_properties(999, &[c]), 0);
    }

    #[test]
    fn reorder_moves_objects_to_the_front_or_back_all_the_way_or_one_step() {
        let (mut doc, [a, b, c]) = three();
        let order = |doc: &Document| {
            doc.state()
                .objects
                .iter()
                .map(|o| o.id)
                .collect::<Vec<u64>>()
        };
        doc.reorder(&[a], true, true);
        assert_eq!(order(&doc), [b, c, a]);
        doc.reorder(&[c], false, true);
        assert_eq!(order(&doc), [c, b, a]);
        doc.reorder(&[b], true, false);
        assert_eq!(order(&doc), [c, a, b]);
        doc.reorder(&[c], false, false);
        assert_eq!(order(&doc), [c, a, b]);
        doc.reorder(&[c], true, false);
        assert_eq!(order(&doc), [a, c, b]);
    }

    #[test]
    fn a_hatch_pattern_replaces_the_document_pattern_of_the_same_name_in_any_case() {
        let mut doc = Document::default();
        let pattern = |name: &str, description: &str| crate::hatch::Pattern {
            name: name.to_owned(),
            description: description.to_owned(),
            lines: Vec::new(),
        };
        doc.add_hatch_pattern(pattern("Brick", "Old"));
        doc.add_hatch_pattern(pattern("BRICK", "New"));
        let bricks: Vec<&crate::hatch::Pattern> = doc
            .state()
            .hatch_patterns
            .iter()
            .filter(|p| p.name.eq_ignore_ascii_case("brick"))
            .collect();
        assert_eq!(bricks.len(), 1);
        assert_eq!(bricks[0].description, "New");
    }

    #[test]
    fn a_revision_is_added_to_a_sheet_and_its_mark_becomes_the_sheet_text() {
        let mut doc = Document::default();
        let sheet = doc.add_layout_sized(
            "Plan".to_owned(),
            [420.0, 297.0],
            crate::layouts::PaperUnit::Millimetres,
        );
        let revision = crate::sheet::Revision {
            mark: "B".to_owned(),
            date: "2026-12-01".to_owned(),
            description: "Walls moved".to_owned(),
            by: "LP".to_owned(),
        };
        assert!(doc.add_revision(sheet, revision.clone()));
        let layout = doc.layout(sheet).unwrap();
        assert_eq!(
            layout.user_text.get("Revision").map(String::as_str),
            Some("B")
        );
        assert_eq!(layout.revisions, vec![revision.clone()]);
        assert!(!doc.add_revision(999, revision));
    }
}
