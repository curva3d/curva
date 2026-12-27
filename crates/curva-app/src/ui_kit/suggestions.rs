//! Suggestions while a name is typed: the rest of the name greyed in after the typing, and the
//! list of names that fit floating above the box, as the command line's.

use eframe::egui;

/// Greys in `rest`, the part of a suggested name not yet typed, after the text in `output`.
pub(crate) fn typed_remainder(ui: &egui::Ui, output: &egui::text_edit::TextEditOutput, rest: &str) {
    ui.painter().text(
        output.galley_pos + egui::vec2(output.galley.rect.right(), 0.0),
        egui::Align2::LEFT_TOP,
        rest,
        egui::TextStyle::Body.resolve(ui.style()),
        ui.visuals().weak_text_color(),
    );
}

/// The list of `names`, its bottom left corner at `above`, the one at `highlight` marked and,
/// with `follow`, scrolled to. As wide as the longest name, one per row, never cut; ten rows,
/// then it scrolls. Each says beside it what `about` it says. Returns any clicked.
pub(crate) fn suggestions(
    ui: &egui::Ui,
    id: &str,
    above: egui::Pos2,
    names: &[&'static str],
    (highlight, follow): (usize, bool),
    about: impl Fn(&str) -> super::Description,
) -> Option<&'static str> {
    let mut clicked = None;
    egui::Area::new(ui.scope_id().with(id))
        .order(egui::Order::Foreground)
        .fixed_pos(above)
        .pivot(egui::Align2::LEFT_BOTTOM)
        .show(ui.ctx(), |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let font = egui::TextStyle::Button.resolve(ui.style());
                let widest = names
                    .iter()
                    .map(|name| super::text_width(ui, name, &font))
                    .fold(0.0, f32::max);
                ui.set_min_width(widest + 2.0 * ui.spacing().button_padding.x);
                let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
                super::scroll_list(ui, row * super::MOST_SUGGESTIONS, |ui| {
                    for (index, name) in names.iter().enumerate() {
                        let shown = super::list_item(ui, index == highlight, *name);
                        if follow && index == highlight {
                            shown.scroll_to_me(None);
                        }
                        let shown = super::described_beside(shown, || about(name));
                        if shown.clicked() {
                            clicked = Some(*name);
                        }
                    }
                });
            });
        });
    clicked
}
