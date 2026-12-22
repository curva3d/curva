//! The list of panels: one entry for each, saying everything about it that is not its contents.
//! A new panel is its own file, its name in [`Piece`], and one entry here; the title rows, the
//! Interface settings and the arrangement all read the list.

use crate::Curva;
use crate::icons::panels::{self as icons, PanelIcon};
use crate::layout::Piece;
use crate::ui_kit::{
    self, DISPLAY_HEIGHT, DISPLAY_WIDTH, FLOATING_STANDARD, OBJECT_STYLES_WIDTH, PRINT_SIZE,
    SETTINGS_SIZE, SIDE_WIDTH, STYLES_WIDTH, Scroll,
};
use eframe::egui;

/// One panel.
pub(crate) struct Panel {
    /// Which it is, as the saved arrangement names it.
    pub(crate) piece: Piece,
    /// Its name's key in the translation file.
    pub(crate) name: &'static str,
    /// Draws its icon.
    pub(crate) icon: PanelIcon,
    /// Whether it starts on screen.
    pub(crate) start: Start,
    /// Which ways its contents scroll, or `None` when it sees to that itself.
    pub(crate) scroll: Option<Scroll>,
    /// Draws its contents.
    pub(crate) draw: fn(&mut Curva, &mut egui::Ui),
}

/// Whether a panel starts on screen, and where it opens if not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Start {
    /// On screen, where the standard arrangement (`Layout::default`) puts it. Closing it asks
    /// first, saying where to bring it back.
    Placed,
    /// On screen too, but with a command that opens it, so closing it does not ask.
    PlacedAndCalled,
    /// Closed, until a command or Settings opens it. It closes at once, without asking: running
    /// the command again brings it back (#483).
    Called(Opening),
}

/// Where a panel without a place in the standard arrangement opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Opening {
    /// In the middle of the window, at this size, as Settings.
    Middle(egui::Vec2),
    /// As a tall column this wide, beside the Layers panel.
    Column(f32),
    /// As a small one of this size at the top left, under the command bar.
    Small([f32; 2]),
}

const MIDDLE: Start = Start::Called(Opening::Middle(FLOATING_STANDARD));

/// Every panel, in their standard order.
pub(crate) const PANELS: &[Panel] = &[
    Panel {
        piece: Piece::CommandTabs,
        name: "ui.piece.operations",
        icon: icons::command_tabs,
        start: Start::Placed,
        // It is as tall as its buttons; what does not fit is behind the dots.
        scroll: None,
        draw: |app, ui| app.command_tabs(ui),
    },
    Panel {
        piece: Piece::Layers,
        name: "ui.tab.layers",
        icon: icons::layers,
        start: Start::Placed,
        scroll: Some(Scroll::Down),
        draw: |app, ui| app.layers_panel(ui),
    },
    Panel {
        piece: Piece::Properties,
        name: "ui.tab.properties",
        icon: icons::properties,
        start: Start::Placed,
        scroll: Some(Scroll::Both),
        draw: |app, ui| app.properties_panel(ui),
    },
    Panel {
        piece: Piece::Command,
        name: "ui.piece.command",
        icon: icons::command,
        start: Start::Placed,
        scroll: None,
        draw: |app, ui| app.command_piece(ui),
    },
    Panel {
        piece: Piece::Agent,
        name: "ui.piece.assistant",
        icon: icons::agent,
        start: Start::Called(Opening::Column(SIDE_WIDTH)),
        // Its list scrolls over its foot.
        scroll: None,
        draw: |app, ui| app.assistant_panel(ui),
    },
    Panel {
        piece: Piece::Display,
        name: "ui.piece.display",
        icon: icons::display,
        // The corner has the display style, and the open views' tabs what they look at.
        start: Start::Called(Opening::Small([DISPLAY_WIDTH, DISPLAY_HEIGHT])),
        scroll: None,
        draw: |app, ui| app.display_piece(ui),
    },
    Panel {
        piece: Piece::Status,
        name: "ui.piece.status",
        icon: icons::status,
        start: Start::Placed,
        scroll: None,
        draw: |app, ui| app.status_piece(ui),
    },
    Panel {
        piece: Piece::Aids,
        name: "ui.piece.aids",
        icon: icons::aids,
        start: Start::Placed,
        scroll: None,
        draw: |app, ui| app.aids_piece(ui),
    },
    Panel {
        piece: Piece::Corner,
        name: "ui.piece.corner",
        icon: icons::extents,
        start: Start::Placed,
        scroll: None,
        draw: |app, ui| app.corner_piece(ui),
    },
    Panel {
        piece: Piece::Settings,
        name: "ui.file.settings",
        icon: icons::settings,
        start: Start::Called(Opening::Middle(SETTINGS_SIZE)),
        scroll: None,
        draw: |app, ui| app.settings_piece(ui),
    },
    Panel {
        piece: Piece::Blocks,
        name: "ui.piece.blocks",
        icon: icons::blocks,
        start: MIDDLE,
        scroll: Some(Scroll::Both),
        draw: |app, ui| app.blocks_panel(ui),
    },
    Panel {
        piece: Piece::Layouts,
        name: "ui.piece.layouts",
        icon: icons::layouts,
        start: Start::PlacedAndCalled,
        // Its list scrolls under its search field.
        scroll: None,
        draw: |app, ui| app.layouts_panel(ui),
    },
    Panel {
        piece: Piece::Views,
        name: "ui.piece.views",
        icon: icons::views,
        start: Start::PlacedAndCalled,
        scroll: None,
        draw: |app, ui| app.views_panel(ui),
    },
    Panel {
        piece: Piece::AnnotationStyles,
        name: "ui.piece.annotationstyles",
        icon: icons::annotation_styles,
        start: MIDDLE,
        scroll: Some(Scroll::Down),
        draw: |app, ui| app.annotation_styles_panel(ui),
    },
    Panel {
        piece: Piece::Print,
        name: "ui.piece.print",
        icon: icons::print,
        start: Start::Called(Opening::Middle(PRINT_SIZE)),
        // Its two sides scroll by themselves.
        scroll: None,
        draw: |app, ui| app.print_panel(ui),
    },
    Panel {
        piece: Piece::Notes,
        name: "ui.piece.notes",
        icon: icons::notes,
        start: MIDDLE,
        scroll: Some(Scroll::Down),
        draw: |app, ui| app.notes_panel(ui),
    },
    Panel {
        piece: Piece::Styles,
        name: "ui.piece.styles",
        icon: icons::styles,
        start: Start::Called(Opening::Column(STYLES_WIDTH)),
        scroll: None,
        draw: |app, ui| app.style_panel(ui),
    },
    Panel {
        piece: Piece::ObjectStyles,
        name: "ui.piece.objectstyles",
        icon: icons::object_styles,
        start: Start::Called(Opening::Column(OBJECT_STYLES_WIDTH)),
        scroll: None,
        draw: |app, ui| app.object_styles_panel(ui),
    },
    Panel {
        piece: Piece::Levels,
        name: "ui.piece.levels",
        icon: icons::levels,
        start: MIDDLE,
        scroll: Some(Scroll::Down),
        draw: |app, ui| app.levels_panel(ui),
    },
];

impl Panel {
    /// Draws its contents, scrolling as it asks, so nothing it holds grows the panel past its
    /// place.
    pub(crate) fn show(&self, app: &mut Curva, ui: &mut egui::Ui) {
        match self.scroll {
            Some(way) => ui_kit::scroll(ui, way, |ui| (self.draw)(app, ui)),
            None => (self.draw)(app, ui),
        }
    }
}

impl Piece {
    /// Every piece, in the list's order.
    pub(crate) const ALL: [Self; PANELS.len()] = {
        let mut all = [Self::CommandTabs; PANELS.len()];
        let mut index = 0;
        while index < all.len() {
            all[index] = PANELS[index].piece;
            index += 1;
        }
        all
    };

    /// Its entry in the list of panels.
    pub(crate) fn entry(self) -> &'static Panel {
        PANELS
            .iter()
            .find(|panel| panel.piece == self)
            .expect("every panel is in the list")
    }

    /// Its name's key in the translation file.
    #[must_use]
    pub(crate) fn name_key(self) -> &'static str {
        self.entry().name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Layout;

    #[test]
    fn every_panel_is_in_the_list_once() {
        // Reading a name no panel has fails with the names of every one there is.
        let unknown = serde_json::from_str::<Piece>("\"?\"")
            .unwrap_err()
            .to_string();
        let names: Vec<&str> = unknown.split('`').skip(3).step_by(2).collect();
        assert!(names.contains(&"Layers"), "{unknown}");
        for name in names {
            let piece: Piece = serde_json::from_str(&format!("\"{name}\"")).unwrap();
            let entries = PANELS.iter().filter(|panel| panel.piece == piece).count();
            assert_eq!(entries, 1, "{name}");
        }
    }

    #[test]
    fn a_panel_starts_on_screen_or_closed_as_the_list_says() {
        let standard = Layout::default();
        for panel in PANELS {
            let placed = standard.is_shown(panel.piece);
            let starts = !matches!(panel.start, Start::Called(_));
            assert_eq!(placed, starts, "{:?}", panel.piece);
        }
    }
}
