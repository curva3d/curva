//! How the model's viewports share the window: one alone, two side by side or four, with dividers
//! to drag between them and each view's name and display style at its top left.

use crate::ui_kit::{
    DIVIDER_HOLD, DIVIDER_REACH, HEAD_GAP, LEAST_ACROSS, LEAST_DOWN, PANE_GAP, VIEW_TABS_HEIGHT,
};
use crate::*;

/// Which viewports show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    /// One, filling the window.
    One(usize),
    /// Two, side by side.
    Two(usize, usize),
    /// Top and Perspective above Front and Right, as in Rhino.
    Four,
}

impl Shown {
    /// The viewport that has the window to itself.
    pub(crate) fn alone(self) -> Option<usize> {
        match self {
            Self::One(pane) => Some(pane),
            _ => None,
        }
    }
}

/// Where the dividers are, as fractions of the views' room across and down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Split {
    pub(crate) across: f32,
    pub(crate) down: f32,
}

impl Split {
    pub(crate) const HALVES: Self = Self {
        across: 0.5,
        down: 0.5,
    };

    /// The dividers dragged to `at` in `area`, those `which` moves. Each view keeps some room, and
    /// half way holds a little.
    fn dragged(self, which: Divider, at: egui::Pos2, area: egui::Rect) -> Self {
        let place = |at: f32, from: f32, length: f32, least: f32| {
            let part = (at - from) / length.max(1.0);
            if (part - 0.5).abs() * length < DIVIDER_HOLD {
                0.5
            } else {
                part.clamp(least, 1.0 - least)
            }
        };
        let mut split = self;
        if which != Divider::Level {
            split.across = place(at.x, area.min.x, area.width(), LEAST_ACROSS);
        }
        if which != Divider::Upright {
            split.down = place(at.y, area.min.y, area.height(), LEAST_DOWN);
        }
        split
    }

    /// Where the dividers cross in `area`.
    fn cross(self, area: egui::Rect) -> egui::Pos2 {
        area.min + egui::vec2(area.width() * self.across, area.height() * self.down)
    }
}

/// What is dragged between the views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Divider {
    /// The one from top to bottom.
    Upright,
    /// The one from side to side.
    Level,
    /// The point where they cross.
    Both,
}

/// Where each viewport goes in `area`.
pub(crate) fn pane_rects(area: egui::Rect, shown: Shown, split: Split) -> Vec<(usize, egui::Rect)> {
    let half = PANE_GAP / 2.0;
    let at = split.cross(area);
    let left = egui::Rect::from_min_max(area.min, egui::pos2(at.x - half, area.max.y));
    let right = egui::Rect::from_min_max(egui::pos2(at.x + half, area.min.y), area.max);
    let above = |r: egui::Rect| r.with_max_y(at.y - half);
    let below = |r: egui::Rect| r.with_min_y(at.y + half);
    match shown {
        Shown::One(pane) => vec![(pane, area)],
        Shown::Two(first, second) => vec![(first, left), (second, right)],
        Shown::Four => vec![
            (0, above(left)),
            (1, above(right)),
            (2, below(left)),
            (3, below(right)),
        ],
    }
}

impl Curva {
    /// The part of a view's rectangle its model is framed in: under the view's name, when views
    /// share the window.
    pub(crate) fn under_head(&self, visible: egui::Rect, area: egui::Rect) -> egui::Rect {
        if self.shown.alone().is_some() {
            return visible;
        }
        let above = if visible.min.y > area.min.y + 1.0 {
            HEAD_GAP
        } else {
            0.0
        };
        let top = visible.min.y + above + VIEW_TABS_HEIGHT;
        visible.with_min_y(top.min(visible.center().y))
    }

    /// Between one view alone and four, as a double-click on a view's title asks.
    pub(crate) fn alone_or_four(&mut self, pane: usize) {
        self.shown = match self.shown {
            Shown::One(_) => Shown::Four,
            _ => Shown::One(pane),
        };
    }

    /// The dividers between the views in `area`, each view's name and style over its own part.
    pub(crate) fn view_frames(&mut self, ctx: &egui::Context, area: egui::Rect) {
        if self.shown.alone().is_some() {
            return;
        }
        self.dividers(ctx, area);
        if self.is_focused() {
            return;
        }
        for (pane, rect) in pane_rects(area, self.shown, self.drawn_split(ctx)) {
            let mut at = rect.min;
            if rect.min.x > area.min.x + 1.0 {
                at.x += HEAD_GAP;
            }
            if rect.min.y > area.min.y + 1.0 {
                at.y += HEAD_GAP;
            }
            self.view_head(ctx, pane, at, rect.max.x - at.x);
        }
    }

    /// The dividers' places as drawn now, gliding when they go back to halves.
    pub(crate) fn drawn_split(&self, ctx: &egui::Context) -> Split {
        let id = egui::Id::NULL.with(("view dividers", self.open_views.showing()));
        let target = egui::pos2(self.split.across, self.split.down);
        let rect = egui::Rect::from_min_max(target, target);
        if self.dragging_split {
            ui_kit::place_rect(ctx, id, rect);
            return self.split;
        }
        let at = ui_kit::glide_rect(ctx, id, rect).min;
        Split {
            across: at.x,
            down: at.y,
        }
    }

    fn dividers(&mut self, ctx: &egui::Context, area: egui::Rect) {
        let cross = self.drawn_split(ctx).cross(area);
        let four = self.shown == Shown::Four;
        let upright = egui::Rect::from_min_max(
            egui::pos2(cross.x, area.min.y),
            egui::pos2(cross.x, area.max.y),
        );
        let level = egui::Rect::from_min_max(
            egui::pos2(area.min.x, cross.y),
            egui::pos2(area.max.x, cross.y),
        );
        let point = egui::Rect::from_min_max(cross, cross);
        let mut lines = vec![(Divider::Upright, upright, "upright")];
        if four {
            // The point last, so that it is over both.
            lines.push((Divider::Level, level, "level"));
            lines.push((Divider::Both, point, "cross"));
        }
        self.dragging_split = false;
        for (which, line, name) in lines {
            let about = self.about("ui.divider");
            // The bar to hold is in the middle of the upper or left view, clear of the point.
            let hold = match which {
                Divider::Upright if four => egui::pos2(cross.x, area.min.y.midpoint(cross.y)),
                Divider::Level => egui::pos2(area.min.x.midpoint(cross.x), cross.y),
                _ => line.center(),
            };
            let response = ui_kit::view_divider(ctx, name, line, hold, about);
            ui_checks::note_spot(
                ctx,
                ("dividers", name),
                egui::Rect::from_center_size(hold, egui::Vec2::splat(DIVIDER_REACH)),
            );
            if response.double_clicked() {
                self.split = Split::HALVES;
            } else if response.dragged()
                && let Some(at) = response.interact_pointer_pos()
            {
                self.dragging_split = true;
                self.split = self.split.dragged(which, at, area);
            }
        }
    }

    /// A view's name, which opens what it looks at and its lens, and its display style.
    fn view_head(&mut self, ctx: &egui::Context, pane: usize, at: egui::Pos2, room: f32) {
        let view = &self.panes[pane];
        let name = open_views::pane_name(&self.text, view);
        let (current, camera, display) = (view.view, view.camera, view.display);
        let in_use = pane == self.active;
        let glass = self.settings.glass;
        let mut picked = None;
        let mut alone = false;
        let mut style = None;
        ui_kit::view_head(ctx, ("view head", pane), at, room, glass, |ui| {
            let opener = ui_kit::head_name(ui, &name, in_use);
            if let Some(spot) = ["0", "1", "2", "3"].get(pane) {
                ui_checks::note_spot(ui.ctx(), ("view head", spot), opener.rect);
            }
            ui_kit::described_under(&opener, || self.about("ui.open_views.tab"));
            ui_kit::popup_below(&opener, &mut |ui| {
                picked = self.view_box(ui, Some(current), Some(&camera));
                ui_kit::menu_line(ui);
                let word = self.text.render(&Message::new("ui.view.alone"));
                if ui_kit::menu_item(ui, true, &word, None).clicked() {
                    alone = true;
                    ui.close();
                }
            });
            style = self.style_menu(ui, display, ui_kit::Opener::Head, ui_kit::popup_below);
        });
        if picked.is_some() || style.is_some() {
            self.active = pane;
        }
        if let Some(picked) = picked {
            self.look(picked);
        }
        if let Some(mode) = style {
            self.panes[pane].set_display(mode);
        }
        if alone {
            self.active = pane;
            self.open_alone(pane);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(800.0, 600.0))
    }

    #[test]
    fn a_divider_leaves_every_view_some_room_and_holds_at_half() {
        let drag = |which, x, y| Split::HALVES.dragged(which, egui::pos2(x, y), area());
        assert_eq!(drag(Divider::Upright, 0.0, 100.0).across, LEAST_ACROSS);
        assert_eq!(drag(Divider::Both, 2000.0, 2000.0).down, 1.0 - LEAST_DOWN);
        // Near the middle it holds there; one divider leaves the other alone.
        assert_eq!(drag(Divider::Upright, 413.0, 100.0), Split::HALVES);
        let level = drag(Divider::Level, 100.0, 470.0);
        assert_eq!((level.across, level.down), (0.5, 0.75));
    }

    #[test]
    fn two_views_share_the_width_where_the_divider_is() {
        let split = Split {
            across: 0.25,
            down: 0.5,
        };
        let rects = pane_rects(area(), Shown::Two(3, 1), split);
        assert_eq!((rects[0].0, rects[1].0), (3, 1));
        assert_eq!(rects[0].1.max.x + PANE_GAP, rects[1].1.min.x);
        assert_eq!(rects[0].1.max.x + PANE_GAP / 2.0, 210.0);
        assert!(rects.iter().all(|(_, r)| r.height() == 600.0));
    }
}
