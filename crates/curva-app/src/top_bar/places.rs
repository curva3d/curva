//! Where everything in the top row goes, and what gives way when the window is too narrow for all
//! of it (`docs/specs/ui-frame.md`, step 3). To change what gives way first, change [`arrange`].

use crate::ui_kit::{BAR_GAP, FILE_GAP, ROW, TAB_PAD, TOP_GAP, tab_segments};
use eframe::egui;

/// The room more before each of the two buttons with words at the end.
const WORDS_GAP: f32 = BAR_GAP;

/// How wide each part of the row is, in points.
#[derive(Clone, Debug, Default)]
pub(super) struct Widths {
    /// The names of the tabs, in order.
    pub(super) tabs: Vec<f32>,
    /// The file's name with room for its dot.
    pub(super) name: f32,
    /// The folder under it, already shortened; 0 when there is none.
    pub(super) folder: f32,
    /// Search as a field.
    pub(super) search: f32,
    /// The specialization menu's button.
    pub(super) specialization: f32,
    /// Workspaces with its name.
    pub(super) workspaces: f32,
}

/// What the row shows at a width: everything, or less.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shown {
    /// Search as a field, not an icon.
    pub(super) search_field: bool,
    /// The folder under the file's name.
    pub(super) folder: bool,
    /// Workspaces with its name, not an icon alone.
    pub(super) workspaces_name: bool,
    /// How many tabs; the rest are behind the dots.
    pub(super) tabs: usize,
}

/// Where each part goes.
#[derive(Clone, Debug)]
pub(super) struct Places {
    pub(super) shown: Shown,
    pub(super) tabs: Vec<egui::Rect>,
    /// The dots that open the tabs left out.
    pub(super) dots: Option<egui::Rect>,
    pub(super) file: egui::Rect,
    pub(super) search: egui::Rect,
    pub(super) assistant: egui::Rect,
    pub(super) specialization: egui::Rect,
    pub(super) workspaces: egui::Rect,
}

impl Places {
    /// Keeps where the parts are, for the checks to click them; nothing else reads this.
    pub(super) fn note_for_checks(&self, ctx: &egui::Context) {
        let note = |name: &'static str, rect: egui::Rect| {
            crate::ui_checks::note_spot(ctx, ("top", name), rect);
        };
        if let Some(last) = self.tabs.last() {
            note("last tab", *last);
        }
        note("file", self.file);
        note("search", self.search);
        note("assistant", self.assistant);
        note("specialization", self.specialization);
        note("workspaces", self.workspaces);
    }
}

impl Widths {
    /// The width of the tabs showing and of the dots after them.
    fn tabs_width(&self, shown: Shown) -> f32 {
        let dots = if shown.tabs < self.tabs.len() {
            ROW
        } else {
            -TOP_GAP
        };
        let names = &self.tabs[..shown.tabs];
        let tab = |name: &f32| name + 2.0 * TAB_PAD + TOP_GAP;
        names.iter().map(tab).sum::<f32>() + dots
    }

    fn file_width(&self, shown: Shown) -> f32 {
        if shown.folder {
            self.name.max(self.folder)
        } else {
            self.name
        }
    }

    fn search_width(&self, shown: Shown) -> f32 {
        if shown.search_field { self.search } else { ROW }
    }

    fn workspaces_width(&self, shown: Shown) -> f32 {
        if shown.workspaces_name {
            self.workspaces
        } else {
            ROW
        }
    }

    /// Everything after the file's name: Search, the assistant, the specialization, Workspaces.
    fn end_width(&self, shown: Shown) -> f32 {
        self.search_width(shown)
            + ROW
            + self.specialization
            + self.workspaces_width(shown)
            + 3.0 * TOP_GAP
            + 2.0 * WORDS_GAP
    }

    fn total(&self, shown: Shown) -> f32 {
        self.tabs_width(shown) + self.file_width(shown) + self.end_width(shown) + 2.0 * FILE_GAP
    }

    /// What fits in `room`. As it narrows: Search becomes an icon, the folder goes, Workspaces
    /// becomes an icon, then the last tabs go behind the dots, one by one.
    fn fitting(&self, room: f32) -> Shown {
        let mut shown = Shown {
            search_field: true,
            folder: self.folder > 0.0,
            workspaces_name: true,
            tabs: self.tabs.len(),
        };
        let fits = |shown: Shown| self.total(shown) <= room;
        for give_way in [
            |shown: &mut Shown| shown.search_field = false,
            |shown: &mut Shown| shown.folder = false,
            |shown: &mut Shown| shown.workspaces_name = false,
        ] {
            if fits(shown) {
                return shown;
            }
            give_way(&mut shown);
        }
        while !fits(shown) && shown.tabs > 0 {
            shown.tabs -= 1;
        }
        shown
    }
}

/// The parts of the row in `room`, which is what the mark and the menus leave: the tabs from the
/// left, the rest from the right, and the file's name in the middle of what is left. When even that is too much,
/// the name shortens.
pub(super) fn arrange(room: egui::Rect, widths: &Widths) -> Places {
    let shown = widths.fitting(room.width());
    let row = room.center().y;
    let slot = |left: f32, width: f32| {
        egui::Rect::from_min_size(
            egui::pos2(left, row - ROW / 2.0),
            egui::vec2(width.max(0.0), ROW),
        )
    };
    let left = room.min.x + widths.tabs_width(shown);
    let dots = (shown.tabs < widths.tabs.len()).then(|| slot(left - ROW, ROW));
    let tabs = tab_segments(&widths.tabs[..shown.tabs], room.min.x)
        .into_iter()
        .map(|(from, to)| slot(from, to - from))
        .collect();
    let mut right = room.max.x;
    let mut from_right = |width: f32, more: f32| {
        right -= width;
        let place = slot(right, width);
        right -= TOP_GAP + more;
        place
    };
    let workspaces = from_right(widths.workspaces_width(shown), WORDS_GAP);
    let specialization = from_right(widths.specialization, WORDS_GAP);
    let assistant = from_right(ROW, 0.0);
    let search = from_right(widths.search_width(shown), 0.0);
    let end = search.min.x - FILE_GAP;
    // In the middle of what the tabs and Search leave.
    let from = (left + FILE_GAP).min(end);
    let width = widths.file_width(shown).min(end - from);
    let start = f32::midpoint(from, end) - width / 2.0;
    // Taller than the row's buttons, as it holds two lines.
    let file = egui::Rect::from_min_max(
        egui::pos2(start, room.min.y - BAR_GAP),
        egui::pos2(start + width, room.max.y + BAR_GAP),
    );
    Places {
        shown,
        tabs,
        dots,
        file,
        search,
        assistant,
        specialization,
        workspaces,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// About what Freeform's four tabs and a file four folders deep take.
    fn widths() -> Widths {
        Widths {
            tabs: vec![44.0, 52.0, 44.0, 58.0],
            name: 130.0,
            folder: 190.0,
            search: 200.0,
            specialization: 100.0,
            workspaces: 130.0,
        }
    }

    fn room(width: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(230.0, 22.0), egui::vec2(width, ROW))
    }

    #[test]
    fn what_gives_way_goes_in_the_order_agreed() {
        let widths = widths();
        let all = arrange(room(1400.0), &widths).shown;
        assert_eq!(
            all,
            Shown {
                search_field: true,
                folder: true,
                workspaces_name: true,
                tabs: 4
            }
        );
        // Narrowing point by point, each step down is one of these, in this order.
        let steps = [
            all,
            Shown {
                search_field: false,
                ..all
            },
            Shown {
                search_field: false,
                folder: false,
                ..all
            },
        ];
        let icons = Shown {
            search_field: false,
            folder: false,
            workspaces_name: false,
            tabs: 4,
        };
        let folded = (0..=4).rev().map(|tabs| Shown { tabs, ..icons });
        let expected: Vec<Shown> = steps.into_iter().chain(folded).collect();
        let mut seen: Vec<Shown> = Vec::new();
        for width in (200..=1400).rev() {
            let shown = arrange(room(width as f32), &widths).shown;
            if seen.last() != Some(&shown) {
                seen.push(shown);
            }
        }
        assert_eq!(seen, expected);
    }

    #[test]
    fn the_name_shortens_last() {
        let widths = widths();
        for width in 200..=1400 {
            let places = arrange(room(width as f32), &widths);
            if places.shown.tabs > 0 {
                assert!(places.file.width() >= widths.name - 0.01, "at {width}");
            }
        }
        assert!(arrange(room(330.0), &widths).file.width() < widths.name);
    }

    /// Nothing overlaps, at 1000 points wide (770 after the mark and the menus) or any other
    /// width that holds the buttons at the end.
    #[test]
    fn nothing_in_the_row_overlaps() {
        let mut long = widths();
        long.name = 900.0;
        for widths in [widths(), long] {
            for width in (300..=1800).step_by(5).chain([770]) {
                let room = room(width as f32);
                let places = arrange(room, &widths);
                let mut row = places.tabs.clone();
                row.extend(places.dots);
                row.extend([
                    places.file,
                    places.search,
                    places.assistant,
                    places.specialization,
                    places.workspaces,
                ]);
                assert!(row[0].min.x >= room.min.x - 0.01, "at {width}");
                assert!(places.workspaces.max.x <= room.max.x + 0.01, "at {width}");
                for pair in row.windows(2) {
                    assert!(
                        pair[0].max.x <= pair[1].min.x + 0.01,
                        "at {width}: {pair:?}"
                    );
                }
            }
        }
    }
}
