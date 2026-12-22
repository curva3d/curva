//! The elevation drawings of openings, kept in the model so they follow their openings. Each one
//! remembers its opening, the lower left corner of the row it stands in, the direction of the row,
//! its size, its tag and the curves drawn for it. The curves are the opening's front view (the
//! kernel's hidden lines of its built solids), or a plain rectangle of its size when it has none.
//! They are redrawn when the opening moves or turns, as one change with that move.

use crate::Document;
use crate::blocks::{Placement, shape_placed};
use curva_kernel::hidden::{Options, View, hidden_lines};
use curva_kernel::{Body, Curve, Point};
use serde::{Deserialize, Serialize};

/// The user text each elevation's tag is kept under, on its curves and on the opening.
pub const TAG_KEY: &str = ".curva.va.opening.tag";

/// One elevation drawing: the opening it draws, where its row starts, the row's direction, its
/// size in model units, its tag, and the curves that draw it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpeningDrawing {
    /// The opening it is drawn from.
    pub opening: u64,
    /// The drawing's lower left corner.
    pub origin: Point,
    /// The direction of the row, along the horizontal.
    pub along: [f64; 2],
    /// The opening's width and height, in model units, for the plain rectangle.
    pub width: f64,
    /// The opening's height, in model units.
    pub height: f64,
    /// Its type and size, as its tag.
    pub tag: String,
    /// The curves drawn for it.
    pub curves: Vec<u64>,
}

/// `p` moved by `v`.
fn moved(p: Point, v: [f64; 3]) -> Point {
    [p[0] + v[0], p[1] + v[1], p[2] + v[2]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: Point) -> Point {
    let length = dot(v, v).sqrt();
    if length > 1e-12 {
        v.map(|c| c / length)
    } else {
        v
    }
}

/// The opening's built solids, placed where the opening is.
fn opening_bodies(doc: &Document, id: u64) -> Vec<Body> {
    let Some(opening) = doc.opo_object(id) else {
        return Vec::new();
    };
    let Some(built) = opening.built else {
        return Vec::new();
    };
    let Some(definition) = doc.definitions().iter().find(|d| d.id == built) else {
        return Vec::new();
    };
    definition
        .objects
        .iter()
        .filter_map(|object| shape_placed(&object.shape, &opening.placement))
        .filter_map(|shape| shape.body().cloned())
        .collect()
}

/// The view from the opening's front: right along its first axis, up along its third, looking
/// out of the side its second axis points away from.
fn front_view(placement: &Placement) -> View {
    let axis = |i: usize| unit([placement[i][0], placement[i][1], placement[i][2]]);
    let right = axis(0);
    let up = axis(2);
    let normal = cross(right, up);
    let forward = [-normal[0], -normal[1], -normal[2]];
    let origin = [placement[3][0], placement[3][1], placement[3][2]];
    View {
        eye: std::array::from_fn(|i| origin[i] - forward[i] * 1e9),
        forward,
        right,
        up,
        parallel: true,
    }
}

/// The eight corners of a box.
fn corners(lo: Point, hi: Point) -> impl Iterator<Item = Point> {
    (0..8u32).map(move |bits| -> Point {
        std::array::from_fn(|i| if bits >> i & 1 == 1 { hi[i] } else { lo[i] })
    })
}

/// The opening's front view as curves in view coordinates (right, up, 0), and the lower left
/// corner of its drawing in those coordinates. None when it has no built solids to draw.
fn front_lines(doc: &Document, id: u64) -> Option<(Vec<Curve>, [f64; 2])> {
    let opening = doc.opo_object(id)?;
    let bodies = opening_bodies(doc, id);
    if bodies.is_empty() {
        return None;
    }
    let view = front_view(&opening.placement);
    let drawn = hidden_lines(&bodies, &[], &view, Options::default()).ok()?;
    let mut low = [f64::INFINITY; 2];
    for body in &bodies {
        let (lo, hi) = body.bounds().ok()?;
        for corner in corners(lo, hi) {
            low[0] = low[0].min(dot(corner, view.right));
            low[1] = low[1].min(dot(corner, view.up));
        }
    }
    Some((drawn.into_iter().map(|line| line.curve).collect(), low))
}

/// The opening's plain rectangle of its size, in the row's direction and up.
fn rectangle(origin: Point, along: [f64; 3], width: f64, height: f64) -> Vec<Curve> {
    let up = [0.0, 0.0, height];
    let far = moved(origin, [along[0] * width, along[1] * width, 0.0]);
    let corners = vec![origin, far, moved(far, up), moved(origin, up)];
    Curve::polyline(corners, true).ok().into_iter().collect()
}

/// The curves of an elevation drawing of `opening`, standing at `origin` along `along`: its front
/// view when it has built solids, else a rectangle of `width` by `height`.
#[must_use]
pub fn drawing_curves(
    doc: &Document,
    opening: u64,
    origin: Point,
    along: [f64; 2],
    width: f64,
    height: f64,
) -> Vec<Curve> {
    let [ux, uy] = along;
    match front_lines(doc, opening) {
        Some((lines, low)) => {
            // View coordinates to the row: right along the row, up the model's z, from the
            // drawing's lower left corner.
            let map = [
                [ux, uy, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 0.0],
                [
                    origin[0] - ux * low[0],
                    origin[1] - uy * low[0],
                    origin[2] - low[1],
                    1.0,
                ],
            ];
            lines
                .iter()
                .filter_map(|line| line.mapped_affine(map).ok())
                .collect()
        }
        None => rectangle(origin, [ux, uy, 0.0], width, height),
    }
}

impl Document {
    /// Keeps an elevation drawing, so it follows its opening from now on.
    pub fn record_opening_drawing(&mut self, drawing: OpeningDrawing) {
        self.state.opening_drawings.push(drawing);
    }

    /// Redraws the elevation of each opening among `moved` from the opening as it now is, at the
    /// same place in its row. A drawing whose own curves are among `moved` was edited by hand, and
    /// is left alone.
    pub(crate) fn refresh_opening_drawings(&mut self, moved: &[u64]) {
        let due: Vec<usize> = self
            .state
            .opening_drawings
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                moved.contains(&d.opening) && !d.curves.iter().any(|c| moved.contains(c))
            })
            .map(|(i, _)| i)
            .collect();
        for i in due {
            let drawing = self.state.opening_drawings[i].clone();
            let curves = drawing_curves(
                self,
                drawing.opening,
                drawing.origin,
                drawing.along,
                drawing.width,
                drawing.height,
            );
            self.remove(&drawing.curves);
            let ids: Vec<u64> = curves.into_iter().map(|curve| self.add(curve)).collect();
            for id in &ids {
                self.set_user_text(&[*id], TAG_KEY, &drawing.tag);
            }
            self.state.opening_drawings[i].curves = ids;
        }
    }
}
