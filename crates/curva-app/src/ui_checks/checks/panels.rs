//! The panel checks: panels docked, split, merged with Layers, and their width.

use super::*;

// ---- Check 6: panels, moved, merged and split with the pointer ----

/// Layouts dragged by its title to the right edge (docks there), dropped inside the Layers panel
/// (merges into its place), then the Properties tab pulled out of that place (floats alone). Hide,
/// close and restore of Layouts are the layouts check; edge resize is not run here.
pub(super) fn panels() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("open Layouts", open_layouts),
        Step::Wait(SETTLE),
        Step::Drag(
            Spot::Grip(layout::Piece::Layouts),
            Spot::Screen(0.99, 0.55),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "P1 move: Layouts dragged to the right edge docks there",
            docked_right,
        ),
        Step::Picture("panels-docked.png"),
        Step::Drag(
            Spot::Grip(layout::Piece::Layouts),
            Spot::Inside(layout::Piece::Layers, 0.5, 0.5),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "P2 merge: Layouts dropped inside the Layers panel shares its place",
            merged_with_layers,
        ),
        Step::Drag(
            Spot::Tab(layout::Piece::Properties),
            Spot::Screen(0.45, 0.45),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "P3 split: Properties pulled out of its tabs floats in a place of its own",
            split_floats,
        ),
        Step::Picture("panels-split.png"),
        Step::Check(
            "P4 clear (known failure, curva3d/curva#1164): the pulled Properties does not overlap the Layers place it came from",
            split_clear,
        ),
        Step::Do("note the width of Properties", note_width),
        Step::Press(
            Spot::RightEdge(layout::Piece::Properties),
            egui::PointerButton::Primary,
            egui::Modifiers::NONE,
        ),
        Step::Move(Spot::Beyond(layout::Piece::Properties, 60.0)),
        Step::Wait(4),
        Step::Escape,
        Step::Release(egui::PointerButton::Primary, egui::Modifiers::NONE),
        Step::Wait(SETTLE),
        Step::Check(
            "P6 escape: Escape while an edge is held gives the panel its width back",
            as_wide_as_before,
        ),
        Step::Drag(
            Spot::RightEdge(layout::Piece::Properties),
            Spot::Beyond(layout::Piece::Properties, 60.0),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "P5 resize: dragging Properties' right edge 60 points wider widens it",
            wider_by_60,
        ),
        Step::Picture("panels-resized.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

pub(super) fn docked_right(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let dock = c
        .layout
        .panel_of(layout::Piece::Layouts)
        .and_then(|panel| c.layout.place(panel))
        .map(|place| place.dock);
    verdict(
        matches!(dock, Some(layout::Dock::Right)),
        format!("Layouts dock {dock:?}"),
    )
}

pub(super) fn merged_with_layers(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let layouts = c.layout.panel_of(layout::Piece::Layouts);
    let layers = c.layout.panel_of(layout::Piece::Layers);
    let pieces = layouts
        .and_then(|panel| c.layout.place(panel))
        .map_or(0, |place| place.pieces.len());
    verdict(
        layouts.is_some() && layouts == layers,
        format!(
            "Layouts place {layouts:?}, Layers place {layers:?}; {pieces} pieces in that place"
        ),
    )
}

pub(super) fn split_floats(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let properties = c.layout.panel_of(layout::Piece::Properties);
    let layers = c.layout.panel_of(layout::Piece::Layers);
    let dock = properties
        .and_then(|panel| c.layout.place(panel))
        .map(|place| place.dock);
    let floating = matches!(dock, Some(layout::Dock::Floating { .. }));
    verdict(
        properties.is_some() && properties != layers && floating,
        format!("Properties place {properties:?} (Layers place {layers:?}), dock {dock:?}"),
    )
}

pub(super) fn split_clear(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let pulled = c
        .drawn_of(layout::Piece::Properties)
        .ok_or("Properties is not drawn")?;
    let source = c
        .drawn_of(layout::Piece::Layers)
        .ok_or("Layers is not drawn")?;
    let overlap = pulled.intersect(source);
    let (width, height) = (overlap.width().max(0.0), overlap.height().max(0.0));
    verdict(
        width == 0.0 || height == 0.0,
        format!(
            "Properties drawn at {pulled:?}, Layers drawn at {source:?}; overlap {width:.0} x {height:.0} points"
        ),
    )
}

pub(super) fn note_width(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let width = c
        .drawn_of(layout::Piece::Properties)
        .ok_or("Properties is not drawn")?
        .width();
    run.numbers = vec![f64::from(width)];
    Ok(format!("Properties is {width:.1} points wide"))
}

fn as_wide_as_before(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let before = run.numbers.first().copied().ok_or("no width was noted")?;
    let drawn = c.drawn_of(layout::Piece::Properties);
    let now = f64::from(drawn.ok_or("Properties is not drawn")?.width());
    let held = c.frames.resize_from.is_some();
    verdict(
        (now - before).abs() < 1.0 && !held,
        format!("width {before:.1} -> {now:.1} points, still held: {held}"),
    )
}

pub(super) fn wider_by_60(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let before = run.numbers.first().copied().ok_or("no width was noted")?;
    let now = f64::from(
        c.drawn_of(layout::Piece::Properties)
            .ok_or("Properties is not drawn")?
            .width(),
    );
    verdict(
        now - before > 40.0,
        format!(
            "width {before:.1} -> {now:.1} points, grew {:.1}",
            now - before
        ),
    )
}

/// A button held down with Alt across the view, a picture taken while it is held, then released:
/// the held-drag steps that the editing controls' checks use.
pub(super) fn held_drag() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Press(
            Spot::Pane(crate::PERSPECTIVE, 0.5, 0.5),
            egui::PointerButton::Primary,
            egui::Modifiers::ALT,
        ),
        Step::Move(Spot::Pane(crate::PERSPECTIVE, 0.6, 0.5)),
        Step::Wait(4),
        Step::Picture("held-drag.png"),
        Step::Release(egui::PointerButton::Primary, egui::Modifiers::ALT),
        Step::Wait(SETTLE),
    ]
}
