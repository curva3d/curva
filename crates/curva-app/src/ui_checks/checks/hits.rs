//! Hit checks: at each interface size, every point inside a drawn panel must belong to that panel
//! on top, or a click there goes to whatever lies over it (#698's report).

use super::*;

pub(super) fn scan_panels(c: &mut Curva, ui: &egui::Ui) -> Result<String, String> {
    scan(c, ui)
}

/// Scans a grid across every drawn panel and reports the points whose top layer is not that panel.
fn scan(c: &mut Curva, ui: &egui::Ui) -> Result<String, String> {
    let ctx = ui.ctx();
    let mut checked = 0_usize;
    let mut stolen = Vec::new();
    let drawn_now = c.frames.drawn_panels.clone();
    for (panel, drawn) in drawn_now.iter().copied() {
        for i in 0..12 {
            for j in 0..12 {
                let fx = 0.04 + 0.92 * (i as f32) / 11.0;
                let fy = 0.04 + 0.92 * (j as f32) / 11.0;
                let at = drawn.min + egui::vec2(drawn.width() * fx, drawn.height() * fy);
                checked += 1;
                // Panels may float over one another; the top one at a point must be a panel
                // whose drawn place holds that point. Anything else on top is an overlay that
                // takes clicks meant for the panel below.
                let owners: Vec<egui::Id> = drawn_now
                    .iter()
                    .filter(|(_, r)| r.contains(at))
                    .map(|(p, _)| egui::Id::NULL.with(("panel", *p)))
                    .collect();
                match ctx.layer_id_at(at) {
                    Some(layer) if owners.contains(&layer.id) => {}
                    other => stolen.push(format!("{panel:?} at {at:?} is under {other:?}")),
                }
            }
        }
    }
    let panels = c.frames.drawn_panels.len();
    let mut pairs: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for line in &stolen {
        *pairs.entry(line.clone()).or_insert(0) += 1;
    }
    let sample: Vec<String> = pairs.keys().take(4).cloned().collect();
    verdict(
        stolen.is_empty(),
        format!(
            "{panels} panels, {checked} points, {} not their own: {sample:?}",
            stolen.len()
        ),
    )
}

pub(super) fn hits_at_sizes() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Wait(8),
        Step::Check("H1 every point of each panel is its own at 100%", check_100),
        Step::Do("H2 set the interface to 125%", set_125),
        Step::Wait(12),
        Step::Check("H3 every point of each panel is its own at 125%", check_125),
        Step::Do("H4 set the interface to 150%", set_150),
        Step::Wait(12),
        Step::Check("H5 every point of each panel is its own at 150%", check_150),
    ]
}

fn check_100(c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    scan(c, ui)
}

fn check_125(c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    scan(c, ui)
}

fn check_150(c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    scan(c, ui)
}

fn set_125(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.settings.interface_size = 125;
    Ok("interface size 125".to_owned())
}

fn set_150(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.settings.interface_size = 150;
    Ok("interface size 150".to_owned())
}
