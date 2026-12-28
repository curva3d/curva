//! The sizes of a ramp: its flights, its width and its rise.

use super::{Setter, SizeLine, model_per_mm};
use crate::ramp_edit::{self, Side};
use curva_architecture::ramp_path;
use curva_document::Document;
use curva_kernel::Point;
use eframe::egui;

/// A ramp's sizes: each flight's length, the width across the middle flight, and the rise from its
/// start up to its top. A typed flight length moves one of its ends, a typed width moves the right
/// side, and the ramp's own checks refuse what it cannot be.
pub(super) fn ramp_lines(doc: &Document, id: u64) -> Vec<SizeLine> {
    let Some((ramp, path)) = ramp_edit::ramp_of(doc, id) else {
        return Vec::new();
    };
    let per_mm = model_per_mm(doc);
    let lifted = |p: Point, by: f64| [p[0], p[1], p[2] + ramp.base_offset + by];
    let mut lines: Vec<SizeLine> = Vec::new();
    for (leg, pair) in path.windows(2).enumerate() {
        // Along the outside of the bend, so the line is clear of the ramp and its other flights.
        let outside = if turns_left(&path, leg) { -1.0 } else { 1.0 };
        let Some(edge) = ramp_path::offset(pair, outside * ramp.width / 2.0) else {
            continue;
        };
        lines.push(SizeLine {
            name: format!("Flight {}", leg + 1),
            from: lifted(edge[0], 0.0),
            to: lifted(edge[1], 0.0),
            prefer: egui::vec2(0.0, 1.0),
            mm: (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]) / per_mm,
            set: Setter::RampFlight(leg),
        });
    }
    let edges = [1.0, -1.0].map(|side| ramp_path::offset(&path, side * ramp.width / 2.0));
    if let [Some(left), Some(right)] = edges {
        let leg = (path.len() - 1) / 2;
        let middle = |edge: &[Point]| {
            let (a, b) = (edge[leg], edge[leg + 1]);
            lifted([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]], 0.0)
        };
        lines.push(SizeLine {
            name: "Width".into(),
            from: middle(&left),
            to: middle(&right),
            prefer: egui::vec2(0.0, -1.0),
            mm: ramp.width / per_mm,
            set: Setter::Fixed(|doc, id, mm, _| {
                let width = mm * model_per_mm(doc);
                ramp_edit::set_width(doc, id, width, Side::Right).is_ok()
            }),
        });
    }
    if let Some(start) = path.first() {
        lines.push(SizeLine {
            name: "Rise".into(),
            from: lifted(*start, 0.0),
            to: lifted(*start, ramp.rise),
            prefer: egui::vec2(-1.0, 0.0),
            mm: ramp.rise / per_mm,
            set: Setter::Fixed(|doc, id, mm, _| {
                let rise = mm * model_per_mm(doc);
                ramp_edit::set_rise(doc, id, rise).is_ok()
            }),
        });
    }
    lines
}

/// Whether a path turns to its left at the end of flight `leg`, or at its start for the last one. A
/// straight one counts as turning left, so its size is on its right.
fn turns_left(path: &[Point], leg: usize) -> bool {
    let corner = (leg + 1).min(path.len().saturating_sub(2)).max(1);
    let [Some(a), Some(b), Some(c)] = [corner - 1, corner, corner + 1].map(|i| path.get(i)) else {
        return true;
    };
    (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) >= 0.0
}

#[cfg(test)]
mod tests {
    use crate::size_dimensions::size_lines;
    use curva_architecture::ramp_object::RAMP_TYPE;
    use curva_document::Document;
    use curva_document::opo::{OpoObject, PATH};

    /// Each flight's size is on the outside of the bend, clear of the ramp, and measures its path.
    #[test]
    fn a_ramps_flights_are_measured_on_the_outside_of_its_bend() {
        for turn in [1.0, -1.0] {
            let mut doc = Document::default();
            let path = vec![
                [0.0; 3],
                [20000.0, 0.0, 0.0],
                [20000.0, 15000.0 * turn, 0.0],
            ];
            let id = doc.add_opo(OpoObject::new(RAMP_TYPE).with_input(PATH, path));
            let lines = size_lines(&doc, id);
            assert_eq!(lines.len(), 4, "two flights, the width and the rise");
            assert!((lines[0].mm - 20000.0).abs() < 1e-6 && (lines[1].mm - 15000.0).abs() < 1e-6);
            assert!((lines[0].from[1] + 600.0 * turn).abs() < 1e-6);
            assert!((lines[1].from[0] - 20600.0).abs() < 1e-6);
        }
    }
}
