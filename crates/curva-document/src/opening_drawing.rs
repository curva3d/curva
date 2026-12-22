//! The elevation drawings of openings, kept in the model so they follow their openings. Each one
//! remembers its opening, the lower left corner of the row it stands in, the direction of the row,
//! its size, its tag, and the curves and labels drawn for it. The curves are the opening's front
//! view (the kernel's hidden lines of its built solids), or a plain rectangle of its size when it
//! has none. The labels are the tag under the drawing and its width, height and sill dimensions.
//! When the opening moves, turns or changes its size, the drawing is redrawn at its place in the
//! row, curves and labels together, as one change with that move.

use crate::Document;
use crate::annotation::{Annotation, Dimension, DimensionKind, Text, TextAlign};
use crate::blocks::{Placement, shape_placed};
use crate::opo::{self, OpoObject};
use curva_kernel::hidden::{Options, View, hidden_lines};
use curva_kernel::{Body, Curve, Point};
use serde::{Deserialize, Serialize};

/// The user text each elevation's tag is kept under, on its curves.
pub const TAG_KEY: &str = ".curva.va.opening.tag";

/// The gap between two elevations in the row, and between a drawing and its dimensions, in
/// millimetres.
pub const GAP_MM: f64 = 500.0;

/// One elevation drawing: the opening it draws, where its row starts, the row's direction, its
/// size in model units, its kind and tag, how many openings it stands for, the style and text
/// height of its labels, and the curves and annotations drawn for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpeningDrawing {
    /// The opening it is drawn from.
    pub opening: u64,
    /// The drawing's lower left corner.
    pub origin: Point,
    /// The direction of the row, along the horizontal.
    pub along: [f64; 2],
    /// The opening's width, in model units.
    pub width: f64,
    /// The opening's height, in model units.
    pub height: f64,
    /// Its kind, such as "Door".
    pub kind: String,
    /// Its tag: its kind and its size in millimetres.
    pub tag: String,
    /// How many openings of this tag it stands for.
    pub count: usize,
    /// The annotation style its labels take.
    pub style: u64,
    /// The height of its labels, in model units.
    pub text_height: f64,
    /// The curves drawn for it.
    pub curves: Vec<u64>,
    /// The labels and dimensions drawn for it.
    pub annotations: Vec<u64>,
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

/// The sill height of an opening above its floor, in model units. The floor is the level of the
/// wall it is in, or, when the wall stands on no level, the wall's own base (the height of its
/// path). Zero for a door whose bottom is on that floor.
#[must_use]
pub fn sill_of(doc: &Document, opening: &OpoObject) -> f64 {
    let floor = match opening
        .host
        .as_ref()
        .and_then(|host| doc.opo_object(host.wall))
    {
        Some(wall) => wall
            .level
            .as_ref()
            .and_then(|on| doc.state().levels.get(on.id))
            .map_or_else(
                || {
                    wall.inputs
                        .get(opo::PATH)
                        .and_then(|path| path.first())
                        .map_or(0.0, |p| p[2])
                },
                |level| level.elevation,
            ),
        None => 0.0,
    };
    opening.placement[3][2] - floor
}

/// The opening's width and height in model units: from its own values when it has them (its
/// nominal width and height, in metres), else `fallback`.
fn size_of(doc: &Document, opening: &OpoObject, fallback: (f64, f64)) -> (f64, f64) {
    let unit_mm = doc.state().unit.millimetres();
    let value = |key: &str| {
        opening
            .values
            .get(key)
            .and_then(|v| v.as_f64())
            .map(|m| m * 1000.0 / unit_mm)
    };
    (
        value("nominal_width").unwrap_or(fallback.0),
        value("nominal_height").unwrap_or(fallback.1),
    )
}

/// The labels and dimensions of a drawing: the tag under it, the width along the row and the
/// height up, and the sill height from the floor when it is above zero.
#[must_use]
pub fn annotations_for(doc: &Document, drawing: &OpeningDrawing, sill: f64) -> Vec<Annotation> {
    let gap = GAP_MM / doc.state().unit.millimetres();
    let x = [drawing.along[0], drawing.along[1], 0.0];
    let y = [0.0, 0.0, 1.0];
    let style = drawing.style;
    let o = drawing.origin;
    let (w, h) = (drawing.width, drawing.height);
    let words = if drawing.count > 1 {
        format!("{} ({})", drawing.tag, drawing.count)
    } else {
        drawing.tag.clone()
    };
    let mut out = vec![Annotation::Text(Text {
        content: words,
        origin: [o[0], o[1], o[2] - 2.0 * drawing.text_height],
        x,
        y,
        height: drawing.text_height,
        font: None,
        align: TextAlign::Left,
        style,
    })];
    // The width along the row, above the drawing, and the height up, beside it.
    let across = [o[0] + x[0] * w, o[1] + x[1] * w, o[2]];
    let top = [o[0], o[1], o[2] + h];
    let above = [o[0], o[1], o[2] + h + gap];
    let beside = [o[0] + x[0] * (w + gap), o[1] + x[1] * (w + gap), o[2]];
    for (first, second, line) in [(o, across, above), (o, top, beside)] {
        out.push(Annotation::Dimension(Dimension {
            kind: DimensionKind::Aligned,
            first,
            second,
            line,
            x,
            y,
            style,
            text: None,
        }));
    }
    // The sill, from the floor below up to the drawing's bottom, to its left.
    if sill > 1e-9 {
        let floor = [o[0], o[1], o[2] - sill];
        let line = [o[0] - x[0] * gap, o[1] - x[1] * gap, o[2]];
        out.push(Annotation::Dimension(Dimension {
            kind: DimensionKind::Vertical,
            first: floor,
            second: o,
            line,
            x,
            y,
            style,
            text: None,
        }));
    }
    out
}

impl Document {
    /// Draws an elevation drawing into the model and keeps it, so it follows its opening from now
    /// on: its curves (tagged) and its labels.
    pub fn place_opening_drawing(&mut self, mut drawing: OpeningDrawing) {
        let sill = self
            .opo_object(drawing.opening)
            .map_or(0.0, |opening| sill_of(self, opening));
        self.draw_into(&mut drawing, sill);
        self.state.opening_drawings.push(drawing);
    }

    /// Writes the curves and labels of `drawing` into the model, and sets their ids on it.
    fn draw_into(&mut self, drawing: &mut OpeningDrawing, sill: f64) {
        let curves = drawing_curves(
            self,
            drawing.opening,
            drawing.origin,
            drawing.along,
            drawing.width,
            drawing.height,
        );
        let labels = annotations_for(self, drawing, sill);
        let ids: Vec<u64> = curves.into_iter().map(|curve| self.add(curve)).collect();
        for id in &ids {
            self.set_user_text(&[*id], TAG_KEY, &drawing.tag);
        }
        drawing.curves = ids;
        drawing.annotations = labels
            .into_iter()
            .map(|label| self.add_annotation(label))
            .collect();
    }

    /// Redraws each drawing among `moved` from its opening as it now is, at the same place in its
    /// row: its curves, its labels, its size and its tag. A drawing whose own curves or labels were
    /// among `moved` was edited by hand, and is left alone.
    pub(crate) fn refresh_opening_drawings(&mut self, moved: &[u64]) {
        let due: Vec<usize> = self
            .state
            .opening_drawings
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                moved.contains(&d.opening)
                    && !d
                        .curves
                        .iter()
                        .chain(&d.annotations)
                        .any(|c| moved.contains(c))
            })
            .map(|(i, _)| i)
            .collect();
        for i in due {
            let mut drawing = self.state.opening_drawings[i].clone();
            let Some(opening) = self.opo_object(drawing.opening) else {
                continue;
            };
            let sill = sill_of(self, opening);
            let (width, height) = size_of(self, opening, (drawing.width, drawing.height));
            drawing.width = width;
            drawing.height = height;
            let unit_mm = self.state.unit.millimetres();
            drawing.tag = format!(
                "{} {:.0} x {:.0}",
                drawing.kind,
                width * unit_mm,
                height * unit_mm
            );
            self.remove(&drawing.curves);
            self.remove(&drawing.annotations);
            self.draw_into(&mut drawing, sill);
            self.state.opening_drawings[i] = drawing;
        }
    }
}
