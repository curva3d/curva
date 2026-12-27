//! The rules for a railing's gaps and gates: where a gap may go along a path, and what a gate is.
//! A gap is a stretch of a railing's path with no railing, from one distance along the path to
//! another, in the model's unit. Commands and the railing's own build read these rules from here.

/// Which end of a gate has its hinge: the start or the end of the gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HingeEnd {
    Start,
    End,
}

/// Which way a gate swings, seen from the direction the path runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Swing {
    Left,
    Right,
}

/// A gate in a gap: its hinge and its swing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gate {
    pub hinge: HingeEnd,
    pub swing: Swing,
}

/// A gap: a stretch of the path, from `from` to `to` in the model's unit along the path, with no
/// railing. A gate, if any, hangs across it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub from: f64,
    pub to: f64,
    pub gate: Option<Gate>,
}

/// Why a gap is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GapRefusal {
    /// The gap runs off the path, or is back to front.
    Outside,
    /// It overlaps a gap that is already there.
    Overlaps,
    /// It stops less than the least distance from an end of the railing, and does not start or
    /// end exactly at that end.
    TooCloseToEnd,
    /// A gate would cross a corner of the railing: its leaf must be one straight run.
    Corner,
}

/// Checks a new gap on a path `total` long, with `existing` gaps already there. `min_end` is the
/// least distance from an end the gap may stop at, in the model's unit. A gap that touches an
/// existing one at its edge does not overlap it.
pub fn check_gap(
    total: f64,
    min_end: f64,
    existing: &[Gap],
    new: &Gap,
) -> Result<(), GapRefusal> {
    if !(0.0..=total).contains(&new.from) || !(0.0..=total).contains(&new.to) || new.to <= new.from {
        return Err(GapRefusal::Outside);
    }
    if existing
        .iter()
        .any(|gap| new.from < gap.to && gap.from < new.to)
    {
        return Err(GapRefusal::Overlaps);
    }
    let too_close = |distance: f64| distance > 0.0 && distance < min_end;
    if too_close(new.from) || too_close(total - new.to) {
        return Err(GapRefusal::TooCloseToEnd);
    }
    Ok(())
}

/// The distance along the path, in the model's unit from its first point, of the point on it
/// nearest to `at`: where a click on a railing lands on its path.
#[must_use]
pub fn distance_along(path: &[curva_kernel::Point], at: curva_kernel::Point) -> f64 {
    let mut best = (f64::MAX, 0.0);
    let mut before = 0.0;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let len2: f64 = (0..3).map(|k| (b[k] - a[k]).powi(2)).sum();
        let len = len2.sqrt();
        let t = if len2 > 0.0 {
            ((0..3).map(|k| (at[k] - a[k]) * (b[k] - a[k])).sum::<f64>() / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let foot: [f64; 3] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
        let miss: f64 = (0..3).map(|k| (at[k] - foot[k]).powi(2)).sum();
        if miss < best.0 {
            best = (miss, before + len * t);
        }
        before += len;
    }
    best.1
}

/// The gaps a railing keeps in its values: each `[from, to, gate, hinge, swing]` in OPO's metres,
/// with the gate as 0 or 1, the hinge as 0 for the start and 1 for the end, the swing as 0 for left
/// and 1 for right. The distances come back in the model's unit (millimetres per unit `unit`).
#[must_use]
pub fn gaps_from_values(values: &serde_json::Map<String, serde_json::Value>, unit: f64) -> Vec<Gap> {
    let to_unit = |m: f64| m * 1000.0 / unit;
    values
        .get("gaps")
        .and_then(serde_json::Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|gap| {
                    let n = |i: usize| gap.get(i).and_then(serde_json::Value::as_f64);
                    let (from, to) = (n(0)?, n(1)?);
                    let gate = (n(2).unwrap_or(0.0) > 0.5).then(|| Gate {
                        hinge: if n(3).unwrap_or(0.0) > 0.5 {
                            HingeEnd::End
                        } else {
                            HingeEnd::Start
                        },
                        swing: if n(4).unwrap_or(0.0) > 0.5 {
                            Swing::Right
                        } else {
                            Swing::Left
                        },
                    });
                    Some(Gap {
                        from: to_unit(from),
                        to: to_unit(to),
                        gate,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The gaps as they are kept in a railing's values: see [`gaps_from_values`]. `unit` is the
/// model's unit in millimetres.
#[must_use]
pub fn gaps_to_values(gaps: &[Gap], unit: f64) -> serde_json::Value {
    let to_m = |d: f64| d * unit / 1000.0;
    serde_json::Value::Array(
        gaps.iter()
            .map(|gap| {
                let (gate, hinge, swing) = match gap.gate {
                    Some(g) => (
                        1,
                        u8::from(g.hinge == HingeEnd::End),
                        u8::from(g.swing == Swing::Right),
                    ),
                    None => (0, 0, 0),
                };
                serde_json::json!([to_m(gap.from), to_m(gap.to), gate, hinge, swing])
            })
            .collect(),
    )
}

/// A gate's leaf is one straight run, so a gate may not cover a corner of the railing. `corner`
/// is whether the gap has a corner of its path inside it (see `railings::corner_within`).
pub fn check_corner(gap: &Gap, corner: bool) -> Result<(), GapRefusal> {
    if gap.gate.is_some() && corner {
        Err(GapRefusal::Corner)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gap(from: f64, to: f64) -> Gap {
        Gap {
            from,
            to,
            gate: None,
        }
    }

    #[test]
    fn a_gap_in_a_3000_mm_railing_with_a_100_mm_end_limit() {
        let total = 3000.0;
        let min = 100.0;
        assert_eq!(check_gap(total, min, &[], &gap(1000.0, 2000.0)), Ok(()));
        // Starts exactly at the start: allowed, however short it is from the end.
        assert_eq!(check_gap(total, min, &[], &gap(0.0, 500.0)), Ok(()));
        // Ends exactly at the end: allowed.
        assert_eq!(check_gap(total, min, &[], &gap(2500.0, 3000.0)), Ok(()));
        // 50 mm from the start, not at it: refused.
        assert_eq!(
            check_gap(total, min, &[], &gap(50.0, 500.0)),
            Err(GapRefusal::TooCloseToEnd)
        );
        // 50 mm short of the end: refused.
        assert_eq!(
            check_gap(total, min, &[], &gap(2000.0, 2950.0)),
            Err(GapRefusal::TooCloseToEnd)
        );
    }

    #[test]
    fn a_gap_that_overlaps_another_is_refused_and_one_that_touches_it_is_not() {
        let total = 3000.0;
        let existing = [gap(1000.0, 2000.0)];
        assert_eq!(
            check_gap(total, 100.0, &existing, &gap(1500.0, 2500.0)),
            Err(GapRefusal::Overlaps)
        );
        assert_eq!(check_gap(total, 100.0, &existing, &gap(2000.0, 2500.0)), Ok(()));
    }

    #[test]
    fn a_gap_off_the_path_or_back_to_front_is_refused() {
        assert_eq!(
            check_gap(3000.0, 100.0, &[], &gap(2000.0, 4000.0)),
            Err(GapRefusal::Outside)
        );
        assert_eq!(
            check_gap(3000.0, 100.0, &[], &gap(2000.0, 1000.0)),
            Err(GapRefusal::Outside)
        );
    }

    #[test]
    fn the_same_rules_hold_in_metres() {
        // A 3 m railing: the end limit is 0.1 m.
        let total = 3.0;
        assert_eq!(check_gap(total, 0.1, &[], &gap(1.0, 2.0)), Ok(()));
        assert_eq!(
            check_gap(total, 0.1, &[], &gap(0.05, 0.5)),
            Err(GapRefusal::TooCloseToEnd)
        );
        assert_eq!(
            check_gap(total, 0.1, &[gap(1.0, 2.0)], &gap(1.5, 2.5)),
            Err(GapRefusal::Overlaps)
        );
    }
}

#[cfg(test)]
mod placing_tests {
    use super::*;
    use curva_kernel::Point;
    use serde_json::{Map, Value, json};

    #[test]
    fn a_click_lands_on_the_path_at_its_distance_in_millimetres() {
        // A 3000 mm run along x: a click at x 1200 and 40 mm off the run is 1200 mm along it.
        let path: [Point; 2] = [[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]];
        assert!((distance_along(&path, [1200.0, 40.0, 0.0]) - 1200.0).abs() < 1e-9);
        // Past the end, it lands on the end.
        assert!((distance_along(&path, [9000.0, 0.0, 0.0]) - 3000.0).abs() < 1e-9);
    }

    #[test]
    fn a_click_lands_on_the_path_at_its_distance_in_metres_round_a_corner() {
        // Two 1 m runs: a click on the second, 0.5 m up it, is 1.5 m along the path.
        let path: [Point; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]];
        assert!((distance_along(&path, [1.02, 0.5, 0.0]) - 1.5).abs() < 1e-9);
    }

    #[test]
    fn a_gate_survives_saving_and_reading_back_in_metres() {
        // A 3 m railing in a metre model (1000 mm a unit): a gate from 1 to 2 m, hinged at the end, swinging right.
        let gate = Gap {
            from: 1.0,
            to: 2.0,
            gate: Some(Gate {
                hinge: HingeEnd::End,
                swing: Swing::Right,
            }),
        };
        let saved = gaps_to_values(&[gate], 1000.0);
        assert_eq!(saved, json!([[1.0, 2.0, 1, 1, 1]]));
        let mut values = Map::new();
        values.insert("gaps".into(), Value::Array(vec![saved[0].clone()]));
        assert_eq!(gaps_from_values(&values, 1000.0), vec![gate]);
    }

    #[test]
    fn a_gap_saved_in_a_millimetre_model_reads_back_in_millimetres() {
        let gap = Gap {
            from: 1000.0,
            to: 2000.0,
            gate: None,
        };
        let saved = gaps_to_values(&[gap], 1.0);
        assert_eq!(saved, json!([[1.0, 2.0, 0, 0, 0]]));
        let mut values = Map::new();
        values.insert("gaps".into(), saved);
        assert_eq!(gaps_from_values(&values, 1.0), vec![gap]);
    }
}

#[cfg(test)]
mod corner_tests {
    use super::*;

    #[test]
    fn a_gate_across_a_corner_is_refused_and_a_plain_gap_is_not() {
        let gate = Gap {
            from: 1000.0,
            to: 2000.0,
            gate: Some(Gate {
                hinge: HingeEnd::Start,
                swing: Swing::Left,
            }),
        };
        assert_eq!(check_corner(&gate, true), Err(GapRefusal::Corner));
        assert_eq!(check_corner(&gate, false), Ok(()));
        let plain = Gap { gate: None, ..gate };
        assert_eq!(check_corner(&plain, true), Ok(()));
    }
}
