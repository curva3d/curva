//! The corner's checks: the display style, the unit and the buttons that move the view.

use super::*;

/// Shaded to Wireframe, millimetres to metres asked and left, then Orbit, Home and Zoom extents.
pub(super) fn corner() -> Vec<Step> {
    let at = |name| Spot::Noted("corner", name, 0.0, 0.0);
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("Box"),
        Step::Command("0,0"),
        Step::Command("4,3"),
        Step::Command("2"),
        Step::Click(at("style"), false),
        Step::Wait(SETTLE),
        Step::Picture("styles.png"),
        Step::Escape,
        Step::Wait(3),
        Step::Do("note the camera", note_camera),
        Step::Drag(
            at("ui.nav.orbit"),
            Spot::Screen(0.6, 0.6),
            egui::PointerButton::Primary,
        ),
        Step::Wait(4),
        Step::Check("C1 dragging Orbit turns the view", |c, _, run| {
            turned(c, run, true)
        }),
        Step::Click(at("ui.nav.home"), false),
        Step::Wait(4),
        Step::Check("C2 Home turns it back", |c, _, run| turned(c, run, false)),
        Step::Click(at("ui.nav.extents"), false),
        Step::Wait(4),
        Step::Check("C3 Zoom extents keeps the way it looks", |c, _, run| {
            turned(c, run, false)
        }),
        Step::Click(at("unit"), false),
        Step::Wait(SETTLE),
        Step::Picture("units.png"),
        Step::Do("choose metres", |c, _, _| {
            c.settings_ui.unit_asked = Some(curva_document::Unit::Metres);
            Ok("asked".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("unit-question.png"),
        Step::Check("C4 nothing changes until it is answered", |c, _, _| {
            let unit = c.doc.state().unit;
            verdict(unit != curva_document::Unit::Metres, format!("{unit:?}"))
        }),
        Step::Do("leave it", |c, _, _| {
            c.settings_ui.unit_asked = None;
            Ok("left".to_owned())
        }),
        Step::Wait(3),
    ]
}

/// The way the active view looks, as a unit vector.
fn way(c: &Curva) -> Vec<f64> {
    c.panes[c.active].camera.forward().to_vec()
}

fn note_camera(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    run.numbers = way(c);
    Ok(format!("{:?}", run.numbers))
}

fn turned(c: &Curva, run: &UiChecks, wanted: bool) -> Result<String, String> {
    let now = way(c);
    let far = now
        .iter()
        .zip(&run.numbers)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    verdict((far > 0.01) == wanted, format!("{now:?}, {far:.3} away"))
}
