//! The pitched roof's settings, from the options of `Roof`: its form, slope, height, overhang,
//! alignment, elevation, load bearing and ridge, as OPO's roof takes them. Split out of `roof.rs` for its size.

use super::roof::{
    ALIGNMENT, ALIGNMENTS, ELEVATION, FORMS, HEIGHT, LOAD_BEARING, OVERHANG, RIDGE, SLOPE, TYPE,
};
use crate::recipe::Context;
use curva_architecture::roof_overhang;
use curva_architecture::roofs::{self, Values};

/// The settings the options ask for. Lengths are given in metres, as the roof's inputs are.
pub(super) fn settings(cx: &Context<'_>) -> Values {
    settings_on(cx, None)
}

/// The settings, with the roof's base at `walls_top` metres above its level, unless the Elevation
/// is typed: a typed Elevation always wins over the walls.
pub(super) fn settings_on(cx: &Context<'_>, walls_top: Option<f64>) -> Values {
    let typed = cx.name(TYPE);
    let form = FORMS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&typed))
        .map_or("gable", |(_, form)| form);
    let mut values = roofs::values(form, cx.number(SLOPE));
    let metres = cx.doc.state().unit.millimetres() / curva_architecture::convert::MM;
    let placement = roofs::Placement {
        ridge_height: cx.typed(HEIGHT).then(|| cx.number(HEIGHT) * metres),
        reference: cx
            .typed(ALIGNMENT)
            .then(|| reference_of(&cx.name(ALIGNMENT))),
        elevation_offset: cx
            .typed(ELEVATION)
            .then(|| cx.number(ELEVATION) * metres)
            .or(walls_top),
        load_bearing: cx.toggle(LOAD_BEARING),
        ridge: cx.typed(RIDGE).then(|| ridge_of(&cx.name(RIDGE))),
    };
    roofs::place(form, &mut values, &placement);
    // The overhang is remembered like the other options: zero leaves the roof as it was.
    roof_overhang::set_overhang(&mut values, cx.number(OVERHANG) * metres);
    values
}

/// OPO's `ridge_along` for a ridge choice: `LongSide` and `ShortSide` are the rectangle's own sides,
/// `Auto` the longer one; the older `Along` (x) and `Across` (y) are kept so saved roofs still read.
pub(super) fn ridge_of(name: &str) -> &'static str {
    match name.trim().to_ascii_lowercase().as_str() {
        "along" => "x",
        "across" => "y",
        "shortside" => "short",
        "longside" => "long",
        _ => "auto",
    }
}

/// OPO's `reference` for an alignment name; `top` when the name is not one of them.
pub(super) fn reference_of(name: &str) -> &'static str {
    ALIGNMENTS
        .iter()
        .find(|(shown, _)| shown.eq_ignore_ascii_case(name.trim()))
        .map_or("top", |(_, reference)| *reference)
}
