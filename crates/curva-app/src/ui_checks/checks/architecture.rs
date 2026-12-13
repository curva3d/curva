//! The architecture checks: walls and doors made by their commands, and the frame that shows them.

use super::*;

// ---- Wall and Door: typed points through the commands, as the architecture tests run them ----

/// The wall the architecture tests make: 5000 mm long, 230 mm thick, 2700 mm high.
pub(super) const WALL_VOLUME: f64 = 5000.0 * 230.0 * 2700.0;

/// A wall from 0,0 to 5000,0 (ended by an empty line), then a door clicked 2000 along it.
pub(super) fn architecture() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("note the object count", note_count),
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Wait(6),
        Step::Check(
            "W1 wall 0,0 to 5000,0: one wall, 5000 x 230 x 2700 mm",
            wall_made,
        ),
        Step::Do("note the object count", note_count),
        Step::Command("door"),
        Step::Command("2000,300"),
        Step::Wait(6),
        Step::Check(
            "W2 door clicked 2000 along the wall: hosted at 2000, not flipped, built",
            door_made,
        ),
        Step::Do("frame the wall", frame_wall),
        Step::Wait(SETTLE),
        Step::Picture("architecture-wall-door.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

pub(super) fn wall_made(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    let wall = c
        .doc
        .state()
        .objects
        .last()
        .is_some_and(|object| c.doc.opo_object(object.id).is_some());
    let volumes = built_volumes(c);
    verdict(
        objects == run.count + 1
            && wall
            && volumes.len() == 1
            && (volumes[0] - WALL_VOLUME).abs() < 5e5,
        format!(
            "objects {objects} (was {}); last object carries wall values {wall}; volumes {volumes:.0?} against {WALL_VOLUME:.0}",
            run.count
        ),
    )
}

pub(super) fn door_made(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    let host = c
        .doc
        .state()
        .objects
        .iter()
        .find_map(|object| c.doc.opo_object(object.id).and_then(|opo| opo.host));
    let built = c.doc.state().objects.last().is_some_and(|object| {
        c.doc
            .opo_object(object.id)
            .is_some_and(|opo| opo.built.is_some())
    });
    let placed = host.is_some_and(|h| h.distance == 2000.0 && !h.swing_flipped && !h.hinge_flipped);
    verdict(
        objects == run.count + 1 && placed && built,
        format!(
            "objects {objects} (was {}); host distance {:?}; built {built}",
            run.count,
            host.map(|h| h.distance)
        ),
    )
}

/// The volumes of the bodies built from the document's architecture objects, as the wall tests take them.
pub(super) fn built_volumes(c: &Curva) -> Vec<f64> {
    c.doc
        .state()
        .objects
        .iter()
        .filter_map(|object| object.shape.as_instance())
        .flat_map(|instance| c.doc.instance_shapes(&instance))
        .filter_map(|(shape, _)| shape.body().and_then(|body| body.volume().ok()))
        .collect()
}

pub(super) fn frame_wall(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    c.frame_all([-500.0, -1000.0, 0.0], [5500.0, 1000.0, 2700.0]);
    Ok("view framed on the wall".to_owned())
}
