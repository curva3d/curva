//! The Section group in Properties, for the solids selected (spec `layouts.md` §3). By layer
//! (the default) takes the layer's style, or the clipping plane's; Own sets the solid's own fill
//! colour and hatch pattern, scale and angle. One change is one undo step, for every solid
//! selected, and it sets them all to the style shown from the first.

use crate::*;
use curva_document::clipping::SectionFill;
use curva_document::section::{SectionHatch, SectionStyle};

impl Curva {
    /// The Section group, when one of the selected objects is a solid.
    pub(crate) fn section_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let state = self.doc.state();
        let solids: Vec<u64> = selection
            .iter()
            .filter_map(|&id| state.object(id))
            .filter(|o| o.shape.body().is_some_and(|b| b.is_solid()))
            .map(|o| o.id)
            .collect();
        let Some(&first) = solids.first() else {
            return;
        };
        let current = state.object(first).and_then(|o| o.section.clone());
        let patterns: Vec<String> = state.patterns().into_iter().map(|p| p.name).collect();

        let say = |key: &'static str| self.text.render(&Message::new(key));
        let by_layer = say("ui.section.by_layer");
        let own = say("ui.section.own");
        let no_fill = say("ui.clipping.no_fill");
        let solid_fill = say("ui.clipping.solid_fill");
        let fill_colour = say("ui.section.fill_colour");
        let hatch_word = say("ui.section.hatch");
        let pattern_word = say("ui.section.pattern");
        let scale_word = say("ui.section.scale");
        let angle_word = say("ui.section.angle");
        ui_kit::section(ui, say("ui.section.title"));

        let mut own_on = current.is_some();
        let mut style = current.clone().unwrap_or_else(|| SectionStyle {
            fill: SectionFill::default(),
            hatch: None,
        });
        ui.horizontal(|ui| {
            ui_kit::either(ui, &mut own_on, [by_layer, own]);
        });
        let mut next = None;
        if own_on {
            let mut filled = matches!(style.fill, SectionFill::Solid(_));
            let mut colour = match style.fill {
                SectionFill::Solid(colour) => colour,
                SectionFill::None => [0.55, 0.56, 0.6],
            };
            ui.horizontal(|ui| {
                ui_kit::either(ui, &mut filled, [no_fill, solid_fill]);
                if filled {
                    ui.label(fill_colour);
                    ui.color_edit_button_rgb(&mut colour);
                }
            });
            style.fill = if filled {
                SectionFill::Solid(colour)
            } else {
                SectionFill::None
            };

            let words = HatchWords {
                hatch: hatch_word,
                pattern: pattern_word,
                scale: scale_word,
                angle: angle_word,
            };
            style.hatch = hatch_row(ui, style.hatch.take(), &patterns, words);
            next = Some(style);
        }
        if next != current {
            self.undoable(|doc| doc.set_section_style(&solids, next));
        }
    }
}

/// The labels of the hatch row.
struct HatchWords {
    hatch: String,
    pattern: String,
    scale: String,
    angle: String,
}

/// The hatch row: a toggle, then the pattern, scale and angle while it is on. Returns the hatch
/// it leaves, `None` when it is off.
fn hatch_row(
    ui: &mut egui::Ui,
    hatch: Option<SectionHatch>,
    patterns: &[String],
    words: HatchWords,
) -> Option<SectionHatch> {
    let mut hatched = hatch.is_some();
    let mut pattern = hatch.as_ref().map_or_else(
        || patterns.first().cloned().unwrap_or_default(),
        |h| h.pattern.clone(),
    );
    let mut scale = hatch.as_ref().map_or(1.0, |h| h.scale);
    let mut angle = hatch.as_ref().map_or(0.0, |h| h.rotation.to_degrees());
    ui.horizontal(|ui| {
        ui_kit::toggle(ui, &mut hatched, words.hatch);
        if hatched {
            ui_kit::labelled_dropdown(ui, words.pattern, pattern.clone(), |ui| {
                for name in patterns {
                    ui_kit::pick(ui, &mut pattern, name.clone(), name.clone());
                }
            });
            ui.label(words.scale);
            ui.add(
                egui::DragValue::new(&mut scale)
                    .range(0.01..=1000.0)
                    .speed(0.01),
            );
            ui.label(words.angle);
            ui.add(
                egui::DragValue::new(&mut angle)
                    .range(-360.0..=360.0)
                    .suffix("°"),
            );
        }
    });
    hatched.then(|| SectionHatch {
        pattern,
        scale,
        rotation: angle.to_radians(),
    })
}
