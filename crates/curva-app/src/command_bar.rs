//! The command bar (`docs/specs/ui-frame.md`, step 4): the groups of the tab chosen in the top row,
//! each with a few commands, its name, and dots that open all of them; and Transform, which stays
//! at the right whatever the tab. What each group holds is in one list ([`TAB_GROUPS`]). To move a
//! group, add one, or change what stands on the bar at first, change the list; which commands a tab has comes from the command folders (spec
//! `docs/specs/command-groups.md` §2).

use crate::*;
use curva_commands::commands::tabs;

mod architecture;
mod carry;
mod choices;
mod fit;
mod islands;
mod sheet;

pub(crate) use architecture::{ARCHITECTURE_GROUPS, ARCHITECTURE_TAB};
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
#[derive(Clone, Copy)]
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

/// The tabs of the specialization at `index` of [`top_bar::SPECIALIZATIONS`]; none for those
/// that have no commands yet.
const fn own_groups(index: usize) -> &'static [TabGroup] {
    match index {
        0 => TAB_GROUPS,
        1 => ARCHITECTURE_GROUPS,
        _ => &[],
    }
}

/// Every group of commands there is, once: Freeform's, then the ones only Architecture has.
pub(crate) fn every_tab() -> impl Iterator<Item = &'static CommandTab> {
    let freeform = || TAB_GROUPS.iter().flat_map(|group| group.tabs);
    let others = ARCHITECTURE_GROUPS.iter().flat_map(|group| group.tabs);
    freeform().chain(others.filter(move |tab| freeform().all(|known| known.name != tab.name)))
}

/// The name of the tab command `name` stands in, the first of them when there are more, or of the
/// menu that has it.
pub(crate) fn tab_name(name: &str) -> Option<&'static str> {
    match name {
        "New" | "Open" | "Save" | "SaveAs" | "SaveAsTemplate" | "Import" | "Export"
        | "ExportSelected" | "Print" => Some("ui.menu.file"),
        "Undo" | "Redo" => Some("ui.menu.edit"),
        _ => every_tab()
            .find(|tab| tab.commands.contains(&name))
            .map(|tab| tab.name),
    }
}

/// Freeform's tabs (owner, 22 November 2026): NURBS, Polygon, then the tabs every kind of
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
                lines_before: &["Circle", "Helix", "Point", "Offset", "Extend", "PointsOn"],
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
                lines_before: &["Move", "Array", "Align", "Shear", "SetValue"],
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
                lines_before: &[
                    "SelLast", "SelCrv", "SelSrf", "SelWall", "SelText", "SelPt", "Hide",
                ],
            },
            CommandTab {
                name: "ui.tab.analyze",
                commands: tabs::ANALYZE,
                first: &["Distance", "Length", "Area", "Volume"],
                lines_before: &[
                    "EvaluatePt",
                    "ShowEdges",
                    "Section",
                    "Intersect",
                    "Clash",
                    "Count",
                ],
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
    lines_before: &["Leader", "DimCurveLength", "AnnotationStyle", "Guide"],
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

/// The tab that gives way to Sheet: Polygon, or Architecture, as neither is drawn on paper.
const GIVES_WAY: usize = 1;

/// The tabs of the top row for the specialization at `index`, in order, with a sheet open or not.
pub(crate) fn tab_groups(index: usize, on_sheet: bool) -> impl Iterator<Item = &'static TabGroup> {
    own_groups(index)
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
    /// The group chosen, as an index into the specialization's tabs.
    group: usize,
    /// With a sheet open, the group that was chosen before, which comes back when it is left.
    before_sheet: Option<usize>,
    /// When the group last changed, for the fade.
    group_changed_at: f64,
    /// Where its islands were drawn: the tab's groups, then Transform.
    islands: Vec<egui::Rect>,
    /// What was done to the bar by Transform's island: moved, hidden or closed.
    moved: Option<crate::panels::frames::PanelEvent>,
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
    /// The group chosen, as an index into the specialization's tabs.
    pub(crate) fn group(&self) -> usize {
        self.group
    }

    /// Whether the Sheet tab stands in the row.
    pub(crate) fn on_sheet(&self) -> bool {
        self.before_sheet.is_some()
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

    /// The bar as Curva starts with it, in the specialization at `index`.
    pub(crate) fn opened(index: usize) -> Self {
        let mut bar = Self::default();
        bar.enter(index, 0.0);
        bar
    }

    /// Goes to the tab the specialization at `index` opens with.
    pub(crate) fn enter(&mut self, index: usize, now: f64) {
        let opens = if index == 1 { ARCHITECTURE_TAB } else { 0 };
        // On a sheet its own tab stays; the specialization's comes when the sheet is left.
        self.group = match &mut self.before_sheet {
            Some(before) => {
                *before = opens;
                GIVES_WAY
            }
            None => opens,
        };
        self.group_changed_at = now;
        self.sheet = Sheet::default();
    }
}

impl Curva {
    /// The bar: the groups of the tab chosen in the top row, as many of their commands as fit,
    /// then Transform at the right. The groups fade in when the tab changes.
    pub(crate) fn command_tabs(&mut self, ui: &mut egui::Ui) {
        // The specializations without commands yet say when they come.
        if self.tab_group().is_none() {
            let words = self.text.render(&Message::new("ui.specialization.later"));
            let later = ui_kit::bar_note(ui, &words);
            self.command_bar.islands = vec![islands::around(later, ui.max_rect())];
            return;
        }
        let now = ui.input(|input| input.time);
        let shown = top_bar::faded_in(now - self.command_bar.group_changed_at);
        if shown < 1.0 {
            ui.ctx().request_repaint();
        }
        let height = ui_kit::COMMAND_ROOM;
        let whole =
            egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(ui.available_width(), height));
        let mut row = whole;
        let mut pressed = Pressed::default();
        let transform = self.transform_island(ui, row, &mut pressed);
        row.max.x = transform - ui_kit::ISLANDS_APART;
        // In a layer of its own that takes no room: the row is taken already.
        let mut groups = ui.new_child(egui::UiBuilder::new().max_rect(row));
        groups.multiply_opacity(shown);
        let end = self.tab_groups(&groups, row, &mut pressed);
        // Only the groups' own island takes room, so the model shows and is used beside it.
        ui.allocate_rect(row.with_max_x(end), egui::Sense::hover());
        self.command_bar.islands = vec![
            islands::around(row.with_max_x(end), whole),
            islands::around(whole.with_min_x(transform), whole),
        ];
        // The panel is made exactly this tall, so nothing is left empty below the buttons.
        self.command_bar.fit = height + 2.0 * ui_kit::COMMAND_PAD;
        let bar = ui.max_rect().expand(ui_kit::COMMAND_PAD);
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

    /// The tab chosen in the top row; none while the specialization has no commands yet.
    pub(crate) fn tab_group(&self) -> Option<&'static TabGroup> {
        let bar = &self.command_bar;
        tab_groups(self.settings.specialization, bar.on_sheet()).nth(bar.group)
    }

    /// Where Transform starts against the right end of `row`, and whether its names show.
    fn transform_place(&self, ui: &egui::Ui, row: egui::Rect) -> (f32, bool) {
        let names = self.settings.bar.shown(BarGroup::Transform);
        let width: f32 = names
            .iter()
            .map(|name| ui_kit::command_width(ui, name) + ui_kit::TIGHT_GAP)
            .sum();
        // It keeps at most half of the bar; past that its names go, as the others' do.
        let named = !self.settings.bar.no_names && width <= row.width() / 2.0;
        let width = if named {
            width
        } else {
            (ui_kit::BARE_BUTTON + ui_kit::TIGHT_GAP) * names.len() as f32
        };
        (row.max.x - width + ui_kit::TIGHT_GAP, named)
    }

    /// Transform, against the right end of `row`.
    fn transform_group(&self, ui: &egui::Ui, row: egui::Rect, pressed: &mut Pressed) {
        let names = self.settings.bar.shown(BarGroup::Transform);
        let widths: Vec<f32> = names
            .iter()
            .map(|name| ui_kit::command_width(ui, name))
            .collect();
        let (left, named) = self.transform_place(ui, row);
        let at = (left, row.min.y, ui_kit::BAR_BUTTON_HEIGHT);
        let place = fit::place(at, &widths, named, false);
        self.bar_group(ui, (BarGroup::Transform, &names, named), &place, pressed);
        pressed.standing.push(carry::Standing {
            group: BarGroup::Transform,
            place,
            cut: false,
        });
    }

    /// The groups of the tab, from the left of `row`. Returns where they end.
    fn tab_groups(&self, ui: &egui::Ui, row: egui::Rect, pressed: &mut Pressed) -> f32 {
        let tabs = self.tab_group().map_or(&[][..], |group| group.tabs);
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
        let titles: Vec<f32> = tabs
            .iter()
            .map(|tab| self.text.render(&Message::new(tab.name)))
            .map(|name| ui_kit::text_width(ui, &name, &ui_kit::caption_font()))
            .collect();
        let room = row.width() - fit::room_for_names(&titles, &widths);
        let fit = fit::fitting(room, &widths, !self.settings.bar.no_names);
        let mut left = row.min.x;
        for (index, tab) in tabs.iter().enumerate() {
            let count = fit.counts[index];
            // A name wider than its buttons has them over its middle.
            let past = fit::past_buttons(titles[index], &widths[index], count, fit.names) / 2.0;
            let at = (left + past, row.min.y, ui_kit::BAR_BUTTON_HEIGHT);
            let place = fit::place(at, &widths[index][..count], fit.names, true);
            // In a window too narrow for even every group's dots, the last groups are left to the
            // sheet, which any dots open and which lists them all.
            if index > 0 && place.span.max + past > row.max.x {
                break;
            }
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
            left = place.span.max + past + ui_kit::DIVIDER_ROOM;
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
        if !place.buttons.is_empty() || place.dots.is_some() {
            let room = egui::Rect::from_x_y_ranges(place.span, place.top);
            let room = room.with_max_y(place.top.min + ui_kit::COMMAND_ROOM);
            let name = self.text.render(&Message::new(group.name()));
            ui_kit::command_group_name(ui, place.span, room, &name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_brings_its_tab_and_leaving_it_the_one_before() {
        let mut bar = CommandBar::default();
        bar.choose_group(2, 0.0);
        bar.follow_sheet(false, 1.0);
        assert_eq!((bar.group(), bar.on_sheet()), (2, false));
        bar.follow_sheet(true, 1.0);
        for index in [0, 1] {
            let shown = tab_groups(index, bar.on_sheet()).nth(bar.group()).unwrap();
            assert_eq!(shown.tabs[0].name, "ui.tab.sheet");
        }
        assert_eq!(tab_groups(2, true).count(), 0, "Urban has none yet");
        // Another tab chosen on the sheet stays while it is open.
        bar.choose_group(3, 2.0);
        bar.follow_sheet(true, 2.0);
        assert_eq!(bar.group(), 3);
        bar.follow_sheet(false, 3.0);
        assert_eq!((bar.group(), bar.on_sheet()), (2, false));
        let names: Vec<&str> = tab_groups(0, true).map(|group| group.name).collect();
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
        } in every_tab().chain(SHEET_GROUP.tabs)
        {
            assert!(!names.is_empty(), "{tab} is empty");
            for name in *names {
                let found = curva_commands::commands::resolve(name).map(|def| def.name);
                assert_eq!(found, Some(*name), "{name} in {tab}");
            }
        }
    }

    #[test]
    fn architecture_opens_with_its_own_tab_and_shares_the_others() {
        let own = &ARCHITECTURE_GROUPS[ARCHITECTURE_TAB];
        assert_eq!(own.name, "ui.tab_group.architecture");
        assert!(own.tabs[0].first.contains(&"Wall"));
        let mut names: Vec<&str> = every_tab().map(|tab| tab.name).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "each group once");
        assert!(names.contains(&"ui.tab.walls") && names.contains(&"ui.tab.mesh"));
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
        } in every_tab().chain(SHEET_GROUP.tabs)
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
            fit::fitting(one * 6.0 + ui_kit::BARE_BUTTON, &group, true).counts,
            [6],
            "all of them, and the dots for the rest of the tab"
        );
        assert_eq!(fit::fitting(one * 6.0, &group, true).counts, [5]);
        assert_eq!(
            fit::fitting(one * 4.0 + ui_kit::BARE_BUTTON, &group, true).counts,
            [4]
        );
    }

    /// What stands on the bar at first is in its tab, once, and Transform's are commands too.
    #[test]
    fn the_bar_starts_with_commands_of_its_tabs() {
        for tab in every_tab().chain(SHEET_GROUP.tabs) {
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

    /// Every command can be found by looking: in a group of the bar and its sheet, or in a menu.
    /// Only those that wait for the display's move to Bevy are left out, as they do nothing yet.
    #[test]
    fn every_command_has_a_place() {
        let homeless: Vec<&str> = curva_commands::commands::COMMANDS
            .iter()
            .map(|def| def.name)
            .filter(|name| tab_name(name).is_none() && !["Zebra", "DraftAnalysis"].contains(name))
            .collect();
        assert!(homeless.is_empty(), "in no group or menu: {homeless:?}");
    }
}
