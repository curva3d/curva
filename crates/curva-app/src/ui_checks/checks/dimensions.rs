//! The dimension checks: radius, diameter and angle read off the drawing.

use super::*;

// ---- Dimensions: radius, diameter and angle, on a sheet of drawing 06 ----

/// A circle of radius 5 on the first sheet, then its radius and diameter, and an angle from points.
/// The picks are the points the viewport's click hands the command processor.
pub(super) fn dimensions() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("show the first sheet", sheet_to_draw_on),
        Step::Wait(SETTLE),
        Step::Do("note the object count", note_count),
        Step::Command("Circle"),
        Step::Command("0,0"),
        Step::Command("5"),
        Step::Wait(4),
        Step::Command("DimRadius"),
        Step::Do("pick the circle at 5,0", pick_5_0),
        Step::Do("place the text at 9,3", pick_9_3),
        Step::Wait(6),
        Step::Check(
            "D1 DimRadius of a radius-5 circle: 5, shown R5.00",
            radius_check,
        ),
        Step::Command("DimDiameter"),
        Step::Do("pick the circle at 0,5", pick_0_5),
        Step::Do("place the text at 3,9", pick_3_9),
        Step::Wait(6),
        Step::Check(
            "D2 DimDiameter of the same circle: 10, shown Ø10.00",
            diameter_check,
        ),
        Step::Command("DimAngle"),
        Step::Command("Points"),
        Step::Command("0,0"),
        Step::Command("10,0"),
        Step::Command("10,10"),
        Step::Command("8,3"),
        Step::Wait(6),
        Step::Check(
            "D3 DimAngle from 0,0 / 10,0 / 10,10 / 8,3: 45 degrees",
            angle_check,
        ),
        Step::Do("frame the dimensions", frame_dims),
        Step::Wait(SETTLE),
        Step::Picture("dimensions.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

/// Shows the first sheet of the model the check was given, or of an A3 one when it has none.
fn sheet_to_draw_on(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    if c.doc.layouts().is_empty() {
        let millimetres = curva_document::layouts::PaperUnit::Millimetres;
        c.doc
            .add_layout_sized("A3".to_owned(), [420.0, 297.0], millimetres);
    }
    first_sheet(c, ui, run)
}

pub(super) fn pick_5_0(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    pick(c, [5.0, 0.0, 0.0])
}

pub(super) fn pick_9_3(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    pick(c, [9.0, 3.0, 0.0])
}

pub(super) fn pick_0_5(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    pick(c, [0.0, 5.0, 0.0])
}

pub(super) fn pick_3_9(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    pick(c, [3.0, 9.0, 0.0])
}

/// A click in a viewport, as far as the command processor sees it.
pub(super) fn pick(c: &mut Curva, at: Point) -> Result<String, String> {
    c.processor.click(&mut c.doc, at);
    let prompt = c.processor.prompt().unwrap_or_default();
    Ok(format!("clicked {at:?}; prompt now {prompt:?}"))
}

pub(super) fn radius_check(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    radial(c, 5.0, false)
}

pub(super) fn diameter_check(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    radial(c, 10.0, true)
}

/// The last object is a radial dimension of `expected`: a radius, or a diameter when `diameter`.
pub(super) fn radial(c: &mut Curva, expected: f64, diameter: bool) -> Result<String, String> {
    let Some(object) = c.doc.state().objects.last() else {
        return Err("the model has no object".to_owned());
    };
    let Shape::Annotation(Annotation::Radial(radial)) = &object.shape else {
        return Err("the last object is not a radial dimension".to_owned());
    };
    let mark = if radial.diameter { "Ø" } else { "R" };
    verdict(
        radial.diameter == diameter && (radial.value() - expected).abs() < 1e-9,
        format!(
            "value {:.3}, diameter {}, shown {mark}{:.2}",
            radial.value(),
            radial.diameter,
            radial.value()
        ),
    )
}

pub(super) fn angle_check(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let Some(object) = c.doc.state().objects.last() else {
        return Err("the model has no object".to_owned());
    };
    let Shape::Annotation(Annotation::Angle(angle)) = &object.shape else {
        return Err("the last object is not an angle dimension".to_owned());
    };
    verdict(
        (angle.value() - 45.0).abs() < 1e-9,
        format!("angle {:.3} degrees", angle.value()),
    )
}

pub(super) fn frame_dims(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    c.frame_all([-10.0, -10.0, 0.0], [15.0, 15.0, 0.0]);
    Ok("view framed on the dimensions".to_owned())
}
