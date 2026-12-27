//! The elevation drawings of openings, kept in the model so they follow their openings. A drawing
//! stands for one or more identical openings (the same type and size), its members. It is drawn
//! from its first member, at its place in its row: its curves (the opening's front view, or a plain
//! rectangle of its size), its tag under it, and its width, height and sill dimensions. When a
//! member moves, turns or changes its size, the drawing is redrawn in the same change. A member
//! that no longer matches leaves the drawing: it joins another drawing of its size, or starts one at
//! the end of the row. The drawing stays with the members that still match.

use crate::Document;
use crate::Shape;
use crate::annotation::{Annotation, Dimension, DimensionKind, Text, TextAlign};
use crate::blocks::{Placement, shape_placed};
use crate::opo::{self, OpoObject};
use curva_kernel::hidden::{Options, View, hidden_lines};
use curva_kernel::{Body, Curve, Point};
use serde::{Deserialize, Serialize};

/// The user text each elevation's tag is kept under, on its curves.
pub const TAG_KEY: &str = ".curva.va.opening.tag";

/// The user text an opening's plan label is recorded under: the label's object id, a tab, and the
/// opening's kind.
pub const PLAN_KEY: &str = ".curva.va.opening.plan";

/// The gap between two elevations in the row, and between a drawing and its dimensions, in
/// millimetres.
pub const GAP_MM: f64 = 500.0;

/// One opening a drawing stands for, with the type and size it had when last checked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    /// The opening.
    pub opening: u64,
    /// Its kind, such as "Door".
    pub kind: String,
    /// Its type, by key into the document's types.
    pub opo_type: String,
    /// Its width, in model units.
    pub width: f64,
    /// Its height, in model units.
    pub height: f64,
}

/// The kind an opening's type names, as its tag and its drawing name it: "Door" for a door type,
/// else "Window".
#[must_use]
pub fn kind_of_type(opo_type: &str) -> &'static str {
    if opo_type.starts_with("door") {
        "Door"
    } else {
        "Window"
    }
}

/// One elevation drawing: its members, where its row starts, the row's direction, its key (type and
/// size), the style and text height of its labels, and the curves and annotations drawn for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpeningDrawing {
    /// The openings it stands for, the first one drawn from.
    pub members: Vec<Member>,
    /// The drawing's lower left corner.
    pub origin: Point,
    /// The direction of the row, along the horizontal.
    pub along: [f64; 2],
    /// Its kind, such as "Door".
    pub kind: String,
    /// The type its members share.
    pub opo_type: String,
    /// The width its members share, in model units.
    pub width: f64,
    /// The height its members share, in model units.
    pub height: f64,
    /// The annotation style its labels take.
    pub style: u64,
    /// The height of its labels, in model units.
    pub text_height: f64,
    /// The curves drawn for it.
    pub curves: Vec<u64>,
    /// The labels and dimensions drawn for it.
    pub annotations: Vec<u64>,
}

impl OpeningDrawing {
    /// The opening it is drawn from.
    #[must_use]
    pub fn opening(&self) -> Option<u64> {
        self.members.first().map(|m| m.opening)
    }

    /// Whether `m` is of this drawing's type and size.
    fn takes(&self, m: &Member) -> bool {
        m.opo_type == self.opo_type
            && (m.width - self.width).abs() < 1e-9
            && (m.height - self.height).abs() < 1e-9
    }

    /// The tag: its kind and its size in millimetres.
    fn tag(&self, unit_mm: f64) -> String {
        format!(
            "{} {:.0} x {:.0}",
            self.kind,
            self.width * unit_mm,
            self.height * unit_mm
        )
    }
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

/// The distance between two points.
fn dist(a: Point, b: Point) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The view from the opening's front: right along its first axis, up along its third, looking
/// out of the side its second axis points away from.
fn front_view(placement: &Placement, reach: f64) -> View {
    let axis = |i: usize| unit([placement[i][0], placement[i][1], placement[i][2]]);
    let right = axis(0);
    let up = axis(2);
    let normal = cross(right, up);
    let forward = [-normal[0], -normal[1], -normal[2]];
    let origin = [placement[3][0], placement[3][1], placement[3][2]];
    View {
        eye: std::array::from_fn(|i| origin[i] - forward[i] * reach),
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
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for body in &bodies {
        let (l, h) = body.bounds().ok()?;
        for i in 0..3 {
            lo[i] = lo[i].min(l[i]);
            hi[i] = hi[i].max(h[i]);
        }
    }
    // The eye stands twice the opening's own diagonal away, out of the way of all of it.
    let view = front_view(&opening.placement, 2.0 * dist(lo, hi));
    let drawn = hidden_lines(&bodies, &[], &view, Options::default()).ok()?;
    let mut low = [f64::INFINITY; 2];
    for corner in corners(lo, hi) {
        low[0] = low[0].min(dot(corner, view.right));
        low[1] = low[1].min(dot(corner, view.up));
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
    let unit_mm = doc.state().unit.millimetres();
    let gap = GAP_MM / unit_mm;
    let x = [drawing.along[0], drawing.along[1], 0.0];
    let y = [0.0, 0.0, 1.0];
    let style = drawing.style;
    let o = drawing.origin;
    let (w, h) = (drawing.width, drawing.height);
    let count = drawing.members.len();
    let tag = drawing.tag(unit_mm);
    let words = if count > 1 {
        format!("{tag} ({count})")
    } else {
        tag
    };
    let mut out = vec![Annotation::Text(Text {
        content: words,
        origin: [o[0], o[1], o[2] - 2.0 * drawing.text_height],
        x,
        y,
        height: drawing.text_height,
        font: None,
        align: TextAlign::Left,
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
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
            text_offset: None,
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
            text_offset: None,
        }));
    }
    out
}

fn same_size(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

impl Document {
    /// Draws an elevation drawing into the model and keeps it, so it follows its members from now
    /// on: its curves (tagged) and its labels.
    pub fn place_opening_drawing(&mut self, mut drawing: OpeningDrawing) {
        let Some(first) = drawing.opening() else {
            return;
        };
        let sill = self
            .opo_object(first)
            .map_or(0.0, |opening| sill_of(self, opening));
        self.draw_into(&mut drawing, sill);
        self.state.opening_drawings.push(drawing);
    }

    /// Writes the curves and labels of `drawing` into the model, and sets their ids on it.
    fn draw_into(&mut self, drawing: &mut OpeningDrawing, sill: f64) {
        let Some(first) = drawing.opening() else {
            return;
        };
        let curves = drawing_curves(
            self,
            first,
            drawing.origin,
            drawing.along,
            drawing.width,
            drawing.height,
        );
        let labels = annotations_for(self, drawing, sill);
        let tag = drawing.tag(self.state.unit.millimetres());
        let ids: Vec<u64> = curves.into_iter().map(|curve| self.add(curve)).collect();
        for id in &ids {
            self.set_user_text(&[*id], TAG_KEY, &tag);
        }
        drawing.curves = ids;
        drawing.annotations = labels
            .into_iter()
            .map(|label| self.add_annotation(label))
            .collect();
    }

    /// Takes the curves and labels of drawing `i` out of the model, and draws it again from its
    /// first member as it now is.
    fn redraw_at(&mut self, i: usize) {
        let mut drawing = self.state.opening_drawings[i].clone();
        let sill = drawing
            .opening()
            .and_then(|id| self.opo_object(id))
            .map_or(0.0, |opening| sill_of(self, opening));
        self.remove(&drawing.curves);
        self.remove(&drawing.annotations);
        self.draw_into(&mut drawing, sill);
        self.relink_members(&drawing);
        self.state.opening_drawings[i] = drawing;
    }

    /// Points each member opening's tag and plan record at the drawing's tag label after a redraw
    /// has replaced the labels. Only a redrawn drawing reaches here, so a label someone typed over
    /// keeps its record.
    fn relink_members(&mut self, drawing: &OpeningDrawing) {
        let Some(&label) = drawing.annotations.first() else {
            return;
        };
        let tag = drawing.tag(self.state.unit.millimetres());
        for member in &drawing.members {
            let Some(opening) = self.opo_object(member.opening) else {
                continue;
            };
            // A member that already has a plan label keeps it: that label is its own, not this
            // drawing's, and it must stay the one that follows the opening's size.
            let has_plan = self
                .state
                .objects
                .iter()
                .any(|o| o.id == member.opening && o.user_text.contains_key(PLAN_KEY));
            if has_plan {
                continue;
            }
            let kind = kind_of_type(&opening.opo_type);
            self.set_user_text(&[member.opening], TAG_KEY, &tag);
            self.set_user_text(&[member.opening], PLAN_KEY, &format!("{label}\t{kind}"));
        }
    }

    /// Where a drawing standing at `origin` along `along` may start, to be the last on its row.
    fn row_end(&self, origin: Point, along: [f64; 2]) -> Point {
        let gap = GAP_MM / self.state.unit.millimetres();
        let mut end = 0.0_f64;
        for d in &self.state.opening_drawings {
            if d.members.is_empty() {
                continue;
            }
            let rel = [d.origin[0] - origin[0], d.origin[1] - origin[1]];
            let across = rel[0] * along[1] - rel[1] * along[0];
            if across.abs() > 1e-6 || (d.origin[2] - origin[2]).abs() > 1e-6 {
                continue;
            }
            end = end.max(rel[0] * along[0] + rel[1] * along[1] + d.width);
        }
        let end = end + gap;
        [
            origin[0] + along[0] * end,
            origin[1] + along[1] * end,
            origin[2],
        ]
    }

    /// Checks drawing `i` against its members as they now are. Members of another size or type
    /// leave it: each joins a drawing of its size, or starts one at the end of the row. When none
    /// of its members still matches, it takes the size of its first one.
    fn regroup(&mut self, i: usize) {
        let mut drawing = self.state.opening_drawings[i].clone();
        let mut members = Vec::new();
        for mut member in drawing.members.clone() {
            let Some(opening) = self.opo_object(member.opening) else {
                continue;
            };
            let (width, height) = size_of(self, opening, (member.width, member.height));
            member.width = width;
            member.height = height;
            member.opo_type = opening.opo_type.clone();
            member.kind = kind_of_type(&opening.opo_type).to_owned();
            members.push(member);
        }
        if let Some(first) = members
            .first()
            .filter(|_| !members.iter().any(|m| drawing.takes(m)))
        {
            drawing.kind = first.kind.clone();
            drawing.opo_type = first.opo_type.clone();
            drawing.width = first.width;
            drawing.height = first.height;
        }
        let (stay, leave): (Vec<_>, Vec<_>) = members.into_iter().partition(|m| drawing.takes(m));
        drawing.members = stay;
        self.remove(&drawing.curves);
        self.remove(&drawing.annotations);
        drawing.curves.clear();
        drawing.annotations.clear();
        let origin = drawing.origin;
        let along = drawing.along;
        let style = drawing.style;
        let text_height = drawing.text_height;
        self.state.opening_drawings[i] = drawing.clone();
        if !drawing.members.is_empty() {
            self.redraw_at(i);
        }
        for member in leave {
            let joined = self.state.opening_drawings.iter().position(|d| {
                !d.members.is_empty()
                    && d.opo_type == member.opo_type
                    && same_size(d.width, member.width)
                    && same_size(d.height, member.height)
            });
            match joined {
                Some(j) if j != i => {
                    self.state.opening_drawings[j].members.push(member);
                    self.redraw_at(j);
                }
                _ => {
                    let at = self.row_end(origin, along);
                    self.place_opening_drawing(OpeningDrawing {
                        members: vec![member.clone()],
                        origin: at,
                        along,
                        kind: member.kind.clone(),
                        opo_type: member.opo_type.clone(),
                        width: member.width,
                        height: member.height,
                        style,
                        text_height,
                        curves: Vec::new(),
                        annotations: Vec::new(),
                    });
                }
            }
        }
    }

    /// Redraws the drawings that have a member among `moved`, as their members now are, in the same
    /// change. A drawing whose own curves or labels were among `moved` was edited by hand, and is
    /// left alone.
    pub(crate) fn refresh_opening_drawings(&mut self, moved: &[u64]) {
        let due: Vec<usize> = self
            .state
            .opening_drawings
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                d.members.iter().any(|m| moved.contains(&m.opening))
                    && !d
                        .curves
                        .iter()
                        .chain(&d.annotations)
                        .any(|c| moved.contains(c))
            })
            .map(|(i, _)| i)
            .collect();
        for i in due {
            if i < self.state.opening_drawings.len() {
                self.regroup(i);
            }
        }
        // A drawing left with no members has nothing to show: it goes.
        let empty: Vec<usize> = self
            .state
            .opening_drawings
            .iter()
            .enumerate()
            .filter(|(_, d)| d.members.is_empty())
            .map(|(i, _)| i)
            .collect();
        for i in empty.into_iter().rev() {
            self.state.opening_drawings.remove(i);
        }
    }

    /// Takes the openings among `removed` out of their drawings. A drawing left with none of its
    /// members goes, with its curves and labels; one with others left is drawn again, so its count
    /// is right.
    pub(crate) fn forget_openings(&mut self, removed: &[u64]) {
        let due: Vec<usize> = self
            .state
            .opening_drawings
            .iter()
            .enumerate()
            .filter(|(_, d)| d.members.iter().any(|m| removed.contains(&m.opening)))
            .map(|(i, _)| i)
            .collect();
        for &i in &due {
            self.state.opening_drawings[i]
                .members
                .retain(|m| !removed.contains(&m.opening));
        }
        let mut empty = Vec::new();
        for &i in &due {
            if self.state.opening_drawings[i].members.is_empty() {
                let drawing = self.state.opening_drawings[i].clone();
                self.remove(&drawing.curves);
                self.remove(&drawing.annotations);
                empty.push(i);
            } else {
                self.redraw_at(i);
            }
        }
        for i in empty.into_iter().rev() {
            self.state.opening_drawings.remove(i);
        }
    }

    /// Keeps the plan label of each opening among `moved` in step with its drawing's size. A label
    /// someone typed over (its text is not the tag) is left alone, and so is its opening's tag.
    pub(crate) fn refresh_plan_tags(&mut self, moved: &[u64]) {
        let unit_mm = self.state.unit.millimetres();
        for &id in moved {
            let Some(object) = self.state.objects.iter().find(|o| o.id == id) else {
                continue;
            };
            let Some(record) = object.user_text.get(PLAN_KEY).cloned() else {
                continue;
            };
            let Some((label, _)) = record.split_once('\t') else {
                continue;
            };
            let Ok(label) = label.parse::<u64>() else {
                continue;
            };
            // The kind follows the opening's type, so a changed type changes the plan label too.
            let Shape::Opo(opening) = &object.shape else {
                continue;
            };
            let kind = kind_of_type(&opening.opo_type).to_owned();
            let old = object.user_text.get(TAG_KEY).cloned().unwrap_or_default();
            let new = {
                let Some(drawing) = self
                    .state
                    .opening_drawings
                    .iter()
                    .find(|d| d.members.iter().any(|m| m.opening == id))
                else {
                    continue;
                };
                format!(
                    "{kind} {:.0} x {:.0}",
                    drawing.width * unit_mm,
                    drawing.height * unit_mm
                )
            };
            if new == old {
                continue;
            }
            let Some(label_object) = self.state.objects.iter().find(|o| o.id == label) else {
                continue;
            };
            let Shape::Annotation(Annotation::Text(text)) = &label_object.shape else {
                continue;
            };
            if text.content != old {
                continue;
            }
            let mut text = text.clone();
            text.content = new.clone();
            self.replace_shape(label, Shape::Annotation(Annotation::Text(text)));
            self.set_user_text(&[id], TAG_KEY, &new);
            self.set_user_text(&[id], PLAN_KEY, &format!("{label}\t{kind}"));
        }
    }
}
