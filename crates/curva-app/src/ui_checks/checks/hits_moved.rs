//! Hit checks with panels moved: Layers dragged off its place to float over the view and onto
//! other panels, then the scan and the toolbar's New Layer click at 150% (#698).

use super::hits::*;
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

static LAYERS_BEFORE_MOVED: AtomicUsize = AtomicUsize::new(0);

pub(super) fn hits_moved() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Wait(8),
        Step::Drag(
            Spot::Grip(layout::Piece::Layers),
            Spot::Screen(0.50, 0.40),
            egui::PointerButton::Primary,
        ),
        Step::Wait(12),
        Step::Check(
            "M1 after moving Layers into the view, each panel's own points are its own",
            scan_now,
        ),
        Step::Drag(
            Spot::Grip(layout::Piece::Properties),
            Spot::Screen(0.30, 0.55),
            egui::PointerButton::Primary,
        ),
        Step::Wait(12),
        Step::Check(
            "M2 after moving Properties too, each panel's own points are its own",
            scan_now,
        ),
        Step::Do("M3 set the interface to 150%", set_150_moved),
        Step::Wait(12),
        Step::Check("M4 at 150% each panel's own points are its own", scan_now),
        Step::Picture("moved-150.png"),
        Step::Do("M5 count the layers", count_moved),
        Step::Click(Spot::Inside(layout::Piece::Layers, 0.05, 0.11), false),
        Step::Wait(4),
        Step::Check(
            "M6 New Layer still adds a layer after the moves at 150%",
            layer_added_moved,
        ),
    ]
}

fn scan_now(c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    scan_panels(c, ui)
}

fn set_150_moved(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.settings.interface_size = 150;
    Ok("interface size 150".to_owned())
}

fn count_moved(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let n = c.doc.layers().len();
    LAYERS_BEFORE_MOVED.store(n, Ordering::SeqCst);
    Ok(format!("{n} layers"))
}

fn layer_added_moved(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let before = LAYERS_BEFORE_MOVED.load(Ordering::SeqCst);
    let now = c.doc.layers().len();
    verdict(
        now == before + 1,
        format!("layers {before} before, {now} after"),
    )
}
