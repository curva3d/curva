//! What is on the command bar: its groups, their tabs, and each tab's buttons with the thin lines
//! between them, all in one list ([`TAB_GROUPS`]). To move a tab, add one or change where its
//! buttons break, change the list; which commands a tab has comes from the command folders (spec
//! `docs/specs/command-groups.md` §2).

use crate::*;
use curva_commands::commands::tabs;

/// A group of tabs, chosen in the row of groups.
pub(crate) struct TabGroup {
    /// Its name's key in the translation file.
    pub(crate) name: &'static str,
    /// Its tabs, in order; never empty.
    pub(crate) tabs: &'static [CommandTab],
}

/// A tab of command buttons.
pub(crate) struct CommandTab {
    /// Its name's key in the translation file.
    pub(crate) name: &'static str,
    /// Its commands, a button each.
    pub(crate) commands: &'static [&'static str],
    /// The commands that start a group of buttons after the first, with a thin line before each
    /// (owner, 23 November 2026: commands in groups, not one long row).
    pub(crate) lines_before: &'static [&'static str],
}

/// The command bar (owner, 22 November 2026): NURBS, Polygon, then the tabs every kind of
/// geometry shares, in Modify and Publisher.
pub(crate) const TAB_GROUPS: &[TabGroup] = &[
    TabGroup {
        name: "ui.tab_group.nurbs",
        tabs: &[
            CommandTab {
                name: "ui.tab.curves",
                commands: tabs::CURVES,
                lines_before: &["Circle", "Helix", "Point", "Offset", "Extend"],
            },
            CommandTab {
                name: "ui.tab.surfaces",
                commands: tabs::SURFACES,
                lines_before: &["ExtrudeCrv", "DupEdge", "EdgeSrf", "Project", "BlendSrf"],
            },
            CommandTab {
                name: "ui.tab.solids",
                commands: tabs::SOLIDS,
                lines_before: &["Pipe", "BooleanUnion"],
            },
        ],
    },
    TabGroup {
        name: "ui.tab_group.polygon",
        tabs: &[
            CommandTab {
                name: "ui.tab.mesh",
                commands: tabs::MESH,
                lines_before: &["ReduceMesh", "MeshBooleanUnion", "Check"],
            },
            CommandTab {
                name: "ui.tab.subd",
                commands: tabs::SUBD,
                lines_before: &["ToSubD", "Crease"],
            },
        ],
    },
    TabGroup {
        name: "ui.tab_group.modify",
        tabs: &[
            CommandTab {
                name: "ui.tab.edit",
                commands: tabs::EDIT,
                lines_before: &["Move", "Array", "Shear"],
            },
            CommandTab {
                name: "ui.tab.organise",
                commands: tabs::ORGANISE,
                lines_before: &["Block", "ChangeLayer", "Lock", "BringToFront"],
            },
            CommandTab {
                name: "ui.tab.select",
                commands: tabs::SELECT,
                lines_before: &["SelCrv", "SelSrf", "Hide"],
            },
            CommandTab {
                name: "ui.tab.analyze",
                commands: tabs::ANALYZE,
                lines_before: &["EvaluatePt", "ShowEdges", "Count"],
            },
        ],
    },
    TabGroup {
        name: "ui.tab_group.publisher",
        tabs: &[
            CommandTab {
                name: "ui.tab.annotate",
                commands: tabs::ANNOTATE,
                lines_before: &["Leader", "DimCurveLength"],
            },
            CommandTab {
                name: "ui.tab.layouts",
                commands: tabs::LAYOUTS,
                lines_before: &["Make2D"],
            },
        ],
    },
];

/// What the command bar shows.
#[derive(Default)]
pub(crate) struct CommandBar {
    /// The group chosen, as an index into [`TAB_GROUPS`].
    group: usize,
    /// The tab last used in each group, opened again when that group is chosen.
    tab_of: [usize; TAB_GROUPS.len()],
    /// When the group last changed, for the tabs' fade.
    group_changed_at: f64,
    /// How wide the groups' row is, so the title row's grip starts after it.
    pub(crate) groups_width: f32,
    /// How tall its contents are with the panel's margins: the panel is made this tall when it
    /// holds them alone, so no room is wasted below the buttons.
    pub(crate) fit: f32,
}

/// How many of `names` fit in `room` as buttons with their group lines, leaving `reserve` for
/// the More menu when not all do.
fn buttons_that_fit(names: &[&str], starts: &[&str], room: f32, reserve: f32) -> usize {
    let width = |count: usize| -> f32 {
        names[..count]
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let line = if index > 0 && starts.contains(name) {
                    ui_kit::DIVIDER_ROOM
                } else {
                    0.0
                };
                line + ui_kit::COMMAND_BUTTON + ui_kit::TIGHT_GAP
            })
            .sum()
    };
    if width(names.len()) <= room {
        return names.len();
    }
    (0..names.len())
        .rev()
        .find(|&count| width(count) <= room - reserve)
        .unwrap_or(0)
}

/// The buttons of one tab in groups, as many as fit, the rest in a More menu at the end, so the
/// row never scrolls sideways (Apple's guidelines; owner, 23 November 2026). Returns the command
/// clicked.
fn command_buttons_row(ui: &mut egui::Ui, tab: &CommandTab, more: &str) -> Option<&'static str> {
    let (names, starts) = (tab.commands, tab.lines_before);
    let mut chosen = None;
    let shown = buttons_that_fit(names, starts, ui.available_width(), ui_kit::MORE_ROOM);
    ui.horizontal(|ui| {
        ui_kit::with_gap(ui, ui_kit::TIGHT_GAP, |ui| {
            for (index, name) in names[..shown].iter().enumerate() {
                if index > 0 && starts.contains(name) {
                    ui_kit::divider(ui);
                }
                if command_button(ui, name).clicked() {
                    chosen = Some(*name);
                }
            }
            if shown < names.len() {
                ui.add_space(ui_kit::ITEM_GAP);
                ui.menu_button(more, |ui| {
                    for name in &names[shown..] {
                        if ui_kit::menu_item(ui, true, (*name).to_owned(), None).clicked() {
                            chosen = Some(*name);
                            ui.close();
                        }
                    }
                });
            }
        });
    });
    chosen
}

impl Curva {
    /// The command tabs, as the owner chose (option E, 22 November 2026): the groups (NURBS,
    /// Polygon, Modify, Publisher) in a row across the top, in the title row's place, with an
    /// mark that slides to the one chosen; its tabs below, fading in when the group changes;
    /// then the chosen tab's buttons. Each group keeps the tab last used in it.
    pub(crate) fn command_tabs(&mut self, ui: &mut egui::Ui) {
        // Only Freeform has commands yet; the other specializations say when they come.
        if self.bar.specialization != 0 {
            ui.label(self.text.render(&Message::new("ui.specialization.later")));
            return;
        }
        let group = self.command_bar.group;
        let tab = self.command_bar.tab_of[group];
        // The tabs and buttons fade in when the group changes, while the groups stay put.
        let now = ui.input(|input| input.time);
        let shown = ((now - self.command_bar.group_changed_at) / GROUP_FADE).clamp(0.0, 1.0) as f32;
        if shown < 1.0 {
            ui.ctx().request_repaint();
        }
        // The groups and the chosen group's tabs share one row (owner, 23 November 2026).
        let row = ui.horizontal(|ui| {
            self.tab_groups_row(ui, group);
            ui_kit::divider(ui);
            ui.scope(|ui| {
                ui.multiply_opacity(shown);
                for (index, shown) in TAB_GROUPS[group].tabs.iter().enumerate() {
                    let label = self.text.render(&Message::new(shown.name));
                    if ui_kit::tab(ui, tab == index, label).clicked() {
                        self.command_bar.tab_of[group] = index;
                    }
                }
            });
        });
        self.command_bar.groups_width = row.response.rect.width();
        ui.scope(|ui| {
            ui.multiply_opacity(shown);
            let more = self.text.render(&Message::new("ui.more"));
            let chosen = command_buttons_row(ui, &TAB_GROUPS[group].tabs[tab], &more);
            if let Some(name) = chosen {
                self.run_from_button(name);
            }
        });
        // The panel is made exactly this tall, so nothing is left empty below the buttons.
        self.command_bar.fit = ui.min_rect().height() + 2.0 * PANEL_MARGIN;
    }

    /// The groups as a segmented control, the chosen one marked; a click on another opens the tab
    /// last used in it.
    fn tab_groups_row(&mut self, ui: &mut egui::Ui, group: usize) {
        let names: Vec<String> = TAB_GROUPS
            .iter()
            .map(|group| self.text.render(&Message::new(group.name)))
            .collect();
        let clicked = ui_kit::segmented(ui, &names, group);
        if let Some(index) = clicked {
            self.command_bar.group = index;
            self.command_bar.group_changed_at = ui.input(|input| input.time);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_tab() -> impl Iterator<Item = &'static CommandTab> {
        TAB_GROUPS.iter().flat_map(|group| group.tabs)
    }

    #[test]
    fn the_groups_hold_every_tab_once_in_order() {
        // NURBS, Polygon, Modify and Publisher, one after the other, with nothing left out.
        let mut names: Vec<&str> = Vec::new();
        for group in TAB_GROUPS {
            assert!(!group.tabs.is_empty(), "{} has tabs", group.name);
            names.extend(group.tabs.iter().map(|tab| tab.name));
        }
        let before = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), before, "no tab is there twice");
        let has = |group: usize, name| TAB_GROUPS[group].tabs.iter().any(|tab| tab.name == name);
        assert!(has(1, "ui.tab.subd"), "SubD is a Polygon tab");
        assert!(has(3, "ui.tab.layouts"), "Layouts is a Publisher tab");
    }

    #[test]
    fn every_command_button_names_a_command_and_each_tab_has_some() {
        for CommandTab {
            name: tab,
            commands: names,
            ..
        } in every_tab()
        {
            assert!(!names.is_empty(), "{tab} is empty");
            for name in *names {
                let found = curva_commands::commands::resolve(name).map(|def| def.name);
                assert_eq!(found, Some(*name), "{name} in {tab}");
            }
        }
    }

    /// Every group starts at a button its tab has, and not at the first, so no line is lost to a
    /// renamed command.
    #[test]
    fn every_group_starts_at_a_button_of_its_tab() {
        for CommandTab {
            name: tab,
            commands: names,
            lines_before: starts,
        } in every_tab()
        {
            for start in *starts {
                let at = names.iter().position(|name| name == start);
                assert!(at.is_some_and(|at| at > 0), "{start} in {tab}");
            }
        }
    }

    /// Buttons that do not fit leave room for More; all fit when there is room.
    #[test]
    fn the_buttons_that_do_not_fit_go_to_more() {
        let names = ["A", "B", "C", "D"];
        let one = ui_kit::COMMAND_BUTTON + ui_kit::TIGHT_GAP;
        assert_eq!(buttons_that_fit(&names, &[], one * 4.0, 80.0), 4);
        assert_eq!(buttons_that_fit(&names, &[], one * 3.0, 0.0), 3);
        assert_eq!(
            buttons_that_fit(&names, &["C"], one * 4.0, 0.0),
            3,
            "the line takes room"
        );
    }
}
