//! The command bar (`docs/specs/ui-frame.md`, step 4): the groups of the tab chosen in the top row,
//! each with a few commands, its name, and dots that open all of them; and Transform, which stays
//! at the right whatever the tab. What each group holds is in one list ([`TAB_GROUPS`]). To move a
//! group, add one, or change what stands on the bar at first, change the list; which commands a tab has comes from the command folders (spec
//! `docs/specs/command-groups.md` §2).

use crate::*;
use curva_commands::commands::tabs;

mod carry;
mod choices;
mod fit;
mod sheet;

pub use choices::BarChoices;
pub(crate) use choices::BarGroup;
pub(crate) use sheet::Sheet;

/// A group of tabs, chosen by its tab in the top row.
pub(crate) struct TabGroup {
    /// Its name's key in the translation file.
    pub(crate) name: &'static str,
    /// Its tabs, in order; never empty.
    pub(crate) tabs: &'static [CommandTab],
}

/// A group of commands on the bar.
pub(crate) struct CommandTab {
    /// Its name's key in the translation file.
    pub(crate) name: &'static str,
    /// Its commands, a button each.
    pub(crate) commands: &'static [&'static str],
    /// The commands that stand on the bar until the user chooses others; the rest are behind the
    /// dots.
    pub(crate) first: &'static [&'static str],
    /// The commands that start a new kind after the first, on a row of their own in the sheet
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
                first: &[
                    "Line",
                    "Polyline",
                    "Curve",
                    "Circle",
                    "Arc",
                    "Rectangle",
                    "Offset",
                    "Fillet",
                ],
                lines_before: &["Circle", "Helix", "Point", "Offset", "Extend"],
            },
            CommandTab {
                name: "ui.tab.surfaces",
                commands: tabs::SURFACES,
                first: &[
                    "PlanarSrf",
                    "ExtrudeCrv",
                    "Loft",
                    "Revolve",
                    "Sweep1",
                    "EdgeSrf",
                ],
                lines_before: &["ExtrudeCrv", "DupEdge", "EdgeSrf", "Project", "BlendSrf"],
            },
            CommandTab {
                name: "ui.tab.solids",
                commands: tabs::SOLIDS,
                first: &[
                    "Box",
                    "Sphere",
                    "Cylinder",
                    "Pipe",
                    "FilletEdge",
                    "BooleanUnion",
                ],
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
                first: &[
                    "Mesh",
                    "MeshBox",
                    "MeshSphere",
                    "ReduceMesh",
                    "QuadRemesh",
                    "MeshRepair",
                ],
                lines_before: &["ReduceMesh", "MeshBooleanUnion", "Check"],
            },
            CommandTab {
                name: "ui.tab.subd",
                commands: tabs::SUBD,
                first: &[
                    "SubDBox",
                    "SubDPlane",
                    "ToSubD",
                    "Crease",
                    "Bridge",
                    "InsertEdge",
                ],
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
                first: &["Split", "Join", "Explode", "Mirror", "Array"],
                lines_before: &["Move", "Array", "Shear"],
            },
            CommandTab {
                name: "ui.tab.organise",
                commands: tabs::ORGANISE,
                first: &["Group", "Ungroup", "Block", "Insert", "Lock"],
                lines_before: &["Block", "ChangeLayer", "Lock", "BringToFront"],
            },
            CommandTab {
                name: "ui.tab.select",
                commands: tabs::SELECT,
                first: &["SelAll", "SelNone", "Invert", "Hide", "Show"],
                lines_before: &["SelCrv", "SelSrf", "Hide"],
            },
            CommandTab {
                name: "ui.tab.analyze",
                commands: tabs::ANALYZE,
                first: &["Distance", "Length", "Area", "Volume"],
                lines_before: &["EvaluatePt", "ShowEdges", "Count"],
            },
        ],
    },
    TabGroup {
        name: "ui.tab_group.publisher",
        tabs: &[
            ANNOTATE,
            CommandTab {
                name: "ui.tab.layouts",
                commands: tabs::LAYOUTS,
                first: &[
                    "Layout",
                    "Detail",
                    "TitleBlock",
                    "ScaleBar",
                    "Print",
                    "ExportPDF",
                ],
                lines_before: &["Make2D"],
            },
        ],
    },
];

/// Text, dimensions and hatches: in Publisher, and on a sheet beside the sheet's own.
const ANNOTATE: CommandTab = CommandTab {
    name: "ui.tab.annotate",
    commands: tabs::ANNOTATE,
    first: &["Text", "Dim", "DimRadius", "DimAngle", "Leader", "Hatch"],
    lines_before: &["Leader", "DimCurveLength"],
};

/// The Sheet tab, which stands in the place of [`GIVES_WAY`] while a sheet is open.
pub(crate) static SHEET_GROUP: TabGroup = TabGroup {
    name: "ui.tab_group.sheet",
    tabs: &[
        CommandTab {
            name: "ui.tab.sheet",
            commands: tabs::LAYOUTS,
            first: &["Detail", "TitleBlock", "ScaleBar", "SheetIndex", "Print"],
            lines_before: &["Make2D"],
        },
        ANNOTATE,
    ],
};

/// The tab that gives way to Sheet: Polygon, as nothing on paper is a mesh.
const GIVES_WAY: usize = 1;

/// The tabs of the top row, in order, with a sheet open or not.
pub(crate) fn tab_groups(on_sheet: bool) -> impl Iterator<Item = &'static TabGroup> {
    TAB_GROUPS
        .iter()
        .enumerate()
        .map(move |(index, group)| match index {
            GIVES_WAY if on_sheet => &SHEET_GROUP,
            _ => group,
        })
}

/// Transform's commands: at the right of the bar, the same on every tab.
pub(crate) const TRANSFORM: &[&str] = &["Move", "Copy", "Rotate", "Scale", "Trim"];

/// What the command bar shows.
#[derive(Default)]
pub(crate) struct CommandBar {
    /// The group chosen, as an index into [`TAB_GROUPS`].
    group: usize,
    /// With a sheet open, the group that was chosen before, which comes back when it is left.
    before_sheet: Option<usize>,
    /// When the group last changed, for the fade.
    group_changed_at: f64,
    /// The empty part between the groups and Transform, by which the bar is dragged.
    pub(crate) grip: Option<egui::Rangef>,
    /// How tall its contents are with the panel's margins: the panel is made this tall when it
    /// holds them alone, so no room is wasted below the buttons.
    pub(crate) fit: f32,
    /// The sheet with every command, which the dots open.
    pub(crate) sheet: Sheet,
}

/// What was done on the bar.
#[derive(Default)]
struct Pressed {
    run: Option<&'static str>,
    /// Taken off the bar.
    off: Option<(BarGroup, &'static str)>,
    /// The dots of this group.
    dots: Option<usize>,
    /// The groups as they were drawn.
    standing: Vec<carry::Standing>,
}

impl CommandBar {
    /// The group chosen, as an index into [`TAB_GROUPS`].
    pub(crate) fn group(&self) -> usize {
        self.group
    }

    /// Whether the Sheet tab stands in the row.
    pub(crate) fn on_sheet(&self) -> bool {
        self.before_sheet.is_some()
    }

    /// The group chosen.
    fn showing(&self) -> &'static TabGroup {
        tab_groups(self.on_sheet())
            .nth(self.group)
            .unwrap_or(&TAB_GROUPS[0])
    }

    /// Brings the Sheet tab, chosen, when a sheet is opened, and the tab that was chosen before
    /// when it is left.
    pub(crate) fn follow_sheet(&mut self, open: bool, now: f64) {
        match (open, self.before_sheet) {
            (true, None) => {
                self.before_sheet = Some(self.group);
                self.choose_group(GIVES_WAY, now);
                self.group_changed_at = now;
            }
            (false, Some(before)) => {
                self.before_sheet = None;
                self.choose_group(before, now);
                self.group_changed_at = now;
            }
            _ => {}
        }
    }

    /// Chooses a group at `now`, which changes what the bar and its sheet show.
    pub(crate) fn choose_group(&mut self, group: usize, now: f64) {
        if group != self.group {
            self.group = group;
            self.group_changed_at = now;
        }
    }
}

impl Curva {
    /// The bar: the groups of the tab chosen in the top row, as many of their commands as fit,
    /// then Transform at the right. The groups fade in when the tab changes.
    pub(crate) fn command_tabs(&mut self, ui: &mut egui::Ui) {
        // Only Freeform has commands yet; the other specializations say when they come.
        if self.bar.specialization != 0 {
            ui.label(self.text.render(&Message::new("ui.specialization.later")));
            self.command_bar.grip = Some(ui.max_rect().x_range());
            return;
        }
        let now = ui.input(|input| input.time);
        let shown = top_bar::faded_in(now - self.command_bar.group_changed_at);
        if shown < 1.0 {
            ui.ctx().request_repaint();
        }
        let height = ui_kit::command_bar_height(ui);
        let size = egui::vec2(ui.available_width(), height);
        let (mut row, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        // Room for the marks that hide and close the panel.
        row.max.x -= ui_kit::TITLE_BUTTONS_ROOM;
        let mut pressed = Pressed::default();
        let transform = self.transform_group(ui, row, &mut pressed);
        row.max.x = transform - ui_kit::DIVIDER_ROOM;
        // In a layer of its own that takes no room: the row is taken already.
        let mut groups = ui.new_child(egui::UiBuilder::new().max_rect(row));
        groups.multiply_opacity(shown);
        let end = self.tab_groups(&groups, row, &mut pressed);
        self.command_bar.grip = Some(egui::Rangef::new(end, transform));
        // The panel is made exactly this tall, so nothing is left empty below the buttons.
        self.command_bar.fit = height + 2.0 * PANEL_MARGIN;
        let bar = ui.max_rect().expand(PANEL_MARGIN);
        if let Some(index) = pressed.dots {
            self.command_bar.sheet.toggle(index);
        }
        if let Some((group, name)) = pressed.off {
            self.turn_on_bar(group, name);
        }
        if let Some(name) = pressed.run {
            self.run_from_button(name);
        }
        self.carry_command(ui, bar, &pressed.standing);
        self.command_sheet(ui.ctx(), bar);
    }

    /// Transform, against the right end of `row`. Returns where it starts.
    fn transform_group(&self, ui: &egui::Ui, row: egui::Rect, pressed: &mut Pressed) -> f32 {
        let names = self.settings.bar.shown(BarGroup::Transform);
        let widths: Vec<f32> = names
            .iter()
            .map(|name| ui_kit::command_width(ui, name))
            .collect();
        let width: f32 = widths.iter().map(|width| width + ui_kit::TIGHT_GAP).sum();
        // It keeps at most half of the bar; past that its names go, as the others' do.
        let named = !self.settings.bar.no_names && width <= row.width() / 2.0;
        let width = if named {
            width
        } else {
            (ui_kit::BAR_BUTTON + ui_kit::TIGHT_GAP) * names.len() as f32
        };
        let left = row.max.x - width + ui_kit::TIGHT_GAP;
        let at = (left, row.min.y, ui_kit::BAR_BUTTON_HEIGHT);
        let place = fit::place(at, &widths, named, false);
        self.bar_group(ui, (BarGroup::Transform, &names, named), &place, pressed);
        pressed.standing.push(carry::Standing {
            group: BarGroup::Transform,
            place,
            cut: false,
        });
        left
    }

    /// The groups of the tab, from the left of `row`. Returns where they end.
    fn tab_groups(&self, ui: &egui::Ui, row: egui::Rect, pressed: &mut Pressed) -> f32 {
        let tabs = self.command_bar.showing().tabs;
        let shown: Vec<Vec<&'static str>> = tabs
            .iter()
            .map(|tab| self.settings.bar.shown(BarGroup::Tab(tab)))
            .collect();
        let widths: Vec<Vec<f32>> = shown
            .iter()
            .map(|names| {
                names
                    .iter()
                    .map(|name| ui_kit::command_width(ui, name))
                    .collect()
            })
            .collect();
        let fit = fit::fitting(row.width(), &widths, !self.settings.bar.no_names);
        let mut left = row.min.x;
        for (index, tab) in tabs.iter().enumerate() {
            let count = fit.counts[index];
            let at = (left, row.min.y, ui_kit::BAR_BUTTON_HEIGHT);
            let place = fit::place(at, &widths[index][..count], fit.names, true);
            let names = &shown[index][..count];
            self.bar_group(ui, (BarGroup::Tab(tab), names, fit.names), &place, pressed);
            if let Some(dots) = place.dots {
                let open = self.command_bar.sheet.opened_by(index);
                ui_checks::note_spot(ui.ctx(), ("dots", tab.name), dots);
                if ui_kit::command_dots(ui, dots, index, open, self.about("ui.sheet.open"))
                    .clicked()
                {
                    pressed.dots = Some(index);
                }
            }
            left = place.span.max + ui_kit::DIVIDER_ROOM;
            pressed.standing.push(carry::Standing {
                group: BarGroup::Tab(tab),
                place,
                cut: count < shown[index].len(),
            });
        }
        left - ui_kit::DIVIDER_ROOM
    }

    /// One group's buttons with its name under them.
    fn bar_group(
        &self,
        ui: &egui::Ui,
        (group, names, named): (BarGroup, &[&'static str], bool),
        place: &fit::GroupPlace,
        pressed: &mut Pressed,
    ) {
        for (name, rect) in names.iter().zip(&place.buttons) {
            let runs = self.processor.running() == Some(*name);
            let response = ui_kit::command_tile(ui, *rect, name, named, runs);
            ui_checks::note_spot(ui.ctx(), ("bar", *name), *rect);
            response.dnd_set_drag_payload(carry::Carried {
                command: name,
                from: Some(group),
            });
            if response.clicked() {
                pressed.run = Some(*name);
            }
            let response = ui_kit::described(response, || self.about_command(ui.ctx(), name));
            response.context_menu(|ui| {
                if self.bar_item(ui, true) {
                    pressed.off = Some((group, *name));
                }
            });
        }
        if let Some(first) = place.buttons.first().or(place.dots.as_ref()) {
            let top = first
                .min
                .y
                .min(place.buttons.first().map_or(f32::INFINITY, |b| b.min.y))
                + ui_kit::BAR_BUTTON_HEIGHT
                + ui_kit::TIGHT_GAP;
            let name = self.text.render(&Message::new(group.name()));
            ui_kit::command_group_name(ui, place.span, top, &name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_tab() -> impl Iterator<Item = &'static CommandTab> {
        let groups = TAB_GROUPS.iter().chain([&SHEET_GROUP]);
        groups.flat_map(|group| group.tabs)
    }

    #[test]
    fn a_sheet_brings_its_tab_and_leaving_it_the_one_before() {
        let mut bar = CommandBar::default();
        bar.choose_group(2, 0.0);
        bar.follow_sheet(false, 1.0);
        assert_eq!((bar.group(), bar.on_sheet()), (2, false));
        bar.follow_sheet(true, 1.0);
        assert_eq!(bar.showing().tabs[0].name, "ui.tab.sheet");
        // Another tab chosen on the sheet stays while it is open.
        bar.choose_group(3, 2.0);
        bar.follow_sheet(true, 2.0);
        assert_eq!(bar.group(), 3);
        bar.follow_sheet(false, 3.0);
        assert_eq!((bar.group(), bar.on_sheet()), (2, false));
        let names: Vec<&str> = tab_groups(true).map(|group| group.name).collect();
        assert_eq!(names.len(), TAB_GROUPS.len(), "the row keeps its places");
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
            ..
        } in every_tab()
        {
            for start in *starts {
                let at = names.iter().position(|name| name == start);
                assert!(at.is_some_and(|at| at > 0), "{start} in {tab}");
            }
        }
    }

    /// Buttons that do not fit leave room for the dots; all show when there is room.
    #[test]
    fn the_buttons_that_do_not_fit_go_to_more() {
        let one = ui_kit::BAR_BUTTON + ui_kit::TIGHT_GAP;
        let group = vec![vec![ui_kit::BAR_BUTTON; 6]];
        assert_eq!(
            fit::fitting(one * 6.0 + ui_kit::ROW, &group, true).counts,
            [6],
            "all of them, and the dots for the rest of the tab"
        );
        assert_eq!(fit::fitting(one * 6.0, &group, true).counts, [5]);
        assert_eq!(
            fit::fitting(one * 4.0 + ui_kit::ROW, &group, true).counts,
            [4]
        );
    }

    /// What stands on the bar at first is in its tab, once, and Transform's are commands too.
    #[test]
    fn the_bar_starts_with_commands_of_its_tabs() {
        for tab in every_tab() {
            assert!(!tab.first.is_empty(), "{}", tab.name);
            for (index, name) in tab.first.iter().enumerate() {
                assert!(tab.commands.contains(name), "{name} in {}", tab.name);
                assert!(!tab.first[..index].contains(name), "{name} twice");
                assert!(!TRANSFORM.contains(name), "{name} is in Transform");
            }
        }
        for name in TRANSFORM {
            assert!(curva_commands::commands::resolve(name).is_some(), "{name}");
        }
    }
}
