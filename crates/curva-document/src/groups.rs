//! Groups' names, as Rhino 8 gives them (#851, measured 5 December 2026): a group is called
//! `Group01`, `Group02`… after its number until it is named; a group whose numbered name another
//! group already has takes the next free number; and no two groups share a name. Curva keeps one
//! group to an object, where Rhino lets an object be in several.

use crate::{Document, State};
use std::collections::{BTreeSet, HashMap};

/// The name a group has until it is named: `Group` and its number, counted from 01, as Rhino
/// numbers groups.
#[must_use]
pub fn numbered_group_name(group: u64) -> String {
    format!("Group{:02}", group + 1)
}

impl State {
    /// The groups that have members.
    #[must_use]
    pub fn groups(&self) -> BTreeSet<u64> {
        self.objects.iter().filter_map(|o| o.group).collect()
    }

    /// A group's name: the one it was given, or its numbered one.
    #[must_use]
    pub fn group_name(&self, group: u64) -> String {
        self.group_names
            .get(&group)
            .cloned()
            .unwrap_or_else(|| numbered_group_name(group))
    }

    /// The group with members called `name`, case and all, as Rhino's SelGroup finds it.
    #[must_use]
    pub fn group_named(&self, name: &str) -> Option<u64> {
        self.groups()
            .into_iter()
            .find(|group| self.group_name(*group) == name)
    }

    /// Gives each of `groups` whose name another group with members has the first numbered name
    /// free from its own number on, as Rhino named a new group whose number was taken.
    pub fn settle_group_names(&mut self, groups: &[u64]) {
        let mut holders: HashMap<String, usize> = HashMap::new();
        for group in self.groups() {
            *holders.entry(self.group_name(group)).or_insert(0) += 1;
        }
        for &group in groups {
            let name = self.group_name(group);
            match holders.get_mut(&name) {
                Some(count) if *count > 1 => *count -= 1,
                _ => continue,
            }
            let mut number = group;
            while holders
                .get(&numbered_group_name(number))
                .is_some_and(|count| *count > 0)
            {
                number += 1;
            }
            let free = numbered_group_name(number);
            holders.insert(free.clone(), 1);
            self.group_names.insert(group, free);
        }
    }
}

impl Document {
    /// Rhino's SetGroupName: the groups of `ids` become one group called `name`, and a group
    /// already called that takes them in. Returns that group, or `None` when none of `ids` is in
    /// a group.
    pub fn name_groups(&mut self, ids: &[u64], name: &str) -> Option<u64> {
        let picked = self.groups_of(ids);
        let first = *picked.first()?;
        let into = self.state.group_named(name).unwrap_or(first);
        self.move_members(&picked, into);
        for group in &picked {
            self.state.group_names.remove(group);
        }
        self.state.group_names.insert(into, name.to_owned());
        Some(into)
    }

    /// Rhino's AddToGroup: puts `ids` in the group called `name`, made if there is none, and
    /// returns it with whether it was made. They leave any group they were in, as Curva keeps
    /// one group to an object.
    pub fn add_to_group(&mut self, ids: &[u64], name: &str) -> (u64, bool) {
        let (group, made) = match self.state.group_named(name) {
            Some(group) => (group, false),
            None => {
                let group = self.state.next_group;
                self.state.next_group += 1;
                self.state.group_names.insert(group, name.to_owned());
                (group, true)
            }
        };
        for object in &mut self.state.objects {
            if ids.contains(&object.id) && object.group != Some(group) {
                std::sync::Arc::make_mut(object).group = Some(group);
            }
        }
        (group, made)
    }

    /// Rhino's RemoveFromGroup: takes `ids` out of their groups, which keep their other members,
    /// and returns how many were in one.
    pub fn remove_from_groups(&mut self, ids: &[u64]) -> usize {
        let mut count = 0;
        for object in &mut self.state.objects {
            if ids.contains(&object.id) && object.group.is_some() {
                std::sync::Arc::make_mut(object).group = None;
                count += 1;
            }
        }
        count
    }

    /// Rhino's RemoveFromGroup with `Copy=Yes`: copies of `ids` outside any group, keeping
    /// their layer, name, colour, linetype, print width, user text and section style but not
    /// their history or live booleans, and returns the copies' ids. The objects stay in their
    /// groups.
    pub fn copy_out_of_groups(&mut self, ids: &[u64]) -> Vec<u64> {
        let copies: Vec<crate::Object> = self
            .state
            .objects
            .iter()
            .filter(|object| ids.contains(&object.id))
            .map(|object| crate::Object {
                group: None,
                recipe: None,
                live: None,
                input_of: None,
                ties: object.ties.iter().map(|_| None).collect(),
                ..(**object).clone()
            })
            .collect();
        copies
            .into_iter()
            .map(|mut copy| {
                copy.id = self.state.next_id;
                self.state.next_id += 1;
                let id = copy.id;
                self.state.objects.push(std::sync::Arc::new(copy));
                id
            })
            .collect()
    }

    /// The groups the objects `ids` are in.
    fn groups_of(&self, ids: &[u64]) -> BTreeSet<u64> {
        self.state
            .objects
            .iter()
            .filter(|object| ids.contains(&object.id))
            .filter_map(|object| object.group)
            .collect()
    }

    /// Moves every member of `groups` into the group `into`.
    fn move_members(&mut self, groups: &BTreeSet<u64>, into: u64) {
        for object in &mut self.state.objects {
            if object
                .group
                .is_some_and(|group| group != into && groups.contains(&group))
            {
                std::sync::Arc::make_mut(object).group = Some(into);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::numbered_group_name;
    use crate::Document;
    use curva_kernel::Curve;

    fn lines(doc: &mut Document, count: usize) -> Vec<u64> {
        (0..count)
            .map(|i| {
                let y = i as f64;
                doc.add(Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap())
            })
            .collect()
    }

    #[test]
    fn groups_are_numbered_from_one_as_in_rhino() {
        let mut doc = Document::default();
        let ids = lines(&mut doc, 2);
        let first = doc.group(&ids[..1]);
        let second = doc.group(&ids[1..]);
        assert_eq!(doc.state().group_name(first), "Group01");
        assert_eq!(doc.state().group_name(second), "Group02");
        assert_eq!(numbered_group_name(9), "Group10");
        assert_eq!(numbered_group_name(99), "Group100");
    }

    #[test]
    fn a_new_group_whose_number_is_taken_gets_the_next_free_one() {
        let mut doc = Document::default();
        let ids = lines(&mut doc, 3);
        let first = doc.group(&ids[..1]);
        doc.name_groups(&ids[..1], "Group02");
        let second = doc.group(&ids[1..2]);
        assert_eq!(doc.state().group_name(first), "Group02");
        assert_eq!(doc.state().group_name(second), "Group03");
        // Its own numbered name is taken too, by the group before it.
        let third = doc.group(&ids[2..]);
        assert_eq!(doc.state().group_name(third), "Group04");
    }

    #[test]
    fn naming_groups_makes_them_one_and_a_name_in_use_joins_that_group() {
        let mut doc = Document::default();
        let ids = lines(&mut doc, 4);
        let a = doc.group(&ids[..1]);
        doc.group(&ids[1..2]);
        let c = doc.group(&ids[2..3]);
        // Two groups picked become one, with the name.
        let named = doc.name_groups(&ids[..2], "Pair");
        assert_eq!(named, Some(a));
        assert_eq!(doc.state().group_named("Pair"), Some(a));
        assert_eq!(doc.with_groups(&ids[..1]).len(), 2);
        // A name already in use: the picked group joins that group.
        assert_eq!(doc.name_groups(&ids[2..3], "Pair"), Some(a));
        assert_eq!(doc.state().groups().len(), 1);
        assert!(!doc.state().groups().contains(&c));
        // An object in no group names nothing.
        assert_eq!(doc.name_groups(&ids[3..], "Lone"), None);
    }

    #[test]
    fn adding_to_a_group_by_name_makes_it_when_it_is_new() {
        let mut doc = Document::default();
        let ids = lines(&mut doc, 3);
        let a = doc.group(&ids[..1]);
        assert_eq!(doc.add_to_group(&ids[1..2], "Group01"), (a, false));
        let (made, new) = doc.add_to_group(&ids[2..], "x");
        assert!(new);
        assert_eq!(doc.state().group_name(made), "x");
        // Names are matched with their case, as Rhino's are.
        assert_eq!(doc.state().group_named("X"), None);
    }

    #[test]
    fn removing_from_a_group_leaves_the_rest_in_it() {
        let mut doc = Document::default();
        let ids = lines(&mut doc, 3);
        let a = doc.group(&ids);
        assert_eq!(doc.remove_from_groups(&ids[..1]), 1);
        assert_eq!(doc.state().objects[0].group, None);
        assert_eq!(doc.state().objects[1].group, Some(a));
        assert_eq!(doc.remove_from_groups(&ids[..1]), 0);
    }

    #[test]
    fn copies_out_of_a_group_keep_their_look_but_not_the_group() {
        let mut doc = Document::default();
        let ids = lines(&mut doc, 2);
        let a = doc.group(&ids);
        doc.rename(&ids[..1], "Beam");
        let copies = doc.copy_out_of_groups(&ids[..1]);
        assert_eq!(copies.len(), 1);
        let copy = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == copies[0])
            .unwrap();
        assert_eq!((copy.group, copy.name.as_str()), (None, "Beam"));
        assert_eq!(doc.state().objects[0].group, Some(a));
        assert_eq!(doc.state().objects.len(), 3);
    }
}

impl crate::Document {
    /// Names a group, as a mark names the view it belongs to. Not an undo step of its own.
    pub fn name_group(&mut self, group: u64, name: &str) {
        self.state.group_names.insert(group, name.to_owned());
    }
}

#[cfg(test)]
mod name_group_tests {
    use crate::Document;

    #[test]
    fn a_named_group_is_found_by_its_name() {
        let mut doc = Document::default();
        let id = doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).expect("a line"));
        let group = doc.group(&[id]);
        doc.name_group(group, "Detail 3");
        assert_eq!(doc.state().group_named("Detail 3"), Some(group));
    }
}

impl crate::Document {
    /// Records the one saved view a detail mark belongs to, by its id, replacing any others. Not an undo
    /// step of its own.
    pub fn set_group_view(&mut self, group: u64, view: u64) {
        self.state.group_views.insert(group, vec![view]);
    }

    /// Adds a saved view to a group's mark, once. An interior elevation mark has four.
    pub fn add_group_view(&mut self, group: u64, view: u64) {
        let views = self.state.group_views.entry(group).or_default();
        if !views.contains(&view) {
            views.push(view);
        }
    }

    /// The ids of the saved views a group's mark belongs to, in the order they were added.
    #[must_use]
    pub fn views_of_group(&self, group: u64) -> Vec<u64> {
        self.state
            .group_views
            .get(&group)
            .cloned()
            .unwrap_or_default()
    }

    /// The id of the first saved view a detail mark belongs to.
    #[must_use]
    pub fn view_of_group(&self, group: u64) -> Option<u64> {
        self.state
            .group_views
            .get(&group)
            .and_then(|views| views.first().copied())
    }
}

#[cfg(test)]
mod group_view_tests {
    use crate::{Document, SavedView};

    fn view(name: &str) -> SavedView {
        SavedView {
            id: 0,
            crop: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            section_cut: None,
        }
    }

    #[test]
    fn a_mark_still_finds_its_view_after_the_view_is_renamed() {
        let mut doc = Document::default();
        doc.save_view(view("Detail 1"));
        let id = doc.saved_view("Detail 1").expect("the view").id;
        assert_ne!(id, 0, "a saved view has an id");
        let line = doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).expect("a line"));
        let group = doc.group(&[line]);
        doc.set_group_view(group, id);
        assert!(doc.rename_view("Detail 1", "Kitchen"));
        let found = doc.view_of_group(group).and_then(|v| doc.view_by_id(v));
        assert_eq!(found.map(|v| v.name.as_str()), Some("Kitchen"));
    }

    #[test]
    fn saving_a_view_again_keeps_its_id() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        let first = doc.saved_view("Plan").expect("the view").id;
        doc.save_view(view("Plan"));
        assert_eq!(doc.saved_view("Plan").map(|v| v.id), Some(first));
    }
}

#[cfg(test)]
mod mark_undo_tests {
    use crate::{Document, SavedView};

    fn view(name: &str) -> SavedView {
        SavedView {
            id: 0,
            crop: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            section_cut: None,
        }
    }

    #[test]
    fn one_undo_takes_the_mark_and_keeps_its_view_and_redo_links_it_again() {
        let mut doc = Document::default();
        doc.save_view(view("Detail 1"));
        let view_id = doc.saved_view("Detail 1").expect("the view").id;
        let before = doc.state().clone();
        let line = doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).expect("a line"));
        let group = doc.group(&[line]);
        doc.name_group(group, "Detail 1");
        doc.set_group_view(group, view_id);
        doc.record_change(before);
        assert!(doc.undo());
        assert_eq!(
            doc.state().group_named("Detail 1"),
            None,
            "the mark is gone"
        );
        assert!(doc.saved_view("Detail 1").is_some(), "the view stays");
        assert!(doc.redo());
        assert_eq!(doc.state().group_named("Detail 1"), Some(group));
        assert_eq!(doc.view_of_group(group), Some(view_id));
    }
}
