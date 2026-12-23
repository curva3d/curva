//! The distances from a selected wall or opening to its neighbours, as plain functions: the nearest
//! parallel wall on each side, the nearest crossing wall at each end, and for an opening the next
//! opening or the wall's end on each side. Walls are measured face to face: from the face of the
//! selected wall that looks at the neighbour to the neighbour's face that looks back. Nothing here
//! paints or edits; the search looks only at walls whose boxes lie near the selected one.

// Until the painter uses them, the functions below are only called from tests.
#![allow(dead_code)]

/// Below this, two directions count as parallel, or a length as none.
const EPSILON: f64 = 1e-9;

/// A wall in plan, in model units: its ends, its total thickness and its id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plan {
    pub(crate) id: u64,
    pub(crate) a: [f64; 2],
    pub(crate) b: [f64; 2],
    pub(crate) thickness: f64,
}

/// Which side of a wall a neighbour lies on, looking from its start to its end: left or right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
}

/// The distance from the selected wall to a neighbour on one side, face to face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Gap {
    pub(crate) neighbour: u64,
    pub(crate) distance: f64,
}

/// The distance from one end of the selected wall to the nearest crossing wall, face to face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EndGap {
    pub(crate) neighbour: u64,
    pub(crate) distance: f64,
}

/// An opening along its wall, as the distances along the wall from its start, in model units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Span {
    pub(crate) id: u64,
    pub(crate) start: f64,
    pub(crate) end: f64,
}

/// The distance from an opening's edge to the next opening, or to the wall's end, on one side.
/// `neighbour` is None when the distance is to the wall's end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OpeningGap {
    pub(crate) neighbour: Option<u64>,
    pub(crate) distance: f64,
}

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn length(a: [f64; 2]) -> f64 {
    a[0].hypot(a[1])
}

/// The walls whose plan boxes lie within `reach` of the selected wall's box, leaving the selected
/// wall out. Only these are looked at, so a search of 800 walls stays quick.
pub(crate) fn near(walls: &[Plan], selected: &Plan, reach: f64) -> Vec<Plan> {
    let (low, high) = bounds(selected, reach);
    walls
        .iter()
        .filter(|wall| wall.id != selected.id)
        .filter(|wall| {
            let (wl, wh) = bounds(wall, 0.0);
            wl[0] <= high[0] && wh[0] >= low[0] && wl[1] <= high[1] && wh[1] >= low[1]
        })
        .copied()
        .collect()
}

/// The box of a wall's plan, grown by `grow` on every side.
fn bounds(wall: &Plan, grow: f64) -> ([f64; 2], [f64; 2]) {
    let low = [
        wall.a[0].min(wall.b[0]) - grow,
        wall.a[1].min(wall.b[1]) - grow,
    ];
    let high = [
        wall.a[0].max(wall.b[0]) + grow,
        wall.a[1].max(wall.b[1]) + grow,
    ];
    (low, high)
}

/// The nearest parallel wall on the left and on the right of the selected wall, face to face. A
/// wall counts when its extent overlaps the selected wall's along it and its faces do not touch.
pub(crate) fn parallel_gaps(selected: &Plan, walls: &[Plan]) -> [Option<(Side, Gap)>; 2] {
    let d = sub(selected.b, selected.a);
    let len = length(d);
    if len < EPSILON {
        return [None, None];
    }
    let u = [d[0] / len, d[1] / len];
    let n = [-u[1], u[0]];
    let mut best: [Option<(Side, Gap)>; 2] = [None, None];
    for wall in walls.iter().filter(|w| w.id != selected.id) {
        let e = sub(wall.b, wall.a);
        let wl = length(e);
        if wl < EPSILON {
            continue;
        }
        let v = [e[0] / wl, e[1] / wl];
        if cross(u, v).abs() > 1e-6 {
            continue;
        }
        let pa = dot(sub(wall.a, selected.a), u);
        let pb = dot(sub(wall.b, selected.a), u);
        let (lo, hi) = (pa.min(pb), pa.max(pb));
        if hi <= 0.0 || lo >= len {
            continue;
        }
        let offset = dot(sub(wall.a, selected.a), n);
        let distance = offset.abs() - (selected.thickness + wall.thickness) / 2.0;
        if distance <= 0.0 {
            continue;
        }
        let (side, slot) = if offset > 0.0 {
            (Side::Left, 0)
        } else {
            (Side::Right, 1)
        };
        let nearer = match best[slot] {
            Some((_, gap)) => distance < gap.distance,
            None => true,
        };
        if nearer {
            best[slot] = Some((
                side,
                Gap {
                    neighbour: wall.id,
                    distance,
                },
            ));
        }
    }
    best
}

/// The nearest crossing wall at the start and at the end of the selected wall, face to face. A
/// crossing wall is one whose line meets the selected wall within its length, at an angle; its
/// distance is from the selected end to its nearer face along the selected wall, never below zero.
pub(crate) fn end_gaps(selected: &Plan, walls: &[Plan]) -> [Option<EndGap>; 2] {
    let d = sub(selected.b, selected.a);
    let len = length(d);
    if len < EPSILON {
        return [None, None];
    }
    let mut best: [Option<EndGap>; 2] = [None, None];
    for wall in walls.iter().filter(|w| w.id != selected.id) {
        let e = sub(wall.b, wall.a);
        let denom = cross(d, e);
        if denom.abs() < EPSILON {
            continue;
        }
        let start = sub(wall.a, selected.a);
        // Where the two lines meet: `t` along the selected wall, `s` along the neighbour.
        let t = cross(start, e) / denom;
        let s = cross(start, d) / denom;
        if !(0.0..=1.0).contains(&s) {
            continue;
        }
        let along = t * len;
        if !(0.0..=len).contains(&along) {
            continue;
        }
        for (slot, end) in [(0usize, 0.0), (1usize, len)] {
            // A crossing wall that the end already touches or joins gives no gap at all.
            let distance = (along - end).abs() - wall.thickness / 2.0;
            if distance <= 0.0 {
                continue;
            }
            let nearer = match best[slot] {
                Some(gap) => distance < gap.distance,
                None => true,
            };
            if nearer {
                best[slot] = Some(EndGap {
                    neighbour: wall.id,
                    distance,
                });
            }
        }
    }
    best
}

/// The distances from an opening's edges to the next opening, or to the wall's end, on each side.
/// None when `this` is not among the openings.
pub(crate) fn opening_gaps(
    wall_length: f64,
    openings: &[Span],
    this: u64,
) -> Option<[OpeningGap; 2]> {
    let me = openings.iter().find(|span| span.id == this)?;
    let before = openings
        .iter()
        .filter(|span| span.id != this && span.end <= me.start)
        .max_by(|x, y| x.end.total_cmp(&y.end));
    let after = openings
        .iter()
        .filter(|span| span.id != this && span.start >= me.end)
        .min_by(|x, y| x.start.total_cmp(&y.start));
    let left = match before {
        Some(span) => OpeningGap {
            neighbour: Some(span.id),
            distance: me.start - span.end,
        },
        None => OpeningGap {
            neighbour: None,
            distance: me.start,
        },
    };
    let right = match after {
        Some(span) => OpeningGap {
            neighbour: Some(span.id),
            distance: span.start - me.end,
        },
        None => OpeningGap {
            neighbour: None,
            distance: wall_length - me.end,
        },
    };
    Some([left, right])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(id: u64, a: [f64; 2], b: [f64; 2], thickness: f64) -> Plan {
        Plan {
            id,
            a,
            b,
            thickness,
        }
    }

    #[test]
    fn a_parallel_wall_is_measured_from_face_to_face_on_its_own_side() {
        let selected = wall(1, [0.0, 0.0], [4000.0, 0.0], 200.0);
        let left = wall(2, [0.0, 1000.0], [4000.0, 1000.0], 200.0);
        let right = wall(3, [0.0, -500.0], [4000.0, -500.0], 100.0);
        let gaps = parallel_gaps(&selected, &[left, right]);
        // 1000 between the centres, less half of each thickness: 1000 - 100 - 100 = 800.
        assert_eq!(
            gaps[0],
            Some((
                Side::Left,
                Gap {
                    neighbour: 2,
                    distance: 800.0
                }
            ))
        );
        // 500 between the centres, less 100 and 50: 350.
        assert_eq!(
            gaps[1],
            Some((
                Side::Right,
                Gap {
                    neighbour: 3,
                    distance: 350.0
                }
            ))
        );
    }

    #[test]
    fn the_nearest_parallel_wall_on_a_side_is_the_one_that_is_measured() {
        let selected = wall(1, [0.0, 0.0], [4000.0, 0.0], 200.0);
        let far = wall(2, [0.0, 3000.0], [4000.0, 3000.0], 200.0);
        let near_wall = wall(3, [0.0, 1000.0], [4000.0, 1000.0], 200.0);
        let gaps = parallel_gaps(&selected, &[far, near_wall]);
        assert_eq!(gaps[0].map(|(_, gap)| gap.neighbour), Some(3));
    }

    #[test]
    fn a_parallel_wall_that_does_not_overlap_along_the_wall_is_no_neighbour() {
        let selected = wall(1, [0.0, 0.0], [4000.0, 0.0], 200.0);
        let beyond = wall(2, [5000.0, 1000.0], [9000.0, 1000.0], 200.0);
        assert_eq!(parallel_gaps(&selected, &[beyond]), [None, None]);
    }

    #[test]
    fn touching_or_overlapping_faces_give_no_gap() {
        let selected = wall(1, [0.0, 0.0], [4000.0, 0.0], 200.0);
        let touching = wall(2, [0.0, 150.0], [4000.0, 150.0], 200.0);
        assert_eq!(parallel_gaps(&selected, &[touching]), [None, None]);
    }

    #[test]
    fn a_crossing_wall_is_measured_from_the_end_it_is_nearest_to() {
        let selected = wall(1, [0.0, 0.0], [4000.0, 0.0], 200.0);
        let at_start = wall(2, [300.0, -1000.0], [300.0, 1000.0], 200.0);
        let at_end = wall(3, [3500.0, -1000.0], [3500.0, 1000.0], 100.0);
        let gaps = end_gaps(&selected, &[at_start, at_end]);
        // 300 from the start, less half the crossing wall's thickness: 200.
        assert_eq!(
            gaps[0],
            Some(EndGap {
                neighbour: 2,
                distance: 200.0
            })
        );
        // 500 from the end, less 50: 450.
        assert_eq!(
            gaps[1],
            Some(EndGap {
                neighbour: 3,
                distance: 450.0
            })
        );
    }

    #[test]
    fn a_wall_that_meets_another_only_at_its_end_is_zero_from_that_end() {
        let selected = wall(1, [0.0, 0.0], [4000.0, 0.0], 200.0);
        let joined = wall(2, [4000.0, -2000.0], [4000.0, 0.0], 200.0);
        let gaps = end_gaps(&selected, &[joined]);
        assert_eq!(gaps[1], None, "a joined end shows nothing, not a zero");
    }

    #[test]
    fn the_search_looks_only_at_walls_whose_boxes_are_near() {
        let selected = wall(1, [0.0, 0.0], [1000.0, 0.0], 200.0);
        let walls: Vec<Plan> = (0..800u32)
            .map(|i| {
                let x = f64::from(i) * 2000.0;
                wall(u64::from(i) + 2, [x, 500.0], [x + 1000.0, 500.0], 200.0)
            })
            .collect();
        let found = near(&walls, &selected, 1500.0);
        assert!(found.len() < 5, "{} walls looked at", found.len());
        assert!(found.iter().all(|w| w.id != selected.id));
    }

    #[test]
    fn an_opening_measures_to_the_next_opening_or_the_wall_end() {
        let spans = [
            Span {
                id: 1,
                start: 500.0,
                end: 1400.0,
            },
            Span {
                id: 2,
                start: 2000.0,
                end: 2900.0,
            },
        ];
        let [left, right] = opening_gaps(5000.0, &spans, 2).expect("opening 2 is here");
        assert_eq!(
            left,
            OpeningGap {
                neighbour: Some(1),
                distance: 600.0
            }
        );
        assert_eq!(
            right,
            OpeningGap {
                neighbour: None,
                distance: 2100.0
            }
        );
        let [first_left, _] = opening_gaps(5000.0, &spans, 1).expect("opening 1 is here");
        assert_eq!(
            first_left,
            OpeningGap {
                neighbour: None,
                distance: 500.0
            }
        );
        assert_eq!(opening_gaps(5000.0, &spans, 9), None);
    }
}
