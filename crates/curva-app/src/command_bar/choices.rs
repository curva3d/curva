//! Which commands stand on the bar: the ones Curva starts with, or those the user has chosen for a
//! group. The choices are kept with the settings, a list for each group that was changed.

use super::{CommandTab, SHEET_GROUP, TAB_GROUPS, TRANSFORM};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The name Transform's choices are kept under; the others go by their tab's name.
const TRANSFORM_KEY: &str = "ui.tab_group.transform";

/// What the user has changed on the bar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarChoices {
    /// The groups changed, each with the commands it shows, in order.
    groups: BTreeMap<String, Vec<String>>,
    /// Whether the commands stand there without their names, which show on hover.
    pub(crate) no_names: bool,
}

/// A group on the bar: a tab's, or Transform, which every tab shows.
#[derive(Clone, Copy)]
pub(crate) enum BarGroup {
    Tab(&'static CommandTab),
    Transform,
}

impl BarGroup {
    /// Its name's key, which its choices are kept under.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Tab(tab) => tab.name,
            Self::Transform => TRANSFORM_KEY,
        }
    }

    /// What it shows until the user chooses.
    fn standard(self) -> &'static [&'static str] {
        match self {
            Self::Tab(tab) => tab.first,
            Self::Transform => TRANSFORM,
        }
    }
}

impl BarChoices {
    /// The commands `group` shows, in order. A name Curva no longer has is left out.
    pub(crate) fn shown(&self, group: BarGroup) -> Vec<&'static str> {
        match self.groups.get(group.name()) {
            Some(chosen) => chosen
                .iter()
                .filter_map(|name| curva_commands::commands::resolve(name))
                .map(|command| command.name)
                .collect(),
            None => group.standard().to_vec(),
        }
    }

    /// Whether `command` stands in `group`.
    pub(crate) fn has(&self, group: BarGroup, command: &str) -> bool {
        self.shown(group).contains(&command)
    }

    /// The group `command`, one of `tab`'s, stands in: its own tab's, Transform or another tab's.
    pub(crate) fn group_of(&self, tab: &'static CommandTab, command: &str) -> Option<BarGroup> {
        let groups = TAB_GROUPS.iter().chain([&SHEET_GROUP]);
        let others = groups.flat_map(|group| group.tabs);
        [BarGroup::Tab(tab), BarGroup::Transform]
            .into_iter()
            .chain(others.map(BarGroup::Tab))
            .find(|group| self.has(*group, command))
    }

    /// Puts `command` at the end of `group`, if it is not there yet.
    pub(crate) fn add(&mut self, group: BarGroup, command: &str) {
        if !self.has(group, command) {
            self.insert(group, command, usize::MAX);
        }
    }

    /// Puts `command` in `group` before the one now at `before`, or at its end when there are
    /// fewer; one that is in the group already moves there.
    pub(crate) fn insert(&mut self, group: BarGroup, command: &str, before: usize) {
        let Some(command) = curva_commands::commands::resolve(command) else {
            return;
        };
        let mut shown = self.shown(group);
        let mut before = before.min(shown.len());
        if let Some(now) = shown.iter().position(|name| *name == command.name) {
            shown.remove(now);
            before -= usize::from(now < before);
        }
        shown.insert(before, command.name);
        self.set(group, &shown);
    }

    /// Takes `command` off `group`.
    pub(crate) fn remove(&mut self, group: BarGroup, command: &str) {
        let mut shown = self.shown(group);
        shown.retain(|name| *name != command);
        self.set(group, &shown);
    }

    /// Back to the bar Curva starts with.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether the user has changed anything.
    pub(crate) fn changed(&self) -> bool {
        *self != Self::default()
    }

    /// Keeps `shown` for `group`; what is the standard again is not kept, so that a later Curva
    /// may change it.
    fn set(&mut self, group: BarGroup, shown: &[&str]) {
        if shown == group.standard() {
            self.groups.remove(group.name());
        } else {
            let names = shown.iter().map(|name| (*name).to_owned()).collect();
            self.groups.insert(group.name().to_owned(), names);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_put_on_and_taken_off_gives_the_same_bar_back() {
        let curves = BarGroup::Tab(&TAB_GROUPS[0].tabs[0]);
        let mut bar = BarChoices::default();
        let before = bar.shown(curves);
        assert!(!bar.has(curves, "Helix"));
        bar.add(curves, "Helix");
        bar.add(curves, "Helix");
        assert_eq!(bar.shown(curves).last(), Some(&"Helix"));
        assert_eq!(bar.shown(curves).len(), before.len() + 1);
        assert_eq!(bar.shown(BarGroup::Transform), TRANSFORM, "the others stay");
        bar.remove(curves, "Helix");
        assert_eq!(bar.shown(curves), before);
        assert_eq!(bar, BarChoices::default(), "and nothing is kept");
    }

    #[test]
    fn a_command_moves_along_its_group_and_can_stand_in_another() {
        let mut bar = BarChoices::default();
        bar.insert(BarGroup::Transform, "Move", 3);
        assert_eq!(
            bar.shown(BarGroup::Transform),
            ["Copy", "Rotate", "Move", "Scale", "Trim"]
        );
        bar.insert(BarGroup::Transform, "Move", 0);
        assert_eq!(bar, BarChoices::default(), "back where it was");
        bar.insert(BarGroup::Transform, "Move", 1);
        assert_eq!(bar, BarChoices::default(), "let go beside itself");
        let curves = &TAB_GROUPS[0].tabs[0];
        assert!(bar.group_of(curves, "Helix").is_none());
        bar.insert(BarGroup::Transform, "Helix", 2);
        assert_eq!(bar.shown(BarGroup::Transform)[2], "Helix");
        let stands = bar.group_of(curves, "Helix").unwrap();
        assert_eq!(stands.name(), TRANSFORM_KEY);
    }

    #[test]
    fn the_choices_are_kept_and_an_unknown_command_is_left_out() {
        let mut bar = BarChoices::default();
        bar.add(BarGroup::Transform, "Mirror");
        bar.remove(BarGroup::Transform, "Trim");
        let kept = serde_json::to_string(&bar).unwrap();
        assert_eq!(serde_json::from_str::<BarChoices>(&kept).unwrap(), bar);
        let old = kept.replace("Mirror", "GoneCommand");
        let read: BarChoices = serde_json::from_str(&old).unwrap();
        assert_eq!(
            read.shown(BarGroup::Transform),
            ["Move", "Copy", "Rotate", "Scale"]
        );
        let mut reset = bar;
        assert!(reset.changed());
        reset.reset();
        assert_eq!(reset.shown(BarGroup::Transform), TRANSFORM);
    }
}
