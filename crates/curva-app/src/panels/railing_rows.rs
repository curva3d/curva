//! A railing's rows in the Properties panel: its height above the path and the width of its posts.
//! The generic list leaves these two out. Each change is one undo step.

use curva_architecture::convert::MM;
use curva_architecture::railing_gaps::gaps_from_values;
use curva_architecture::railings::RAILING_TYPE;
use curva_document::Document;
use curva_document::opo::{OpoObject, PATH};
use curva_document::units::{LengthDisplay, format_length};
use curva_document::Unit;
use serde_json::{Value, json};

/// The settings a railing shows in its rows, which the generic list leaves out.
pub(crate) const RAILING_ROW_PARAMETERS: [&str; 2] = ["height", "post_size"];

/// The height a railing has when it keeps none of its own, in millimetres.
const DEFAULT_HEIGHT_MM: f64 = 1000.0;
/// The post width a railing has when it keeps none of its own, in millimetres.
const DEFAULT_POST_MM: f64 = 50.0;
/// The baluster distance shown when a railing keeps none of its own, in millimetres.
const DEFAULT_BALUSTER_MM: f64 = 120.0;

/// A railing's sizes as its rows show them, in millimetres.
pub(crate) struct RailingSize {
    pub height_mm: f64,
    pub post_mm: f64,
    /// The length of its path, in millimetres: the sum of its segments.
    pub length_mm: f64,
}

/// The length of a path of points in metres, as millimetres.
pub(crate) fn path_length_mm(railing: &OpoObject) -> f64 {
    let path = railing
        .inputs
        .get(curva_document::opo::PATH)
        .map_or(&[][..], Vec::as_slice);
    path.windows(2)
        .map(|w| {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .sum::<f64>()
        * MM
}

/// A railing's sizes, or `None` for an object that is not a railing.
pub(crate) fn railing_size(railing: &OpoObject) -> Option<RailingSize> {
    if railing.opo_type != RAILING_TYPE {
        return None;
    }
    // OPO keeps these in metres.
    let mm = |key: &str, default: f64| {
        railing
            .values
            .get(key)
            .and_then(Value::as_f64)
            .map_or(default, |m| m * 1000.0)
    };
    Some(RailingSize {
        height_mm: mm("height", DEFAULT_HEIGHT_MM),
        post_mm: mm("post_size", DEFAULT_POST_MM),
        length_mm: path_length_mm(railing),
    })
}

fn is_a_railing(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|r| r.opo_type == RAILING_TYPE)
}

/// The key a balusters' distance is kept under: their centre-to-centre spacing, or their clear gap.
pub(crate) fn baluster_key(spacing: bool) -> &'static str {
    if spacing {
        "baluster_spacing"
    } else {
        "clear_gap"
    }
}

/// Sets how a railing's balusters are spaced: centre to centre (`spacing`) or from the clear gap.
/// False when it is not a railing.
pub(crate) fn set_baluster_mode(doc: &mut Document, id: u64, spacing: bool) -> bool {
    if !is_a_railing(doc, id) {
        return false;
    }
    doc.edit_opo(id, |railing| {
        let mode = if spacing { "spacing" } else { "from_gap" };
        railing
            .values
            .insert("baluster_mode".to_owned(), json!(mode));
    });
    true
}

/// Sets a railing's yes or no setting, such as load-bearing. False when it is not a railing.
pub(crate) fn set_railing_flag(doc: &mut Document, id: u64, key: &str, on: bool) -> bool {
    if !is_a_railing(doc, id) {
        return false;
    }
    doc.edit_opo(id, |railing| {
        railing.values.insert(key.to_owned(), json!(on));
    });
    true
}

/// Sets a railing's height or post width (the value key), in millimetres. False when it is not a
/// railing or the size is not positive.
pub(crate) fn set_railing_size(doc: &mut Document, id: u64, key: &str, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 || !is_a_railing(doc, id) {
        return false;
    }
    doc.edit_opo(id, |railing| {
        railing.values.insert(key.to_owned(), json!(mm / 1000.0));
    });
    true
}

/// A railing's gaps as the Properties panel lists them: each one's start, its width, and whether
/// it is a gate, in the model's `unit`. Read from the railing's values; nothing is changed here.
pub(crate) fn gap_lines(values: &serde_json::Map<String, Value>, unit: Unit) -> Vec<String> {
    let display = LengthDisplay::default();
    gaps_from_values(values, unit.millimetres())
        .into_iter()
        .map(|gap| {
            let kind = if gap.gate.is_some() { "gate" } else { "gap" };
            let start = format_length(gap.from, unit, display);
            let width = format_length(gap.to - gap.from, unit, display);
            format!("{kind}: from {start}, width {width}")
        })
        .collect()
}

/// The most a gap's start or width can be typed as, in metres.
const GAP_RANGE: std::ops::RangeInclusive<f64> = 0.0..=1000.0;
/// The least distance from a railing's end a gap may stop at, in millimetres (as the command).
const MIN_END_MM: f64 = 100.0;

/// The length of a path, in the model's unit.
fn path_length(path: &[[f64; 3]]) -> f64 {
    path.windows(2)
        .map(|p| {
            ((p[1][0] - p[0][0]).powi(2) + (p[1][1] - p[0][1]).powi(2) + (p[1][2] - p[0][2]).powi(2))
                .sqrt()
        })
        .sum()
}

/// Gap `index` moved to start at `from` and end at `to` (in the model's unit): the gaps with it
/// in place, if it keeps the rules the command keeps. A refusal says which rule.
pub(crate) fn moved_gap(
    path: &[[f64; 3]],
    gaps: &[curva_architecture::railing_gaps::Gap],
    index: usize,
    from: f64,
    to: f64,
    unit: f64,
) -> Result<Vec<curva_architecture::railing_gaps::Gap>, curva_architecture::railing_gaps::GapRefusal> {
    use curva_architecture::railing_gaps::{Gap, check_corner, check_gap};
    use curva_architecture::railings::corner_within;
    let existing: Vec<Gap> = gaps
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != index)
        .map(|(_, gap)| *gap)
        .collect();
    let moved = Gap {
        from,
        to,
        gate: gaps[index].gate,
    };
    check_gap(path_length(path), MIN_END_MM / unit, &existing, &moved)?;
    check_corner(&moved, corner_within(path, from, to))?;
    let mut all = gaps.to_vec();
    all[index] = moved;
    Ok(all)
}

/// The locale key that says why a gap was refused.
fn refusal_key(refusal: curva_architecture::railing_gaps::GapRefusal) -> &'static str {
    use curva_architecture::railing_gaps::GapRefusal;
    match refusal {
        GapRefusal::Outside => "prompt.railinggap.outside",
        GapRefusal::Overlaps => "prompt.railinggap.overlaps",
        GapRefusal::TooCloseToEnd => "prompt.railinggap.too_close",
        GapRefusal::Corner => "prompt.railinggap.corner",
    }
}

impl crate::Curva {
    /// The railing's gaps, each with its start and width typed in the model's unit. A change is
    /// checked as the command checks a gap; a refused one is not made, and the reason shows below.
    /// Each change is one undo step.
    pub(crate) fn gap_rows(&mut self, ui: &mut eframe::egui::Ui, id: u64, railing: &OpoObject) {
        use crate::panels::setting_units::Measure;
        use crate::*;
        let unit = self.doc.state().unit;
        let mm = unit.millimetres();
        let gaps = curva_architecture::railing_gaps::gaps_from_values(&railing.values, mm);
        if gaps.is_empty() {
            return;
        }
        let path = railing.inputs.get(PATH).cloned().unwrap_or_default();
        let measure = Measure::length(unit);
        let note_id = ui.make_persistent_id(("railing gap note", id));
        ui.label("Gaps");
        let mut edited: Option<(usize, f64, f64)> = None;
        for (index, gap) in gaps.iter().enumerate() {
            let kind = if gap.gate.is_some() { "gate" } else { "gap" };
            let start_m = gap.from * mm / 1000.0;
            let width_m = (gap.to - gap.from) * mm / 1000.0;
            ui.horizontal(|ui| {
                ui.label(kind);
                ui.label("start");
                let start_key = ui.make_persistent_id(("railing gap start", id, index));
                let start = measure.edit(ui, start_key, start_m, &GAP_RANGE, 0.001);
                ui.label("width");
                let width_key = ui.make_persistent_id(("railing gap width", id, index));
                let width = measure.edit(ui, width_key, width_m, &GAP_RANGE, 0.001);
                if start.is_some() || width.is_some() {
                    let from = start.unwrap_or(start_m) * 1000.0 / mm;
                    let to = from + width.unwrap_or(width_m) * 1000.0 / mm;
                    edited = Some((index, from, to));
                }
            });
        }
        if let Some((index, from, to)) = edited {
            match moved_gap(&path, &gaps, index, from, to, mm) {
                Ok(all) => {
                    let saved = curva_architecture::railing_gaps::gaps_to_values(&all, mm);
                    self.doc.edit_opo(id, |o| {
                        o.values.insert("gaps".to_owned(), saved);
                    });
                    ui.data_mut(|d| d.insert_temp(note_id, String::new()));
                }
                Err(refusal) => {
                    let text = self.text.render(&Message::new(refusal_key(refusal)));
                    ui.data_mut(|d| d.insert_temp(note_id, text));
                }
            }
        }
        if let Some(note) = ui.data(|d| d.get_temp::<String>(note_id)) {
            if !note.is_empty() {
                ui.label(note);
            }
        }
    }
}

impl crate::Curva {
    /// A railing's height and post width rows. Each change is one undo step.

impl crate::Curva {
    /// A railing's height and post width rows. Each change is one undo step.
    pub(crate) fn railing_size_rows(
        &mut self,
        ui: &mut eframe::egui::Ui,
        id: u64,
        railing: &OpoObject,
    ) {
        use eframe::egui;
        let Some(size) = railing_size(railing) else {
            return;
        };
        let (mut height, mut post) = (size.height_mm, size.post_mm);
        let mut load_bearing = railing
            .values
            .get("load_bearing")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut load_changed = false;
        let (mut height_changed, mut post_changed) = (false, false);
        let salt = ui.make_persistent_id(("railing size rows", id));
        egui::Grid::new(salt).show(ui, |ui| {
            ui.label("Height");
            let drag = egui::DragValue::new(&mut height)
                .speed(10.0)
                .range(1.0..=f64::MAX)
                .suffix(" mm");
            height_changed = ui.add(drag).changed();
            ui.end_row();
            ui.label("Post width");
            let drag = egui::DragValue::new(&mut post)
                .speed(1.0)
                .range(1.0..=f64::MAX)
                .suffix(" mm");
            post_changed = ui.add(drag).changed();
            ui.end_row();
            ui.label("Load bearing");
            load_changed = ui.checkbox(&mut load_bearing, "").changed();
            ui.end_row();
            ui.label("Length");
            ui.label(format!("{:.0} mm", size.length_mm));
            ui.end_row();
        });
        if height_changed {
            set_railing_size(&mut self.doc, id, "height", height);
        }
        if post_changed {
            set_railing_size(&mut self.doc, id, "post_size", post);
        }
        if load_changed {
            set_railing_flag(&mut self.doc, id, "load_bearing", load_bearing);
        }
        self.infill_rows(ui, id, railing);
    }
}

/// Sets a railing's glass fixing: clamped between posts, or in a base channel with no posts. False
/// when it is not a railing.
pub(crate) fn set_glass_fixing(doc: &mut Document, id: u64, base_channel: bool) -> bool {
    if !is_railing(doc, id) {
        return false;
    }
    doc.edit_opo(id, |railing| {
        railing.values.insert(
            "glass_fixing".to_owned(),
            json!(if base_channel {
                "base_channel"
            } else {
                "posts"
            }),
        );
    });
    true
}

/// Sets a mesh railing's wire distance, in millimetres, within the object's limits of 10 to 200 mm.
/// False when it is not a railing or the distance is outside those limits.
pub(crate) fn set_mesh_pitch(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !mm.is_finite() || !(10.0..=200.0).contains(&mm) || !is_railing(doc, id) {
        return false;
    }
    doc.edit_opo(id, |railing| {
        railing
            .values
            .insert("mesh_pitch".to_owned(), json!(mm / MM));
    });
    true
}

fn is_railing(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|r| r.opo_type == RAILING_TYPE)
}

impl crate::Curva {
    /// A railing's infill rows: the glass fixing for a glass infill, and the wire distance for a
    /// mesh. The wires themselves are worked out by the object, so they have no row.
    /// The balusters' spacing choice and its distance. A railing that keeps none shows 120 mm.
    fn baluster_rows(&mut self, ui: &mut eframe::egui::Ui, id: u64, railing: &OpoObject) {
        use eframe::egui;
        let spacing =
            railing.values.get("baluster_mode").and_then(Value::as_str) == Some("spacing");
        let key = baluster_key(spacing);
        let mut distance = railing
            .values
            .get(key)
            .and_then(Value::as_f64)
            .map_or(DEFAULT_BALUSTER_MM, |m| m * 1000.0);
        let mut chosen = spacing;
        ui.horizontal(|ui| {
            ui.label("Balusters");
            if ui.selectable_label(!chosen, "From the clear gap").clicked() {
                chosen = false;
            }
            if ui.selectable_label(chosen, "Centre to centre").clicked() {
                chosen = true;
            }
        });
        let changed = ui
            .add(
                egui::DragValue::new(&mut distance)
                    .speed(1.0)
                    .range(1.0..=f64::MAX)
                    .suffix(" mm"),
            )
            .changed();
        if chosen != spacing {
            set_baluster_mode(&mut self.doc, id, chosen);
        }
        if changed {
            set_railing_size(&mut self.doc, id, baluster_key(chosen), distance);
        }
    }

    /// A railing's rows for its infill: glass fixing, mesh pitch, and the balusters' spacing.
    pub(crate) fn infill_rows(&mut self, ui: &mut eframe::egui::Ui, id: u64, railing: &OpoObject) {
        use eframe::egui;
        let infill = railing
            .values
            .get("infill")
            .and_then(Value::as_str)
            .unwrap_or("");
        if infill == "balusters" {
            self.baluster_rows(ui, id, railing);
        }
        if infill == "glass" {
            let base_channel = railing
                .values
                .get("glass_fixing")
                .and_then(Value::as_str)
                .is_some_and(|f| f == "base_channel");
            let mut chosen = base_channel;
            ui.horizontal(|ui| {
                ui.label("Glass fixing");
                if ui.selectable_label(!chosen, "Between posts").clicked() {
                    chosen = false;
                }
                if ui.selectable_label(chosen, "Base channel").clicked() {
                    chosen = true;
                }
            });
            if chosen != base_channel {
                set_glass_fixing(&mut self.doc, id, chosen);
            }
        }
        if infill == "mesh" {
            let mut pitch = railing
                .values
                .get("mesh_pitch")
                .and_then(Value::as_f64)
                .map_or(50.0, |m| m * MM);
            let salt = ui.make_persistent_id(("railing mesh pitch", id));
            egui::Grid::new(salt).show(ui, |ui| {
                ui.label("Wire distance");
                let drag = egui::DragValue::new(&mut pitch)
                    .speed(1.0)
                    .range(10.0..=200.0)
                    .suffix(" mm");
                let changed = ui.add(drag).changed();
                ui.end_row();
                if changed {
                    set_mesh_pitch(&mut self.doc, id, pitch);
                }
            });
        }
    }
}

#[cfg(test)]
mod infill_tests {
    use super::*;
    use curva_architecture::railings::RAILING_TYPE;

    fn railing(doc: &mut Document) -> u64 {
        doc.add_opo(OpoObject::new(RAILING_TYPE))
    }

    #[test]
    fn a_glass_fixing_is_one_of_the_two_options() {
        let mut doc = Document::default();
        let id = railing(&mut doc);
        assert!(set_glass_fixing(&mut doc, id, true));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["glass_fixing"].as_str(),
            Some("base_channel")
        );
        assert!(set_glass_fixing(&mut doc, id, false));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["glass_fixing"].as_str(),
            Some("posts")
        );
    }

    #[test]
    fn a_mesh_pitch_is_kept_in_metres_within_its_limits() {
        let mut doc = Document::default();
        let id = railing(&mut doc);
        assert!(set_mesh_pitch(&mut doc, id, 60.0));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["mesh_pitch"].as_f64(),
            Some(0.06)
        );
        assert!(!set_mesh_pitch(&mut doc, id, 5.0));
        assert!(!set_mesh_pitch(&mut doc, id, 250.0));
    }
}

#[cfg(test)]
mod length_tests {
    use super::*;

    #[test]
    fn a_path_length_is_the_sum_of_its_segments_in_millimetres() {
        let railing = OpoObject::new(RAILING_TYPE).with_input(
            curva_document::opo::PATH,
            vec![[0.0, 0.0, 1.0], [3.0, 0.0, 1.0], [3.0, 4.0, 1.0]],
        );
        assert!(
            (path_length_mm(&railing) - 7000.0).abs() < 1e-6,
            "{}",
            path_length_mm(&railing)
        );
    }

    #[test]
    fn a_railing_with_no_path_has_no_length() {
        let railing = OpoObject::new(RAILING_TYPE);
        assert_eq!(path_length_mm(&railing), 0.0);
    }
}

#[cfg(test)]
mod load_bearing_tests {
    use super::*;

    #[test]
    fn load_bearing_is_stored_as_a_yes_or_no_on_the_railing() {
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new(RAILING_TYPE).with_input(
            curva_document::opo::PATH,
            vec![[0.0, 0.0, 1.0], [3.0, 0.0, 1.0]],
        ));
        assert!(set_railing_flag(&mut doc, id, "load_bearing", true));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["load_bearing"],
            true
        );
        assert!(!set_railing_flag(&mut doc, id + 99, "load_bearing", true));
    }
}

#[cfg(test)]
mod baluster_tests {
    use super::*;

    #[test]
    fn balusters_are_spaced_centre_to_centre_or_from_the_clear_gap_and_each_keeps_its_own_distance()
    {
        assert_eq!(baluster_key(true), "baluster_spacing");
        assert_eq!(baluster_key(false), "clear_gap");
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new(RAILING_TYPE).with_input(
            curva_document::opo::PATH,
            vec![[0.0, 0.0, 1.0], [3.0, 0.0, 1.0]],
        ));
        assert!(set_baluster_mode(&mut doc, id, true));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["baluster_mode"],
            "spacing"
        );
        assert!(set_railing_size(&mut doc, id, baluster_key(true), 150.0));
        assert!(set_railing_size(&mut doc, id, baluster_key(false), 40.0));
        let values = &doc.opo_object(id).expect("a railing").values;
        assert_eq!(values["baluster_spacing"].as_f64(), Some(0.15));
        assert_eq!(values["clear_gap"].as_f64(), Some(0.04));
        assert!(set_baluster_mode(&mut doc, id, false));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["baluster_mode"],
            "from_gap"
        );
        assert!(!set_baluster_mode(&mut doc, id + 9, true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn railing(doc: &mut Document) -> u64 {
        let railing = OpoObject::new(RAILING_TYPE).with_input(
            curva_document::opo::PATH,
            vec![[0.0, 0.0, 1.0], [3.0, 0.0, 1.0]],
        );
        doc.add_opo(railing)
    }

    #[test]
    fn a_railing_shows_its_type_sizes_until_it_keeps_its_own() {
        let mut doc = Document::default();
        let id = railing(&mut doc);
        let size = railing_size(doc.opo_object(id).expect("a railing")).expect("sized");
        assert!((size.height_mm - DEFAULT_HEIGHT_MM).abs() < 1e-6);
        assert!((size.post_mm - DEFAULT_POST_MM).abs() < 1e-6);
    }

    #[test]
    fn a_height_is_stored_in_metres_and_a_bad_size_changes_nothing() {
        let mut doc = Document::default();
        let id = railing(&mut doc);
        assert!(set_railing_size(&mut doc, id, "height", 1100.0));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["height"].as_f64(),
            Some(1.1)
        );
        assert!(!set_railing_size(&mut doc, id, "post_size", 0.0));
        assert!(!set_railing_size(&mut doc, 999_999, "height", 900.0));
    }
}

#[cfg(test)]
mod gap_line_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_gate_in_a_metre_model_is_listed_in_metres() {
        let mut values = serde_json::Map::new();
        values.insert("gaps".into(), json!([[1.0, 2.0, 1, 0, 0]]));
        assert_eq!(
            gap_lines(&values, Unit::Metres),
            vec!["gate: from 1.000 m, width 1.000 m".to_owned()]
        );
    }

    #[test]
    fn a_plain_gap_in_a_millimetre_model_is_listed_in_millimetres() {
        // The gap is kept in metres: 1 to 2 m is 1000 to 2000 mm in a millimetre model.
        let mut values = serde_json::Map::new();
        values.insert("gaps".into(), json!([[1.0, 2.0, 0, 0, 0]]));
        assert_eq!(
            gap_lines(&values, Unit::Millimetres),
            vec!["gap: from 1000.000 mm, width 1000.000 mm".to_owned()]
        );
    }
}

#[cfg(test)]
mod moved_gap_tests {
    use super::*;
    use curva_architecture::railing_gaps::{Gap, GapRefusal, Gate, HingeEnd, Swing};

    fn straight() -> Vec<[f64; 3]> {
        vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]
    }

    fn gap(from: f64, to: f64) -> Gap {
        Gap {
            from,
            to,
            gate: None,
        }
    }

    #[test]
    fn a_gap_moved_inside_the_railing_is_made_and_one_too_close_to_an_end_is_refused() {
        let gaps = [gap(1000.0, 2000.0)];
        let moved = moved_gap(&straight(), &gaps, 0, 500.0, 1500.0, 1.0).expect("it fits");
        assert_eq!(moved, vec![gap(500.0, 1500.0)]);
        assert_eq!(
            moved_gap(&straight(), &gaps, 0, 1000.0, 2950.0, 1.0),
            Err(GapRefusal::TooCloseToEnd)
        );
    }

    #[test]
    fn a_gate_across_a_corner_is_refused_with_its_reason() {
        // An L: 1000 mm along x, then 1000 mm up y. A gate from 500 to 1500 mm covers the corner.
        let l: Vec<[f64; 3]> = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]];
        let gate = Gap {
            from: 0.0,
            to: 0.0,
            gate: Some(Gate {
                hinge: HingeEnd::Start,
                swing: Swing::Left,
            }),
        };
        let gaps = [gate];
        assert_eq!(
            moved_gap(&l, &gaps, 0, 500.0, 1500.0, 1.0),
            Err(GapRefusal::Corner)
        );
    }
}
