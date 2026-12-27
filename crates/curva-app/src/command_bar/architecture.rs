//! What the tabs hold in the Architecture specialization: Draw, Architecture, Modify, Annotate and
//! Views (`docs/specs/ui-frame.md`, step 4). The tabs it shares with Freeform are the same ones, so
//! a command put on one stands there in both.

use super::{CommandTab, TAB_GROUPS, TabGroup, tabs};

/// The tab Architecture opens with.
pub(crate) const ARCHITECTURE_TAB: usize = 1;

/// The tabs, in order. Which commands a group of the Architecture tab has comes from
/// `commands/architecture/mod.rs`.
pub(crate) const ARCHITECTURE_GROUPS: &[TabGroup] = &[
    TabGroup {
        name: "ui.tab_group.draw",
        tabs: TAB_GROUPS[0].tabs,
    },
    TabGroup {
        name: "ui.tab_group.architecture",
        tabs: &[
            CommandTab {
                name: "ui.tab.walls",
                commands: tabs::WALLS,
                first: &["Wall", "Door", "Window"],
                lines_before: &["WallRectangle"],
            },
            CommandTab {
                name: "ui.tab.floors",
                commands: tabs::FLOORS,
                first: tabs::FLOORS,
                lines_before: &[],
            },
            CommandTab {
                name: "ui.tab.levels",
                commands: tabs::LEVELS,
                first: tabs::LEVELS,
                lines_before: &[],
            },
            CommandTab {
                name: "ui.tab.members",
                commands: tabs::MEMBERS,
                first: &["Column", "Beam"],
                lines_before: &[],
            },
        ],
    },
    TabGroup {
        name: "ui.tab_group.modify",
        tabs: TAB_GROUPS[2].tabs,
    },
    TabGroup {
        name: "ui.tab_group.annotate",
        tabs: &[TAB_GROUPS[3].tabs[0]],
    },
    TabGroup {
        name: "ui.tab_group.views",
        tabs: &[
            CommandTab {
                name: "ui.tab.views",
                commands: tabs::VIEWS,
                first: &["Top", "Perspective", "4View", "NamedView", "ZoomExtents"],
                lines_before: &["ZoomExtents", "SetDisplayMode"],
            },
            CommandTab {
                name: "ui.tab.sections",
                commands: tabs::SECTIONS,
                first: tabs::SECTIONS,
                lines_before: &[],
            },
            TAB_GROUPS[3].tabs[1],
        ],
    },
];
