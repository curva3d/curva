//! DimWalls: the chains an architect puts around a plan, outside in. This is the pure part: the
//! walls' runs and the openings' gaps along one side go in, and the points of each row come out in
//! order along that side. Each point keeps what it measures (a wall and its edge, or an opening and
//! its edge), so a tie can follow it later (check/dimension-links). Nothing here knows units: the
//! caller's numbers are returned as they came in.

/// Which end of a run or gap a point is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}

/// What a chain point measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measures {
    /// The outer end of the whole run of walls along the side.
    Overall(Edge),
    /// The end of a wall along the side: a face when the caller gave face runs, an axis point when
    /// it gave axis runs.
    Wall { wall: u64, edge: Edge },
    /// The end of an opening along the side.
    Opening { opening: u64, edge: Edge },
}

/// A point on a row: where it sits along the side, and what it measures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChainPoint {
    pub at: f64,
    pub measures: Measures,
}

/// A wall's extent along the side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub wall: u64,
    pub start: f64,
    pub end: f64,
}

/// An opening's extent along the side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub opening: u64,
    pub start: f64,
    pub end: f64,
}

/// The three rows, outside in. Each is its points in order along the side.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rows {
    pub overall: Vec<ChainPoint>,
    pub walls: Vec<ChainPoint>,
    pub openings: Vec<ChainPoint>,
}

/// The rows of one side. No runs gives empty rows.
#[must_use]
pub fn chain_rows(runs: &[Run], gaps: &[Gap]) -> Rows {
    let Some(first) = runs.iter().map(|r| r.start).reduce(f64::min) else {
        return Rows::default();
    };
    let last = runs.iter().map(|r| r.end).reduce(f64::max).unwrap_or(first);
    let ends = [
        ChainPoint {
            at: first,
            measures: Measures::Overall(Edge::Start),
        },
        ChainPoint {
            at: last,
            measures: Measures::Overall(Edge::End),
        },
    ];
    let mut walls: Vec<ChainPoint> = runs
        .iter()
        .flat_map(|r| {
            [
                ChainPoint {
                    at: r.start,
                    measures: Measures::Wall {
                        wall: r.wall,
                        edge: Edge::Start,
                    },
                },
                ChainPoint {
                    at: r.end,
                    measures: Measures::Wall {
                        wall: r.wall,
                        edge: Edge::End,
                    },
                },
            ]
        })
        .collect();
    let mut openings: Vec<ChainPoint> = ends.to_vec();
    openings.extend(gaps.iter().flat_map(|g| {
        [
            ChainPoint {
                at: g.start,
                measures: Measures::Opening {
                    opening: g.opening,
                    edge: Edge::Start,
                },
            },
            ChainPoint {
                at: g.end,
                measures: Measures::Opening {
                    opening: g.opening,
                    edge: Edge::End,
                },
            },
        ]
    }));
    by_position(&mut walls);
    by_position(&mut openings);
    Rows {
        overall: ends.to_vec(),
        walls,
        openings,
    }
}

/// The dimension lengths of a row: the distance between each point and the next.
#[must_use]
pub fn lengths(row: &[ChainPoint]) -> Vec<f64> {
    row.windows(2).map(|w| w[1].at - w[0].at).collect()
}

fn by_position(row: &mut [ChainPoint]) {
    row.sort_by(|a, b| a.at.total_cmp(&b.at));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 8000 by 6000 plan's south side: one run of walls from 0 to 8000, a door from 1000 to
    /// 1900 and a window from 5000 to 6200. `scale` turns millimetres into the caller's unit.
    fn south_side(scale: f64) -> Rows {
        let runs = [Run {
            wall: 1,
            start: 0.0,
            end: 8000.0 * scale,
        }];
        let gaps = [
            Gap {
                opening: 10,
                start: 1000.0 * scale,
                end: 1900.0 * scale,
            },
            Gap {
                opening: 11,
                start: 5000.0 * scale,
                end: 6200.0 * scale,
            },
        ];
        chain_rows(&runs, &gaps)
    }

    fn close(got: &[f64], want: &[f64]) {
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-9, "{got:?} against {want:?}");
        }
    }

    #[test]
    fn the_openings_row_adds_up_to_the_outline_in_millimetres() {
        let rows = south_side(1.0);
        let lengths = lengths(&rows.openings);
        close(&lengths, &[1000.0, 900.0, 3100.0, 1200.0, 1800.0]);
        close(&[lengths.iter().sum()], &[8000.0]);
    }

    #[test]
    fn the_openings_row_adds_up_to_the_outline_in_metres() {
        let rows = south_side(0.001);
        let lengths = lengths(&rows.openings);
        close(&lengths, &[1.0, 0.9, 3.1, 1.2, 1.8]);
        close(&[lengths.iter().sum()], &[8.0]);
    }

    #[test]
    fn every_point_keeps_what_it_measures() {
        let rows = south_side(1.0);
        assert_eq!(
            rows.overall.first().unwrap().measures,
            Measures::Overall(Edge::Start)
        );
        assert_eq!(
            rows.overall.last().unwrap().measures,
            Measures::Overall(Edge::End)
        );
        assert!(rows.openings.iter().any(|p| p.measures
            == Measures::Opening {
                opening: 11,
                edge: Edge::Start
            }));
        assert_eq!(rows.walls.len(), 2);
        assert_eq!(
            rows.walls[0].measures,
            Measures::Wall {
                wall: 1,
                edge: Edge::Start
            }
        );
    }

    #[test]
    fn no_walls_give_no_rows() {
        assert_eq!(chain_rows(&[], &[]), Rows::default());
    }
}
