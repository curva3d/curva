//! What of the command bar fits: how many commands each group shows, and whether their names do.
//! As the window narrows, the groups move commands behind their dots, then the names under the
//! icons go (`docs/specs/ui-frame.md`, step 4).

use crate::ui_kit::{BARE_BUTTON, DIVIDER_ROOM, TIGHT_GAP};
use eframe::egui;

/// How few commands a group shows before the names go.
const LEAST_NAMED: usize = 2;

/// What the bar shows at a width.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Fit {
    /// Whether the commands' names stand under their icons.
    pub(super) names: bool,
    /// How many commands each group shows.
    pub(super) counts: Vec<usize>,
}

/// The width of `count` buttons, `widths` wide with their names, and the dots after them.
fn group_width(widths: &[f32], count: usize, names: bool) -> f32 {
    let button = |width: &f32| if names { *width } else { BARE_BUTTON };
    widths[..count]
        .iter()
        .map(|width| button(width) + TIGHT_GAP)
        .sum::<f32>()
        + BARE_BUTTON
}

fn total(groups: &[Vec<f32>], fit: &Fit) -> f32 {
    let between = DIVIDER_ROOM * groups.len().saturating_sub(1) as f32;
    groups
        .iter()
        .zip(&fit.counts)
        .map(|(widths, count)| group_width(widths, *count, fit.names))
        .sum::<f32>()
        + between
}

/// What of `groups`, each command's width with its name, fits in `room`; without the names at all
/// unless `named`.
pub(super) fn fitting(room: f32, groups: &[Vec<f32>], named: bool) -> Fit {
    let mut fit = Fit {
        names: true,
        counts: Vec::new(),
    };
    for (names, least) in [(true, LEAST_NAMED), (false, 0)] {
        if names && !named {
            continue;
        }
        fit = Fit {
            names,
            counts: groups.iter().map(Vec::len).collect(),
        };
        // The fullest group gives one up at a time, so that they stay about as full.
        while total(groups, &fit) > room {
            let fullest = fit.counts.iter().copied().max().unwrap_or(0);
            if fullest <= least {
                break;
            }
            let last = fit.counts.iter().rposition(|count| *count == fullest);
            if let Some(last) = last {
                fit.counts[last] -= 1;
            }
        }
        if total(groups, &fit) <= room {
            break;
        }
    }
    fit
}

/// How much further than its buttons a group's name, `name` wide, reaches with `count` of them.
pub(super) fn past_buttons(name: f32, widths: &[f32], count: usize, names: bool) -> f32 {
    (name - group_width(widths, count, names)).max(0.0)
}

/// The most the groups' names can reach past their buttons, by the names' widths: room to keep.
pub(super) fn room_for_names(titles: &[f32], groups: &[Vec<f32>]) -> f32 {
    let past = |(title, widths): (&f32, &Vec<f32>)| {
        past_buttons(*title, widths, widths.len().min(LEAST_NAMED), true)
    };
    titles.iter().zip(groups).map(past).sum()
}

/// Where a group's buttons, dots and name go.
#[derive(Clone, Debug)]
pub(super) struct GroupPlace {
    pub(super) buttons: Vec<egui::Rect>,
    pub(super) dots: Option<egui::Rect>,
    /// From its first button to its last, over which its name is centred.
    pub(super) span: egui::Rangef,
    /// From the top of its buttons to their foot.
    pub(super) top: egui::Rangef,
}

/// The places of one group's buttons from `left`, `height` tall at `top`, with dots or without.
pub(super) fn place(
    (left, top, height): (f32, f32, f32),
    widths: &[f32],
    names: bool,
    dots: bool,
) -> GroupPlace {
    let mut x = left;
    let mut slot = |width: f32| {
        let rect = egui::Rect::from_min_size(egui::pos2(x, top), egui::vec2(width, height));
        x = rect.max.x + TIGHT_GAP;
        rect
    };
    let buttons: Vec<egui::Rect> = widths
        .iter()
        .map(|width| slot(if names { *width } else { BARE_BUTTON }))
        .collect();
    let dots = dots.then(|| {
        let slot = slot(BARE_BUTTON);
        egui::Rect::from_center_size(slot.center(), egui::Vec2::splat(BARE_BUTTON))
    });
    GroupPlace {
        buttons,
        dots,
        span: egui::Rangef::new(left, x - TIGHT_GAP),
        top: egui::Rangef::new(top, top + height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups() -> Vec<Vec<f32>> {
        vec![vec![50.0; 8], vec![60.0; 6], vec![55.0; 7]]
    }

    #[test]
    fn commands_go_behind_the_dots_first_and_then_the_names_go() {
        let wide = fitting(2000.0, &groups(), true);
        assert!(wide.names);
        assert_eq!(wide.counts, [8, 6, 7], "all of it when there is room");
        let mut before = wide;
        for room in (0..2000).rev() {
            let fit = fitting(room as f32, &groups(), true);
            let shown = |fit: &Fit| fit.counts.iter().sum::<usize>();
            if before.names == fit.names {
                assert!(shown(&fit) <= shown(&before), "at {room}");
            } else {
                assert!(before.names, "the names do not come back, at {room}");
                assert_eq!(before.counts, [LEAST_NAMED; 3]);
            }
            before = fit;
        }
        assert!(!before.names);
        assert_eq!(before.counts, [0, 0, 0], "only the dots");
    }

    #[test]
    fn what_fits_never_reaches_past_the_room() {
        for room in 120..1600 {
            let fit = fitting(room as f32, &groups(), true);
            assert!(total(&groups(), &fit) <= room as f32, "at {room}: {fit:?}");
        }
    }

    /// "Floors and roofs" is wider than Slab and the dots: the next group keeps clear of it.
    #[test]
    fn a_name_wider_than_its_buttons_keeps_its_room() {
        let one = vec![vec![40.0], vec![50.0; 6]];
        let buttons = 40.0 + TIGHT_GAP + BARE_BUTTON;
        assert_eq!(past_buttons(100.0, &one[0], 1, true), 100.0 - buttons);
        assert_eq!(past_buttons(20.0, &one[0], 1, true), 0.0);
        assert_eq!(room_for_names(&[100.0, 60.0], &one), 100.0 - buttons);
    }

    #[test]
    fn a_group_is_placed_as_wide_as_it_was_counted() {
        let widths = [50.0, 60.0, 44.0];
        let place = place((10.0, 0.0, 40.0), &widths, true, true);
        assert_eq!(place.buttons.len(), 3);
        let width = place.span.span();
        assert!((width - group_width(&widths, 3, true)).abs() < 0.01);
        assert_eq!(place.dots.unwrap().max.x, place.span.max);
    }
}
