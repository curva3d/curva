//! The drawing aids at the bottom right: Ortho, Grid, Gumball, Planar, the object snaps and the
//! selection filter, as Rhino's status bar has them. Nothing here moves when one is switched
//! (owner, 22 December 2026).

use crate::*;

/// The aids that are switches, by their names' keys, in the order they stand in: the first four in
/// the bar, the others among the object snaps.
pub(crate) const AIDS: [&str; 6] = [
    "ui.ortho",
    "ui.grid_aid",
    "ui.gumball",
    "ui.planar",
    "ui.snap.project",
    "ui.smart_track",
];

/// The switch of a kind of snap.
fn snap_switch(snaps: &mut SnapSet, kind: SnapKind) -> &mut bool {
    match kind {
        SnapKind::End => &mut snaps.end,
        SnapKind::Mid => &mut snaps.mid,
        SnapKind::Center => &mut snaps.center,
        SnapKind::Intersection => &mut snaps.intersection,
        SnapKind::Perpendicular => &mut snaps.perpendicular,
        SnapKind::Tangent => &mut snaps.tangent,
        SnapKind::Quad => &mut snaps.quad,
        SnapKind::Point => &mut snaps.point,
        SnapKind::Near => &mut snaps.near,
        SnapKind::Knot => &mut snaps.knot,
        SnapKind::Vertex => &mut snaps.vertex,
        SnapKind::Track => &mut snaps.track,
    }
}

/// The kinds of snap, in the order they stand in.
pub(crate) const SNAP_KINDS: [SnapKind; 11] = [
    SnapKind::End,
    SnapKind::Mid,
    SnapKind::Center,
    SnapKind::Intersection,
    SnapKind::Perpendicular,
    SnapKind::Tangent,
    SnapKind::Quad,
    SnapKind::Point,
    SnapKind::Near,
    SnapKind::Knot,
    SnapKind::Vertex,
];

impl Curva {
    /// The keys of the drawing aids, whether their bar shows or not: F7 the grid, F8 ortho and F9
    /// the grid snap, as in Rhino.
    pub(crate) fn aid_keys(&mut self, ctx: &egui::Context) {
        let pressed = |key| ctx.input(|input| input.key_pressed(key));
        if pressed(egui::Key::F7) {
            self.toggle_grid();
        }
        if pressed(egui::Key::F8) {
            self.ortho = !self.ortho;
        }
        if pressed(egui::Key::F9) {
            self.grid_snap = !self.grid_snap;
        }
    }

    /// The drawing aids, side by side, or on as many rows as a panel shared with others needs.
    pub(crate) fn aids_piece(&mut self, ui: &mut egui::Ui) {
        let alone = self
            .layout
            .place(layout::Piece::Aids)
            .is_some_and(layout::Place::is_fitted_bar);
        if alone {
            let width = ui_kit::chip_line(ui, ui_kit::TIGHT_GAP, |ui| self.aids(ui));
            self.bar_width(1, width);
        } else {
            ui_kit::chip_row(ui, |ui| self.aids(ui));
        }
    }

    /// Keeps how wide what a bar holds is, for the bar to fit: the coordinates' is the first, the
    /// drawing aids' the second, the corner's the third.
    pub(crate) fn bar_width(&mut self, which: usize, width: f32) {
        let standard = [
            ui_kit::STATUS_WIDTH,
            ui_kit::AIDS_WIDTH,
            ui_kit::CORNER_WIDTH,
        ];
        let widths = self.frames.bar_widths.get_or_insert(standard);
        widths[which] = (width + 2.0 * ui_kit::PAD).ceil();
    }

    fn aids(&mut self, ui: &mut egui::Ui) {
        let [ortho, grid, gumball, planar, ..] = AIDS.map(|key| {
            let mut about = self.about(key);
            about.keys = match key {
                "ui.ortho" => "F8",
                "ui.grid_aid" => "F9",
                _ => "",
            }
            .to_owned();
            about
        });
        aid(ui, &mut self.ortho, ortho);
        aid(ui, &mut self.grid_snap, grid);
        aid(ui, &mut self.gumball_on, gumball);
        aid(ui, &mut self.planar, planar);
        self.snaps_chip(ui);
        let filter_lit = self.pick_filter.in_force() || self.filter_row;
        let about = self.about("ui.filter");
        let shown = ui_kit::aid_chip(ui, filter_lit, true, &about.name);
        let shown = ui_kit::described(shown, || about);
        self.selection_filter_panel(ui, &shown);
    }

    /// Snap, lit while the object snaps are on. It opens them: the switch for them all first, as
    /// in Rhino, then the kinds, greyed and unused while it is off, then Project and SmartTrack.
    fn snaps_chip(&mut self, ui: &mut egui::Ui) {
        let about = self.about("ui.snaps");
        let chip = ui_kit::aid_chip(ui, self.snaps.on, true, &about.name);
        ui_checks::note_spot(ui.ctx(), ("aid", "snaps"), chip.rect);
        let chip = ui_kit::described(chip, || about);
        let all = self.about("ui.osnap");
        let kinds = SNAP_KINDS.map(|kind| self.about(snap_label(kind)));
        let [.., project, track] = AIDS.map(|key| self.about(key));
        let snaps = &mut self.snaps;
        ui_kit::popup_above(&chip, ui_kit::SNAPS_WIDTH, |ui| {
            choice(ui, true, &mut snaps.on, all);
            ui.add_space(ui_kit::CHIP_GAP);
            let on = snaps.on;
            ui_kit::chip_row(ui, |ui| {
                for (kind, about) in SNAP_KINDS.into_iter().zip(kinds) {
                    choice(ui, on, snap_switch(snaps, kind), about);
                }
            });
            ui.add_space(ui_kit::CHIP_GAP);
            ui_kit::chip_row(ui, |ui| {
                // Project acts on snapped points, so it waits for the snaps too.
                choice(ui, on, &mut snaps.project, project);
                choice(ui, true, &mut snaps.track, track);
            });
        });
    }
}

/// An aid in the bar, described under the pointer.
fn aid(ui: &mut egui::Ui, on: &mut bool, about: ui_kit::Description) {
    let mut chip = ui_kit::aid_chip(ui, *on, false, &about.name);
    if chip.clicked() {
        *on = !*on;
        chip.mark_changed();
    }
    ui_kit::described(chip, || about);
}

/// A switch in a menu, greyed while it is not `enabled`, described under the pointer.
fn choice(ui: &mut egui::Ui, enabled: bool, on: &mut bool, about: ui_kit::Description) {
    let chip = ui_kit::menu_switch(ui, enabled, on, about.name.as_str());
    ui_kit::described(chip, || about);
}
