//! A slot's loop of edges, kept as plain data: a line, an arc by its three points, a circle, a
//! general curve as the points it was sampled to, and any kind this version does not know, kept as
//! it was read. No kernel type is stored, so a file does not change when the kernel does.

use crate::blocks::placed;
use crate::opo::Edge;
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::f64::consts::TAU;

/// Points an arc is sampled to, for the readers that take points.
pub const ARC_SAMPLES: usize = 16;
/// Points a full circle is sampled to, for the readers that take points.
pub const CIRCLE_SAMPLES: usize = 96;
/// How close two ends must be to join, in the model's unit.
const JOIN: f64 = 1e-6;

/// One edge of a stored loop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Value", into = "Value")]
pub enum StoredEdge {
    /// A straight side.
    Line {
        /// Where it starts.
        start: Point,
        /// Where it ends.
        end: Point,
    },
    /// An arc, through `through`, from `start` to `end`.
    Arc {
        /// Where it starts.
        start: Point,
        /// A point it passes through.
        through: Point,
        /// Where it ends.
        end: Point,
    },
    /// A whole circle in the plane of `x` and `y`.
    Circle {
        /// The centre.
        centre: Point,
        /// The radius.
        radius: f64,
        /// The direction of its first point from the centre.
        x: Point,
        /// The direction in its plane at a right angle to `x`.
        y: Point,
    },
    /// A general curve, as the points it was sampled to, in order, its end last.
    Curve {
        /// The sampled points.
        points: Vec<Point>,
    },
    /// An edge kind this version does not know, kept as it was read and written back unchanged.
    Other(Value),
}

impl From<Value> for StoredEdge {
    fn from(value: Value) -> Self {
        parse(&value).unwrap_or(StoredEdge::Other(value))
    }
}

impl From<StoredEdge> for Value {
    fn from(edge: StoredEdge) -> Self {
        match edge {
            StoredEdge::Line { start, end } => json!({"kind": "line", "start": start, "end": end}),
            StoredEdge::Arc {
                start,
                through,
                end,
            } => json!({"kind": "arc", "start": start, "through": through, "end": end}),
            StoredEdge::Circle {
                centre,
                radius,
                x,
                y,
            } => json!({"kind": "circle", "centre": centre, "radius": radius, "x": x, "y": y}),
            StoredEdge::Curve { points } => json!({"kind": "curve", "points": points}),
            StoredEdge::Other(value) => value,
        }
    }
}

fn parse(value: &Value) -> Option<StoredEdge> {
    let point = |key: &str| serde_json::from_value::<Point>(value.get(key)?.clone()).ok();
    let radius = value.get("radius").and_then(Value::as_f64);
    match value.get("kind")?.as_str()? {
        "line" => Some(StoredEdge::Line {
            start: point("start")?,
            end: point("end")?,
        }),
        "arc" => Some(StoredEdge::Arc {
            start: point("start")?,
            through: point("through")?,
            end: point("end")?,
        }),
        "circle" => Some(StoredEdge::Circle {
            centre: point("centre")?,
            radius: radius?,
            x: point("x")?,
            y: point("y")?,
        }),
        "curve" => Some(StoredEdge::Curve {
            points: serde_json::from_value(value.get("points")?.clone()).ok()?,
        }),
        _ => None,
    }
}

/// The turn from `from` to `to`, anticlockwise in plan, in `[0, TAU)`.
fn turn(from: f64, to: f64) -> f64 {
    (to - from).rem_euclid(TAU)
}

/// The circle through three plan points: its centre (at the first point's height) and radius.
pub(crate) fn circle_through(a: Point, b: Point, c: Point) -> Option<(Point, f64)> {
    let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    if d.abs() < 1e-12 {
        return None;
    }
    let (a2, b2, c2) = (
        a[0] * a[0] + a[1] * a[1],
        b[0] * b[0] + b[1] * b[1],
        c[0] * c[0] + c[1] * c[1],
    );
    let x = (a2 * (b[1] - c[1]) + b2 * (c[1] - a[1]) + c2 * (a[1] - b[1])) / d;
    let y = (a2 * (c[0] - b[0]) + b2 * (a[0] - c[0]) + c2 * (b[0] - a[0])) / d;
    let centre = [x, y, a[2]];
    let radius = ((a[0] - x).powi(2) + (a[1] - y).powi(2)).sqrt();
    Some((centre, radius))
}

/// The point at `t` radians round a circle in the plane of `x` and `y`.
pub(crate) fn on(centre: Point, radius: f64, x: Point, y: Point, t: f64) -> Point {
    // A point on an axis is exact: cos and sin leave dust of about 1e-13 there, which
    // would make a circle's ends miss each other by that much.
    let snap = |v: f64| if v.abs() < radius * 1e-12 { 0.0 } else { v };
    let (c, s) = (snap(t.cos() * radius), snap(t.sin() * radius));
    std::array::from_fn(|i| centre[i] + c * x[i] + s * y[i])
}

/// An arc's frame and sweep from its three points: it starts along `x`, turns `sweep` towards `y`.
pub(crate) fn arc_frame(
    start: Point,
    through: Point,
    end: Point,
) -> Option<(Point, f64, Point, Point, f64)> {
    let (centre, radius) = circle_through(start, through, end)?;
    let unit = |p: Point| {
        let v = [p[0] - centre[0], p[1] - centre[1]];
        let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
        [v[0] / len, v[1] / len, 0.0]
    };
    let angle = |p: Point| (p[1] - centre[1]).atan2(p[0] - centre[0]);
    let (a0, am, a1) = (angle(start), angle(through), angle(end));
    let anticlockwise = turn(a0, am) < turn(a0, a1);
    let x = unit(start);
    let (y, sweep) = if anticlockwise {
        ([-x[1], x[0], 0.0], turn(a0, a1))
    } else {
        ([x[1], -x[0], 0.0], turn(a1, a0))
    };
    Some((centre, radius, x, y, sweep))
}

/// The three points of an arc of a circle in plan: its start, its middle and its end.
#[must_use]
pub fn arc_three_points(centre: Point, radius: f64, x: Point, y: Point, sweep: f64) -> [Point; 3] {
    [
        on(centre, radius, x, y, 0.0),
        on(centre, radius, x, y, sweep / 2.0),
        on(centre, radius, x, y, sweep),
    ]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Whether an affine map only moves, turns, mirrors and scales evenly, so a circle stays a circle.
fn similar(m: &[[f64; 4]; 4]) -> bool {
    let rows = [m[0], m[1], m[2]].map(|r| [r[0], r[1], r[2]]);
    let len = dot(rows[0], rows[0]);
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * len.max(1.0);
    close(dot(rows[1], rows[1]), len)
        && close(dot(rows[2], rows[2]), len)
        && close(dot(rows[0], rows[1]), 0.0)
        && close(dot(rows[0], rows[2]), 0.0)
        && close(dot(rows[1], rows[2]), 0.0)
}

/// A direction under an affine map: its linear part only.
fn direction(m: &[[f64; 4]; 4], v: Point) -> Point {
    std::array::from_fn(|j| v[0] * m[0][j] + v[1] * m[1][j] + v[2] * m[2][j])
}

impl StoredEdge {
    /// Where the edge starts, or `None` for a kind this version does not know.
    #[must_use]
    pub fn start(&self) -> Option<Point> {
        match self {
            Self::Line { start, .. } | Self::Arc { start, .. } => Some(*start),
            Self::Circle {
                centre, radius, x, ..
            } => Some(std::array::from_fn(|i| centre[i] + radius * x[i])),
            Self::Curve { points } => points.first().copied(),
            Self::Other(_) => None,
        }
    }

    /// Where the edge ends, or `None` for a kind this version does not know.
    #[must_use]
    pub fn end(&self) -> Option<Point> {
        match self {
            Self::Line { end, .. } | Self::Arc { end, .. } => Some(*end),
            Self::Circle { .. } => self.start(),
            Self::Curve { points } => points.last().copied(),
            Self::Other(_) => None,
        }
    }

    /// The edge run the other way, for joining; a circle or an unknown kind has none.
    #[must_use]
    pub fn reversed(&self) -> Option<Self> {
        match self {
            Self::Line { start, end } => Some(Self::Line {
                start: *end,
                end: *start,
            }),
            Self::Arc {
                start,
                through,
                end,
            } => Some(Self::Arc {
                start: *end,
                through: *through,
                end: *start,
            }),
            Self::Curve { points } => Some(Self::Curve {
                points: points.iter().rev().copied().collect(),
            }),
            Self::Circle { .. } | Self::Other(_) => None,
        }
    }

    /// The points of the edge from its start, without its end (the next edge starts there). A
    /// circle is its whole sampling, since it has no end of its own.
    #[must_use]
    pub fn points(&self) -> Vec<Point> {
        match self {
            Self::Line { start, .. } => vec![*start],
            Self::Arc {
                start,
                through,
                end,
            } => match arc_frame(*start, *through, *end) {
                Some((centre, radius, x, y, sweep)) => (0..ARC_SAMPLES)
                    .map(|k| on(centre, radius, x, y, sweep * k as f64 / ARC_SAMPLES as f64))
                    .collect(),
                None => vec![*start],
            },
            Self::Circle {
                centre,
                radius,
                x,
                y,
            } => (0..CIRCLE_SAMPLES)
                .map(|k| {
                    on(
                        *centre,
                        *radius,
                        *x,
                        *y,
                        TAU * k as f64 / CIRCLE_SAMPLES as f64,
                    )
                })
                .collect(),
            Self::Curve { points } => points[..points.len().saturating_sub(1)].to_vec(),
            Self::Other(_) => Vec::new(),
        }
    }

    /// The edge as a kernel edge for the solid, or `None` when it has no exact form (a general
    /// curve, or a kind this version does not know): the loop is then solved from its points.
    #[must_use]
    pub fn to_edge(&self) -> Option<Edge> {
        match self {
            Self::Line { start, end } => Some(Edge::Line(*start, *end)),
            Self::Arc {
                start,
                through,
                end,
            } => {
                let (centre, radius, x, y, sweep) = arc_frame(*start, *through, *end)?;
                Some(Edge::Curve(Curve::Arc {
                    centre,
                    radius,
                    x,
                    y,
                    sweep,
                }))
            }
            Self::Circle {
                centre,
                radius,
                x,
                y,
            } => Some(Edge::Curve(Curve::Circle {
                centre: *centre,
                radius: *radius,
                x: *x,
                y: *y,
            })),
            Self::Curve { .. } | Self::Other(_) => None,
        }
    }

    /// The edge under an affine map. A similarity keeps a circle or an arc exact; any other map
    /// turns it into the points it becomes.
    #[must_use]
    pub fn mapped(&self, m: &[[f64; 4]; 4]) -> Self {
        let at = |p: Point| placed(p, m);
        let exact = similar(m);
        let scale = dot(direction(m, [1.0, 0.0, 0.0]), direction(m, [1.0, 0.0, 0.0])).sqrt();
        match self {
            Self::Line { start, end } => Self::Line {
                start: at(*start),
                end: at(*end),
            },
            Self::Arc {
                start,
                through,
                end,
            } if exact => Self::Arc {
                start: at(*start),
                through: at(*through),
                end: at(*end),
            },
            Self::Circle {
                centre,
                radius,
                x,
                y,
            } if exact => Self::Circle {
                centre: at(*centre),
                radius: radius * scale,
                x: direction(m, *x),
                y: direction(m, *y),
            },
            Self::Curve { points } => Self::Curve {
                points: points.iter().map(|p| at(*p)).collect(),
            },
            Self::Arc { end, .. } => {
                let mut points: Vec<Point> = self.points().into_iter().map(at).collect();
                points.push(at(*end));
                Self::Curve { points }
            }
            Self::Circle { .. } => Self::Curve {
                points: self.points().into_iter().map(at).collect(),
            },
            Self::Other(value) => Self::Other(value.clone()),
        }
    }
}

/// The points of a stored loop, in order.
#[must_use]
pub fn loop_points(edges: &[StoredEdge]) -> Vec<Point> {
    edges.iter().flat_map(StoredEdge::points).collect()
}

/// The kernel edges of a stored loop, or `None` when one of them has no exact form.
#[must_use]
pub fn loop_edges(edges: &[StoredEdge]) -> Option<Vec<Edge>> {
    edges.iter().map(StoredEdge::to_edge).collect()
}

/// Whether a stored loop has any curve (so it is kept as its edges, not only its points).
#[must_use]
pub fn is_curved(edges: &[StoredEdge]) -> bool {
    edges
        .iter()
        .any(|edge| !matches!(edge, StoredEdge::Line { .. }))
}

/// The stored edge of a kernel curve picked as an open piece: a line, an arc, or a segment of an
/// open polyline. `None` for any other curve.
#[must_use]
pub fn pieces_of(curve: &Curve) -> Option<Vec<StoredEdge>> {
    match curve {
        Curve::Line { start, end } => Some(vec![StoredEdge::Line {
            start: *start,
            end: *end,
        }]),
        Curve::Polyline {
            points,
            closed: false,
        } => Some(
            points
                .windows(2)
                .map(|w| StoredEdge::Line {
                    start: w[0],
                    end: w[1],
                })
                .collect(),
        ),
        Curve::Arc {
            centre,
            radius,
            x,
            y,
            sweep,
        } => {
            let [start, through, end] = arc_three_points(*centre, *radius, *x, *y, *sweep);
            Some(vec![StoredEdge::Arc {
                start,
                through,
                end,
            }])
        }
        _ => None,
    }
}

/// The stored edge of a whole kernel circle.
#[must_use]
pub fn circle_of(curve: &Curve) -> Option<StoredEdge> {
    match curve {
        Curve::Circle {
            centre,
            radius,
            x,
            y,
        } => Some(StoredEdge::Circle {
            centre: *centre,
            radius: *radius,
            x: *x,
            y: *y,
        }),
        _ => None,
    }
}

/// Joins open pieces, in the order given, into closed loops: each loop starts with a piece and
/// takes the next piece whose end (either way round) meets the loop's end, until it closes.
/// `None` when a piece cannot be joined to any other.
#[must_use]
pub fn join(mut pieces: Vec<StoredEdge>) -> Option<Vec<Vec<StoredEdge>>> {
    let mut loops = Vec::new();
    while !pieces.is_empty() {
        let mut edges = vec![pieces.remove(0)];
        loop {
            let start = edges[0].start()?;
            let end = edges.last()?.end()?;
            if edges.len() > 1 && (0..3).all(|i| (start[i] - end[i]).abs() <= JOIN) {
                break;
            }
            let next = pieces.iter().position(|p| {
                p.start()
                    .is_some_and(|s| (0..3).all(|i| (s[i] - end[i]).abs() <= JOIN))
                    || p.reversed()
                        .and_then(|r| r.start())
                        .is_some_and(|s| (0..3).all(|i| (s[i] - end[i]).abs() <= JOIN))
            })?;
            let piece = pieces.remove(next);
            let forward = piece
                .start()
                .is_some_and(|s| (0..3).all(|i| (s[i] - end[i]).abs() <= JOIN));
            edges.push(if forward { piece } else { piece.reversed()? });
        }
        loops.push(edges);
    }
    Some(loops)
}
