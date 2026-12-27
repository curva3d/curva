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
