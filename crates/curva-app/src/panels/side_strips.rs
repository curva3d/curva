//! The strips of the folded sides, and the button that brings the panels back while F12 has
//! hidden them.

use super::frames::PanelEvent;
use crate::layout::{Dock, GAP, Piece};
use crate::*;

/// What was done in a strip.
enum InStrip {
    /// An icon was clicked.
    Clicked(Piece),
    /// An icon is being dragged out, held this far from its corner.
    Pulled(Piece, egui::Vec2),
    /// The arrow was clicked.
    Unfold,
}

impl Curva {
    /// The strips of the folded sides, each sliding in from its edge. None while the panels are
    /// `hidden`.
    pub(super) fn side_strips(&mut self, ctx: &egui::Context, window: egui::Rect, hidden: bool) {
        for (side, id) in [(Dock::Left, "left strip"), (Dock::Right, "right strip")] {
            let there = !hidden && self.layout.is_folded(side);
            let slide = egui::Id::NULL.with(id);
            let to = f32::from(u8::from(there));
            let shown = ui_kit::glide(ctx, slide, to, ui_kit::SLIDE_TIME);
            if shown <= 0.0 {
                continue;
            }
            let rect = self.layout.strip_rect(side, window);
            let away = (1.0 - shown) * (rect.width() + 2.0 * GAP);
            let away = if side == Dock::Left { -away } else { away };
            let rect = rect.translate(egui::vec2(away, 0.0));
            match self.side_strip(ctx, side, id, rect) {
                Some(InStrip::Clicked(piece)) => {
                    self.layout = self.layout.with_icon_clicked(piece);
                    self.save_layout();
                }
                Some(InStrip::Unfold) => {
                    self.layout = self.layout.with_folded(side, false);
                    self.save_layout();
                }
                Some(InStrip::Pulled(piece, grab)) => self.pull_icon(piece, grab, window),
                None => {}
            }
        }
    }

    /// One strip at `rect`, and what was done in it.
    fn side_strip(
        &self,
        ctx: &egui::Context,
        side: Dock,
        id: &str,
        rect: egui::Rect,
    ) -> Option<InStrip> {
        let mut done = None;
        ui_kit::side_strip(ctx, id, rect, self.settings.glass, |ui| {
            for place in self.layout.on_side(side) {
                for piece in place.pieces.iter().copied() {
                    let on = !self.layout.is_tucked(place) && place.showing() == piece;
                    let name = self.text.render(&Message::new(piece.name_key()));
                    let button = ui_kit::strip_icon(ui, on, piece.entry().icon, &name);
                    ui_checks::note_spot(ctx, ("strip", piece.name_key()), button.rect);
                    if button.clicked() {
                        done = Some(InStrip::Clicked(piece));
                    } else if button.drag_started() {
                        let grab = egui::vec2(24.0, 12.0);
                        done = Some(InStrip::Pulled(piece, grab));
                    }
                    ui_kit::described_beside(button, || name.into());
                }
            }
            // The way the panels come, so away from the window's edge (owner, 22 December 2026).
            let towards = if side == Dock::Left { 1.0 } else { -1.0 };
            let about = self.about("ui.panel.unfold");
            let arrow = ui_kit::strip_arrow(ui, egui::vec2(towards, 0.0), &about.name);
            ui_checks::note_spot(ctx, ("strip", "arrow"), arrow.rect);
            if arrow.clicked() {
                done = Some(InStrip::Unfold);
            }
            ui_kit::described_beside(arrow, || about);
        });
        done
    }

    /// Begins to drag `piece` out of its strip, held `grab` from the corner of its panel.
    fn pull_icon(&mut self, piece: Piece, grab: egui::Vec2, window: egui::Rect) {
        let Some(place) = self
            .layout
            .panel_of(piece)
            .and_then(|p| self.layout.place(p))
        else {
            return;
        };
        let place = place.clone();
        let (placed, _) = self.layout.arrange(window);
        let panel = placed.iter().find(|(panel, _)| *panel == place.id());
        if let Some((panel, rect)) = panel {
            let event = PanelEvent::DragStarted(grab, Some(piece));
            self.panel_event(event, *panel, &place, *rect, window);
        }
    }

    /// The button at the top right that brings the panels back.
    pub(super) fn show_panels_button(&mut self, ctx: &egui::Context, window: egui::Rect) {
        if !self.frames.bare || self.is_focused() {
            return;
        }
        let corner = window.right_top() + egui::vec2(-GAP, GAP);
        let about = self.about("ui.panels.show");
        let icon = icons::panels::workspaces;
        let glass = self.settings.glass;
        let button = ui_kit::floating_button(ctx, "show panels", corner, glass, icon, &about.name);
        ui_checks::note_spot(ctx, ("panels", "show"), button.rect);
        if button.clicked() {
            self.toggle_panels();
        }
        ui_kit::described(button, || about);
    }
}
