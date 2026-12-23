//! A section line: the plan line a section is cut along, kept in the model as an object with what
//! the section keeps: which side it looks to, how deep it sees, its reference text, the view it
//! makes and where its detail is placed on a sheet. The line is an ordinary curve object, so it
//! moves, copies and undoes like one; its record lives in [`crate::State`] and is saved with it.
//!
//! The view is linked by its id, which a saved view keeps with the file, so renaming the view
//! needs no change here and an undo that brings back an older name still finds it.

use crate::Document;
use crate::annotation::{Annotation, Text, TextAlign};
use crate::clipping::PlaneCut;
use crate::marker_sheet::Placement;
use curva_kernel::hidden::DrawnLine;
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

/// One section line: the curve object it is drawn as, and what it keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionLine {
    /// The curve object the line is.
    pub object: u64,
    /// Whether the section looks to the other side of the line.
    pub flip: bool,
    /// How far the section sees from the line, in the model's unit.
    pub depth: f64,
    /// The reference text, such as `A`, that marks the line and its view.
    pub reference: String,
    /// The id of the saved view the line makes, if one has been made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<u64>,
    /// Where the detail is placed on a sheet, if it has been.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
    /// The objects drawn as this line's mark in plan: at each end a circle with the reference and
    /// the sheet number, a divider and an arrow to the side it looks at.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<u64>,
    /// The arrow at each end of the mark, if it has been changed. `None` is the triangle it has
    /// always been, so files without it keep their look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrow: Option<ArrowMark>,
}

/// The shape of the arrow at each end of a section line's mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrowShape {
    /// A filled triangle, as the mark has always had.
    #[default]
    Triangle,
    /// A triangle on a shaft that joins the circle.
    Arrow,
    /// A tab hanging from the circle, with its end cut square.
    Ribbon,
    /// A thin bar that stands off the circle.
    Line,
    /// A filled dot that stands off the circle.
    Circle,
}

/// The arrow at each end of a section line's mark: its shape, its size as a multiple of the
/// circle's radius (1 is today's size), and how far it is moved away from the circle, also as a
/// multiple of the radius (0 is today's place).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArrowMark {
    /// The shape drawn.
    pub shape: ArrowShape,
    /// The size, as a multiple of the circle's radius.
    pub size: f64,
    /// How far the arrow is moved away from the circle, as a multiple of the radius.
    pub offset: f64,
}

impl Default for ArrowMark {
    fn default() -> Self {
        Self {
            shape: ArrowShape::Triangle,
            size: 1.0,
            offset: 0.0,
        }
    }
}

/// The outline of an arrow, in units of the circle's radius `r` from the mark's centre: `u` along
/// the line and `v` towards the side it looks at. The shape stands on the circle's edge at `v` 1
/// and reaches out to `v` 1.9 at its largest; its size scales it about that edge and its offset
/// moves it out. Plan and sheet both draw the mark from this, so they agree.
#[must_use]
pub fn arrow_outline(arrow: ArrowMark, r: f64) -> Vec<(f64, f64)> {
    let base: Vec<(f64, f64)> = match arrow.shape {
        ArrowShape::Triangle => vec![(0.0, 1.9), (-0.45, 1.0), (0.45, 1.0)],
        ArrowShape::Arrow => vec![
            (0.0, 1.9),
            (-0.45, 1.0),
            (-0.18, 1.0),
            (-0.18, 0.4),
            (0.18, 0.4),
            (0.18, 1.0),
            (0.45, 1.0),
        ],
        ArrowShape::Ribbon => vec![
            (0.0, 1.9),
            (-0.45, 1.0),
            (-0.45, 0.6),
            (0.45, 0.6),
            (0.45, 1.0),
        ],
        ArrowShape::Line => vec![(-0.04, 1.0), (0.04, 1.0), (0.04, 1.9), (-0.04, 1.9)],
        ArrowShape::Circle => (0..16)
            .map(|i| {
                let t = std::f64::consts::TAU * f64::from(i) / 16.0;
                (0.45 * t.cos(), 1.45 + 0.45 * t.sin())
            })
            .collect(),
    };
    base.into_iter()
        .map(|(u, v)| {
            let size = arrow.size;
            (u * size * r, ((v - 1.0) * size + 1.0 + arrow.offset) * r)
        })
        .collect()
}

/// The view of a section line with these points, looking to its left (or its right when `flip`):
/// its middle as the target, the side as forward, the line's direction as right and up as the
/// model's up, and the line's length as the distance. `None` for a line with no length.
#[must_use]
pub fn section_frame(points: &[Point], flip: bool) -> Option<(Point, [Point; 3], f64)> {
    // Only the first piece sets the frame: a line of several pieces is cut along that piece.
    let first = *points.first()?;
    let last = *points.get(1)?;
    let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
    let length = (dx * dx + dy * dy).sqrt();
    if length <= 0.0 {
        return None;
    }
    let sign = if flip { -1.0 } else { 1.0 };
    let forward = [sign * -dy / length, sign * dx / length, 0.0];
    // Forward crossed with up, so the view's right runs along the line.
    let right = [forward[1], -forward[0], 0.0];
    let up = [0.0, 0.0, 1.0];
    let target = [
        (first[0] + last[0]) / 2.0,
        (first[1] + last[1]) / 2.0,
        first[2],
    ];
    Some((target, [forward, right, up], length))
}

/// Why a section line cannot be drawn: a piece runs back over an earlier one across the view.
pub const RUNS_BACK: &str = "A section line cannot run back over an earlier piece across its view: each piece must go on along the view's width.";

/// Below this, two positions along the view's width are the same.
const SPAN_EPSILON: f64 = 1e-9;

/// One piece of a section line that the view sees: where it starts, which way it looks, and its
/// span along the view's right axis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    start: Point,
    forward: Point,
    from: f64,
    to: f64,
}

/// The pieces of a section line that the view sees. A piece that runs in the viewing direction
/// (no span along the right axis) cuts nothing to see and is left out. Err when a piece runs back
/// over an earlier one along the right axis. The view's axes are those of the first piece.
fn section_pieces(points: &[Point], flip: bool) -> Result<Vec<Piece>, &'static str> {
    let Some(first) = points.first().copied() else {
        return Ok(Vec::new());
    };
    let Some((_, [_, right, _], _)) = section_frame(points, flip) else {
        return Ok(Vec::new());
    };
    let across = |p: Point| (p[0] - first[0]) * right[0] + (p[1] - first[1]) * right[1];
    let sign = if flip { -1.0 } else { 1.0 };
    let mut pieces: Vec<Piece> = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = (dx * dx + dy * dy).sqrt();
        if length <= 0.0 {
            continue;
        }
        let (ca, cb) = (across(a), across(b));
        let (from, to) = (ca.min(cb), ca.max(cb));
        if to - from <= SPAN_EPSILON {
            continue;
        }
        if pieces
            .iter()
            .any(|p| from < p.to - SPAN_EPSILON && p.from < to - SPAN_EPSILON)
        {
            return Err(RUNS_BACK);
        }
        pieces.push(Piece {
            start: a,
            forward: [sign * -dy / length, sign * dx / length, 0.0],
            from,
            to,
        });
    }
    Ok(pieces)
}

/// Whether a section line through `points` cannot be drawn: a piece runs back over an earlier one
/// across the view (`RUNS_BACK`). A command checks this before it makes the line.
#[must_use]
pub fn runs_back(points: &[Point]) -> bool {
    section_pieces(points, false).is_err()
}

/// The reference for the `n`th section, counting from zero: A to Z, then AA, AB, and so on.
#[must_use]
pub fn reference_name(mut n: usize) -> String {
    let mut letters = Vec::new();
    loop {
        letters.push(b'A' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    letters.reverse();
    String::from_utf8(letters).unwrap_or_default()
}

impl Document {
    /// The section line that `object` is, if it is one and still in the model.
    #[must_use]
    pub fn section_line(&self, object: u64) -> Option<&SectionLine> {
        self.state
            .section_lines
            .iter()
            .find(|line| line.object == object && self.state.objects.iter().any(|o| o.id == object))
    }

    /// The name of the saved view a section line makes, looked up by its id.
    #[must_use]
    pub fn section_view_name(&self, line: &SectionLine) -> Option<&str> {
        let id = line.view?;
        self.view_by_id(id).map(|view| view.name.as_str())
    }

    /// Adds a section line through `points`, with its depth and reference, as a curve object.
    /// Returns the object's id, or None when the points do not make a curve.
    pub fn add_section_line(
        &mut self,
        points: Vec<Point>,
        depth: f64,
        reference: &str,
    ) -> Option<u64> {
        // Refused, with `RUNS_BACK`, when a piece runs back over an earlier one across the view.
        section_pieces(&points, false).ok()?;
        let curve = Curve::polyline(points, false).ok()?;
        let object = self.add(curve);
        // The line between the mark's ends is drawn dash-dot, as a section line is.
        self.set_linetype(&[object], crate::Linetype::DashDot);
        self.state.section_lines.push(SectionLine {
            object,
            flip: false,
            depth,
            reference: reference.to_owned(),
            view: None,
            placement: None,
            marks: Vec::new(),
            arrow: None,
        });
        self.make_section_view(object);
        self.draw_section_mark(object);
        Some(object)
    }

    /// Makes the saved view of a section line, named "Section" and its reference, looking along
    /// its side from its middle. A view already called so is left as it is.
    pub(crate) fn make_section_view(&mut self, object: u64) {
        let Some(points) = self.section_points(object) else {
            return;
        };
        let Some(line) = self.section_line(object).cloned() else {
            return;
        };
        let name = format!("Section {}", line.reference);
        if self.saved_view(&name).is_some() {
            return;
        }
        let Some((target, axes, distance)) = section_frame(&points, line.flip) else {
            return;
        };
        let view = serde_json::json!({
            "name": name,
            "kind": "Section",
            "target": target,
            "yaw": 0.0,
            "pitch": 0.0,
            "distance": distance,
            "axes": axes,
            "parallel": true,
            "locked": false,
        });
        let Ok(view) = serde_json::from_value(view) else {
            return;
        };
        self.save_view(view);
        let id = self.saved_view(&name).map(|saved| saved.id);
        if let Some(line) = self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        {
            line.view = id;
        }
    }

    /// Moves every section line's view to where its line is now and to its side, so the view
    /// follows the line as it is moved, turned or flipped.
    pub(crate) fn follow_section_views(&mut self) {
        let linked: Vec<(u64, bool, u64)> = self
            .state
            .section_lines
            .iter()
            .filter_map(|line| Some((line.object, line.flip, line.view?)))
            .collect();
        for (object, flip, view) in linked {
            let Some(points) = self.section_points(object) else {
                continue;
            };
            let Some((target, axes, distance)) = section_frame(&points, flip) else {
                continue;
            };
            if let Some(saved) = self.views.iter_mut().find(|saved| saved.id == view) {
                saved.target = target;
                saved.axes = Some(axes);
                saved.distance = distance;
            }
        }
        self.redraw_section_marks();
    }

    /// The cut of a section view: a front plane on its line, keeping the side it looks to, and a
    /// far plane at its depth. It is worked out from the line each time it is read, so it follows
    /// the line's place, side and depth; the model holds no plane object for it.
    #[must_use]
    pub(crate) fn section_cut(&self, view: u64) -> Vec<crate::clipping::PlaneCut> {
        use crate::clipping::{PlaneCut, SectionFill};
        let Some(line) = self
            .state
            .section_lines
            .iter()
            .find(|l| l.view == Some(view))
        else {
            return Vec::new();
        };
        let Some(points) = self.section_points(line.object) else {
            return Vec::new();
        };
        let (Some(front), Some((_, axes, _))) =
            (points.first().copied(), section_frame(&points, line.flip))
        else {
            return Vec::new();
        };
        let forward = axes[0];
        let far = [
            front[0] + forward[0] * line.depth,
            front[1] + forward[1] * line.depth,
            front[2],
        ];
        vec![
            PlaneCut {
                frame: 0,
                origin: front,
                keep: forward,
                section: SectionFill::default(),
            },
            PlaneCut {
                frame: 0,
                origin: far,
                keep: forward.map(|v| -v),
                section: SectionFill::default(),
            },
        ]
    }

    /// The cut of each region of a section view. A line with one piece has exactly its one cut
    /// (`section_cut`). With more pieces, each piece that sees something is one region: the cut
    /// beyond that piece, between its two ends along the view's right axis, and up to the far
    /// plane. The drawing is what each region shows, all in the view's frame. Err when a piece runs
    /// back over an earlier one (`RUNS_BACK`).
    ///
    /// Not confirmed (VisualARQ notes, `docs/commands/visualarq-tests/behaviour/37-section-line-styles.md`):
    /// the view is square to the first piece, and the depth is measured from the first piece.
    pub(crate) fn section_regions(&self, view: u64) -> Result<Vec<Vec<PlaneCut>>, &'static str> {
        let Some(line) = self
            .state
            .section_lines
            .iter()
            .find(|l| l.view == Some(view))
        else {
            return Ok(Vec::new());
        };
        let Some(points) = self.section_points(line.object) else {
            return Ok(Vec::new());
        };
        if points.len() <= 2 {
            return Ok(vec![self.section_cut(view)]);
        }
        let pieces = section_pieces(&points, line.flip)?;
        let Some((_, [forward, right, _], _)) = section_frame(&points, line.flip) else {
            return Ok(Vec::new());
        };
        let front = points[0];
        let at = |t: f64, along: Point| -> Point {
            [
                front[0] + along[0] * t,
                front[1] + along[1] * t,
                front[2] + along[2] * t,
            ]
        };
        let far = at(line.depth, forward);
        let flat = |keep: Point, origin: Point| PlaneCut {
            frame: 0,
            origin,
            keep,
            section: crate::clipping::SectionFill::default(),
        };
        let back = |v: Point| [-v[0], -v[1], -v[2]];
        Ok(pieces
            .iter()
            .map(|piece| {
                vec![
                    flat(piece.forward, piece.start),
                    flat(right, at(piece.from, right)),
                    flat(back(right), at(piece.to, right)),
                    flat(back(forward), far),
                ]
            })
            .collect())
    }

    /// The positions along the view's right axis where two regions of a section view meet: where
    /// one piece's end meets another piece's start or end. Empty for a line with one region.
    #[must_use]
    pub(crate) fn section_joints(&self, view: u64) -> Vec<f64> {
        let Some(line) = self
            .state
            .section_lines
            .iter()
            .find(|l| l.view == Some(view))
        else {
            return Vec::new();
        };
        let Some(points) = self.section_points(line.object) else {
            return Vec::new();
        };
        let Ok(pieces) = section_pieces(&points, line.flip) else {
            return Vec::new();
        };
        let mut joints: Vec<f64> = Vec::new();
        for p in &pieces {
            for q in &pieces {
                for (end, start) in [(p.to, q.from), (p.from, q.to)] {
                    if (end - start).abs() < SPAN_EPSILON {
                        joints.push(end);
                    }
                }
            }
        }
        joints
    }

    /// The lines of a section view's drawing without those that lie in a joint between two of its
    /// regions: a wall crossing a jog has no line at the jog. For a parallel `look`, a point's
    /// horizontal position is its position along `look.right`, less the eye's. The joints are along
    /// the section's right axis from its first point. Other lines stay as they are.
    #[must_use]
    pub fn section_joint_lines(
        &self,
        view: u64,
        look: &curva_kernel::hidden::View,
        lines: Vec<DrawnLine>,
    ) -> Vec<DrawnLine> {
        let joints = self.section_joints(view);
        if joints.is_empty() {
            return lines;
        }
        let Some(points) = self
            .state
            .section_lines
            .iter()
            .find(|l| l.view == Some(view))
            .and_then(|l| self.section_points(l.object))
        else {
            return lines;
        };
        let front = points[0];
        let offset = (front[0] - look.eye[0]) * look.right[0]
            + (front[1] - look.eye[1]) * look.right[1]
            + (front[2] - look.eye[2]) * look.right[2];
        let joints_in_view: Vec<f64> = joints.iter().map(|j| j + offset).collect();
        lines
            .into_iter()
            .filter(|line| {
                let Ok(on) = line.curve.control_points() else {
                    return true;
                };
                let in_joint = !on.is_empty()
                    && on.iter().all(|p| {
                        joints_in_view
                            .iter()
                            .any(|j| (p[0] - j).abs() < SPAN_EPSILON)
                    });
                !in_joint
            })
            .collect()
    }

    /// The regions of the section a detail shows, each with the clipping planes that cut the
    /// detail, when the section has more than one region. `None` for a detail that shows no
    /// section, or a section with one region, which is drawn as it always was. Also the view.
    #[must_use]
    pub fn detail_section_regions(&self, frame: u64) -> Option<(u64, Vec<Vec<PlaneCut>>)> {
        let view = *self.state.detail_views.get(&frame)?;
        let regions = self.section_regions(view).ok()?;
        if regions.len() < 2 {
            return None;
        }
        let base: Vec<PlaneCut> = self
            .state
            .clipping_planes
            .iter()
            .filter(|c| {
                c.views.contains(&crate::clipping::ClipView::Detail(frame))
                    || c.views.contains(&crate::clipping::ClipView::View(view))
            })
            .filter_map(|c| self.cut_of(c))
            .collect();
        Some((
            view,
            regions
                .into_iter()
                .map(|region| base.iter().copied().chain(region).collect())
                .collect(),
        ))
    }

    /// The points of the curve a section line is drawn as, if it still exists.
    fn section_points(&self, object: u64) -> Option<Vec<Point>> {
        match &self.state.objects.iter().find(|o| o.id == object)?.shape {
            crate::Shape::Curve(curve) => curve.control_points().ok(),
            _ => None,
        }
    }

    /// The first reference no section line has yet: A, B, … Z, then AA, AB, and so on. Two
    /// sections called the same would be wrong on a drawing.
    #[must_use]
    pub fn next_section_reference(&self) -> String {
        (0usize..)
            .map(reference_name)
            .find(|name| {
                !self
                    .state
                    .section_lines
                    .iter()
                    .any(|line| line.reference.eq_ignore_ascii_case(name))
            })
            .unwrap_or_default()
    }

    /// Turns the side a section line looks to. Returns false when `object` is no section line.
    pub fn flip_section_line(&mut self, object: u64) -> bool {
        let flipped = match self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        {
            Some(line) => {
                line.flip = !line.flip;
                true
            }
            None => false,
        };
        self.follow_section_views();
        flipped
    }

    /// Sets the depth of a section line, in model units. Returns false when `object` is no section
    /// line or the depth is not above zero.
    pub fn set_section_line_depth(&mut self, object: u64, depth: f64) -> bool {
        if depth <= 0.0 {
            return false;
        }
        match self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        {
            Some(line) => {
                line.depth = depth;
                true
            }
            None => false,
        }
    }

    /// Sets the reference of a section line. Returns false when `object` is no section line, the
    /// reference is empty, or another section line already has it.
    pub fn set_section_line_reference(&mut self, object: u64, reference: &str) -> bool {
        let reference = reference.trim();
        if reference.is_empty()
            || self
                .state
                .section_lines
                .iter()
                .any(|line| line.object != object && line.reference.eq_ignore_ascii_case(reference))
        {
            return false;
        }
        let Some(index) = self
            .state
            .section_lines
            .iter()
            .position(|line| line.object == object)
        else {
            return false;
        };
        self.state.section_lines[index].reference = reference.to_owned();
        // The view is named for the reference, and the sheet markers show that name, so it follows.
        if let Some(view) = self.state.section_lines[index].view {
            self.rename_view_by_id(view, &format!("Section {reference}"));
        }
        self.draw_section_mark(object);
        true
    }

    /// Sets how far a section line sees, in the model's unit. The caller records the undo step.
    /// False when `object` is no section line.
    pub fn set_section_depth(&mut self, object: u64, depth: f64) -> bool {
        match self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        {
            Some(line) => {
                line.depth = depth;
                true
            }
            None => false,
        }
    }

    /// Gives each copy of a section line its own record, with the same side, depth and reference
    /// but no view and no placement, so the copy makes its own view. `pairs` are (from, to).
    pub(crate) fn copy_section_lines(&mut self, pairs: &[(u64, u64)]) {
        let copies: Vec<SectionLine> = pairs
            .iter()
            .filter_map(|&(from, to)| {
                let line = self.state.section_lines.iter().find(|l| l.object == from)?;
                Some(SectionLine {
                    object: to,
                    flip: line.flip,
                    depth: line.depth,
                    reference: line.reference.clone(),
                    view: None,
                    placement: None,
                    marks: Vec::new(),
                    arrow: line.arrow,
                })
            })
            .collect();
        let copied: Vec<u64> = copies.iter().map(|line| line.object).collect();
        self.state.section_lines.extend(copies);
        for object in copied {
            self.draw_section_mark(object);
        }
    }

    /// Drops the records of the objects being removed, and the marks drawn for them. Undo brings
    /// them back with the state.
    pub(crate) fn forget_section_lines(&mut self, ids: &[u64]) {
        let marks: Vec<u64> = self
            .state
            .section_lines
            .iter()
            .filter(|line| ids.contains(&line.object))
            .flat_map(|line| line.marks.iter().copied())
            .collect();
        self.state.objects.retain(|o| !marks.contains(&o.id));
        self.state
            .section_lines
            .retain(|line| !ids.contains(&line.object));
    }

    /// The text height of the labels in the current style, in the model's unit. The mark lives in
    /// the model, so this is always the model's rule, whichever space is open.
    fn mark_text_height(&self) -> f64 {
        let style = self.annotation_style(self.current_annotation_style());
        style.height_in(self.state().unit)
    }

    /// Draws the mark of section line `object` in plan again, from the line as it now is. The old
    /// mark is taken out first. A line with no length, or no longer a curve, has no mark.
    pub(crate) fn draw_section_mark(&mut self, object: u64) {
        let Some(index) = self
            .state
            .section_lines
            .iter()
            .position(|line| line.object == object)
        else {
            return;
        };
        let old = std::mem::take(&mut self.state.section_lines[index].marks);
        self.state.objects.retain(|o| !old.contains(&o.id));
        let line = self.state.section_lines[index].clone();
        let Some(points) = self.section_points(object) else {
            return;
        };
        let Some((_, [forward, _, _], _)) = section_frame(&points, line.flip) else {
            return;
        };
        let (a, b) = (points[0], points[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = (dx * dx + dy * dy).sqrt();
        let d = [dx / length, dy / length, 0.0];
        // The mark is in proportion to the text: the circle is 10/3.5 of the label height.
        let h = self.mark_text_height();
        // The mark belongs to the model, not to whichever sheet is open when it is redrawn.
        let space = self.space.take();
        let r = h * 10.0 / 3.5 / 2.0;
        let sheet = line
            .view
            .and_then(|view| self.mark_sheet_text(view, line.placement));
        let style = self.current_annotation_style();
        // A line's own arrow, else the style of section lines, else the default.
        let arrow = line
            .arrow
            .or(self.state.section_line_arrow)
            .unwrap_or_default();
        let mut ids = Vec::new();
        for (end, sign) in [(a, -1.0), (b, 1.0)] {
            let outward = [d[0] * sign, d[1] * sign, 0.0];
            let centre = [end[0] + outward[0] * r, end[1] + outward[1] * r, end[2]];
            ids.extend(self.end_mark(
                centre,
                d,
                forward,
                r,
                h,
                style,
                &line.reference,
                sheet.as_deref(),
                arrow,
            ));
        }
        self.space = space;
        self.state.section_lines[index].marks = ids;
    }

    /// One end's mark: its circle, its divider, its arrow to the side it looks at, and its
    /// reference above the divider and its sheet number below. Returns the objects made.
    #[allow(clippy::too_many_arguments)]
    fn end_mark(
        &mut self,
        centre: Point,
        d: Point,
        forward: Point,
        r: f64,
        h: f64,
        style: u64,
        reference: &str,
        sheet: Option<&str>,
        arrow: ArrowMark,
    ) -> Vec<u64> {
        // A point `u` along the line and `v` towards the side the section looks at, from the centre.
        let at = |u: f64, v: f64| -> Point {
            [
                centre[0] + d[0] * u + forward[0] * v,
                centre[1] + d[1] * u + forward[1] * v,
                centre[2],
            ]
        };
        let mut ids = Vec::new();
        let circle: Vec<Point> = (0..24)
            .map(|i| {
                let t = std::f64::consts::TAU * f64::from(i) / 24.0;
                at(r * t.cos(), r * t.sin())
            })
            .collect();
        ids.extend(Curve::polyline(circle, true).ok().map(|c| self.add(c)));
        let divider = vec![at(-r, 0.0), at(r, 0.0)];
        ids.extend(Curve::polyline(divider, false).ok().map(|c| self.add(c)));
        let outline_points: Vec<Point> = arrow_outline(arrow, r)
            .into_iter()
            .map(|(u, v)| at(u, v))
            .collect();
        if let Ok(outline) = Curve::polyline(outline_points, true) {
            // Filled solid, as the sheet's arrow is.
            let solid = crate::annotation::Hatch {
                loops: vec![outline],
                pattern: "Solid".to_owned(),
                scale: 1.0,
                rotation: 0.0,
                base: centre,
                x: d,
                y: forward,
            };
            ids.push(self.add_annotation(Annotation::Hatch(solid)));
        }
        let label = |content: &str, v: f64| {
            Annotation::Text(Text {
                content: content.to_owned(),
                origin: at(0.0, v - h / 2.0),
                x: d,
                y: forward,
                height: h,
                font: None,
                align: TextAlign::Centre,
                style,
            })
        };
        ids.push(self.add_annotation(label(reference, r * 0.5)));
        if let Some(number) = sheet {
            ids.push(self.add_annotation(label(number, -r * 0.5)));
        }
        ids
    }

    /// Draws every section line's mark again, so each follows its line, side, reference and sheet.
    pub(crate) fn redraw_section_marks(&mut self) {
        let objects: Vec<u64> = self.state.section_lines.iter().map(|l| l.object).collect();
        for object in objects {
            self.draw_section_mark(object);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SectionLine;
    use crate::views::SavedView;
    use crate::{Document, State};

    fn line_doc() -> (Document, u64) {
        let mut doc = Document::default();
        let object = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], 3000.0, "A")
            .expect("a section line");
        (doc, object)
    }

    fn view(name: &str) -> SavedView {
        SavedView {
            id: 0,
            name: name.to_owned(),
            kind: "Plan".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 1000.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: None,
            look: None,
            display: None,
        }
    }

    /// Makes the line's view: saves it, and links the line to its id.
    fn link(doc: &mut Document, object: u64, name: &str) -> u64 {
        doc.save_view(view(name));
        let id = doc.saved_view(name).expect("the view").id;
        let line = doc
            .state
            .section_lines
            .iter_mut()
            .find(|l| l.object == object)
            .expect("the line");
        line.view = Some(id);
        id
    }

    #[test]
    fn a_section_line_keeps_its_side_depth_and_reference_through_a_save() {
        let (doc, object) = line_doc();
        let json = serde_json::to_string(doc.state()).expect("saved");
        let back: State = serde_json::from_str(&json).expect("opened");
        assert_eq!(back.section_lines.len(), 1);
        let line: &SectionLine = &back.section_lines[0];
        assert_eq!(line.object, object);
        assert!(!line.flip);
        assert_eq!(line.depth, 3000.0);
        assert_eq!(line.reference, "A");
        // A line makes its view when it is drawn, so the view survives a save; it is not yet on a
        // sheet, so it has no placement.
        assert!(line.view.is_some() && line.placement.is_none());
    }

    #[test]
    fn flip_turns_the_side_and_undo_takes_it_back() {
        let (mut doc, object) = line_doc();
        let before = doc.state().clone();
        assert!(doc.flip_section_line(object));
        doc.record_change(before);
        assert!(doc.section_line(object).expect("the line").flip);
        assert!(doc.undo());
        assert!(!doc.section_line(object).expect("the line").flip);
    }

    #[test]
    fn a_section_line_makes_a_view_that_follows_it_when_moved() {
        let mut doc = Document::default();
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        let object = doc.add_section_line(points, 3.0, "A").expect("a line");
        let view = doc.saved_view("Section A").expect("a view").clone();
        assert_eq!(doc.section_line(object).unwrap().view, Some(view.id));
        assert_eq!(view.target, [5.0, 0.0, 0.0]);
        doc.translate(&[object], [0.0, 4.0, 0.0]);
        let moved = doc.saved_view("Section A").expect("the view");
        assert_eq!(moved.target, [5.0, 4.0, 0.0]);
    }

    #[test]
    fn changing_the_reference_renames_the_view_it_made() {
        let mut doc = Document::default();
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        let object = doc.add_section_line(points, 3.0, "A").expect("a line");
        assert!(doc.set_section_line_reference(object, "Entrance"));
        assert!(
            doc.saved_view("Section A").is_none(),
            "the old name is still there"
        );
        let view = doc
            .saved_view("Section Entrance")
            .expect("the view was not renamed");
        assert_eq!(doc.section_line(object).unwrap().view, Some(view.id));
    }

    /// The number of text objects that read `content`.
    fn texts(doc: &Document, content: &str) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| {
                matches!(
                    &o.shape,
                    crate::Shape::Annotation(crate::annotation::Annotation::Text(t))
                        if t.content == content
                )
            })
            .count()
    }

    #[test]
    fn a_section_line_has_its_reference_at_each_end_and_a_rename_moves_it() {
        let mut doc = Document::default();
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        let object = doc.add_section_line(points, 3.0, "A").expect("a line");
        assert!(
            !doc.section_line(object).unwrap().marks.is_empty(),
            "no mark"
        );
        assert_eq!(texts(&doc, "A"), 2, "one reference per end");
        assert!(doc.set_section_line_reference(object, "Entrance"));
        assert_eq!(texts(&doc, "A"), 0);
        assert_eq!(texts(&doc, "Entrance"), 2);
    }

    #[test]
    fn a_mark_shows_its_sheet_number_only_while_its_view_is_on_the_sheet() {
        let (mut doc, object) = line_doc();
        let view = doc
            .section_line(object)
            .unwrap()
            .view
            .expect("the line's view");
        let sheet = doc.add_layout_sized(
            "A-101".to_owned(),
            [420.0, 297.0],
            crate::layouts::PaperUnit::Millimetres,
        );
        assert_eq!(texts(&doc, "1 / A-101"), 0, "no sheet yet");
        let frame = doc
            .place_view_in_free_space(view, sheet, None, None)
            .expect("the view fits")
            .frame;
        assert_eq!(
            texts(&doc, "1 / A-101"),
            2,
            "the number at each end while on the sheet"
        );
        // Taking the view off its sheet by deleting its detail frame: the number goes.
        doc.remove(&[frame]);
        assert_eq!(
            texts(&doc, "1 / A-101"),
            0,
            "off the sheet, the number goes"
        );
        // Placed again, then its sheet deleted: the number goes with the sheet.
        doc.place_view_in_free_space(view, sheet, None, None)
            .expect("the view fits");
        assert_eq!(texts(&doc, "1 / A-101"), 2);
        doc.delete_layout(sheet);
        assert_eq!(
            texts(&doc, "1 / A-101"),
            0,
            "a deleted sheet takes its number with it"
        );
    }

    /// A section line with two jogs' worth of pieces: across the view from x 0 to 4000, then on
    /// to x 6000 and 1000 towards the view's far side. Its view is returned with it.
    fn jog_doc() -> (Document, u64) {
        let mut doc = Document::default();
        let object = doc
            .add_section_line(
                vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [6000.0, 1000.0, 0.0]],
                3000.0,
                "A",
            )
            .expect("a jogged section line");
        let view = doc
            .section_line(object)
            .unwrap()
            .view
            .expect("the line's view");
        (doc, view)
    }

    /// Whether a point is shown: some region keeps all of its cuts.
    fn shown(doc: &Document, view: u64, p: [f64; 3]) -> bool {
        doc.section_regions(view)
            .expect("regions")
            .iter()
            .any(|cuts| cuts.iter().all(|c| !c.cuts(p)))
    }

    #[test]
    fn a_line_with_one_piece_has_exactly_its_one_cut() {
        let (doc, object) = line_doc();
        let view = doc
            .section_line(object)
            .unwrap()
            .view
            .expect("the line's view");
        assert_eq!(
            doc.section_regions(view).expect("regions"),
            vec![doc.section_cut(view)]
        );
    }

    #[test]
    fn a_jog_shows_each_piece_only_in_its_own_strip() {
        let (doc, view) = jog_doc();
        assert_eq!(doc.section_regions(view).expect("regions").len(), 2);
        assert!(
            shown(&doc, view, [2000.0, 1500.0, 0.0]),
            "behind the first piece, in its strip"
        );
        assert!(
            !shown(&doc, view, [2000.0, -500.0, 0.0]),
            "in front of the first piece"
        );
        assert!(
            shown(&doc, view, [5000.0, 1500.0, 0.0]),
            "behind the second piece, in its strip"
        );
        assert!(
            !shown(&doc, view, [5000.0, -2000.0, 0.0]),
            "in front of the second piece"
        );
        assert!(
            !shown(&doc, view, [5000.0, 200.0, 0.0]),
            "in front of the second piece, behind the first but outside its strip"
        );
    }

    #[test]
    fn a_wall_crossing_a_jog_has_no_line_at_the_jog() {
        let (doc, view) = jog_doc();
        // A line at the jog (x 4000) and one away from it (x 2000), as the regions draw them.
        let lines = vec![drawn_line_at(4000.0), drawn_line_at(2000.0)];
        let kept = doc.section_joint_lines(view, &parallel_look(), lines);
        assert_eq!(kept.len(), 1, "the line at the jog is left out");
        let x = kept[0].curve.control_points().expect("points")[0][0];
        assert!(
            (x - 2000.0).abs() < 1e-9,
            "the line away from the jog stays"
        );
    }

    #[test]
    fn a_line_with_one_piece_has_no_joint_so_nothing_is_left_out() {
        let (doc, object) = line_doc();
        let view = doc
            .section_line(object)
            .unwrap()
            .view
            .expect("the line's view");
        let lines = vec![drawn_line_at(1000.0), drawn_line_at(4000.0)];
        let kept = doc.section_joint_lines(view, &parallel_look(), lines);
        assert_eq!(kept.len(), 2, "no joint, so nothing is left out");
    }

    /// The view the jog tests draw from: parallel, looking along +y, with x across.
    fn parallel_look() -> curva_kernel::hidden::View {
        curva_kernel::hidden::View {
            eye: [0.0, -10000.0, 0.0],
            forward: [0.0, 1.0, 0.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
            parallel: true,
        }
    }

    /// A drawn line standing up at position `x` across the view.
    fn drawn_line_at(x: f64) -> curva_kernel::hidden::DrawnLine {
        curva_kernel::hidden::DrawnLine {
            curve: curva_kernel::Curve::polyline(vec![[x, -1000.0, 0.0], [x, 1000.0, 0.0]], false)
                .expect("a line"),
            visible: true,
            kind: curva_kernel::hidden::LineKind::Curve,
            source: 0,
        }
    }

    #[test]
    fn a_detail_of_a_jogged_section_has_a_region_per_piece() {
        let mut doc = Document::default();
        let object = doc
            .add_section_line(
                vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [6000.0, 1000.0, 0.0]],
                3000.0,
                "A",
            )
            .expect("a jogged section line");
        let view = doc
            .section_line(object)
            .unwrap()
            .view
            .expect("the line's view");
        let sheet = doc.add_layout_sized(
            "A-101".to_owned(),
            [420.0, 297.0],
            crate::layouts::PaperUnit::Millimetres,
        );
        let frame = doc
            .place_view_in_free_space(view, sheet, None, None)
            .expect("the view fits")
            .frame;
        let (shown, regions) = doc.detail_section_regions(frame).expect("two regions");
        assert_eq!(shown, view);
        assert_eq!(regions.len(), 2);
    }

    #[test]
    fn a_detail_of_a_one_piece_section_has_no_regions_to_draw_apart() {
        let (mut doc, object) = line_doc();
        let view = doc
            .section_line(object)
            .unwrap()
            .view
            .expect("the line's view");
        let sheet = doc.add_layout_sized(
            "A-101".to_owned(),
            [420.0, 297.0],
            crate::layouts::PaperUnit::Millimetres,
        );
        let frame = doc
            .place_view_in_free_space(view, sheet, None, None)
            .expect("the view fits")
            .frame;
        assert!(doc.detail_section_regions(frame).is_none());
    }

    #[test]
    fn a_piece_that_runs_back_over_an_earlier_one_is_refused() {
        let points = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]];
        assert_eq!(super::section_pieces(&points, false), Err(super::RUNS_BACK));
        let mut doc = Document::default();
        assert!(doc.add_section_line(points, 3000.0, "A").is_none());
    }

    /// The heights of the reference labels, one per end.
    fn reference_heights(doc: &Document, reference: &str) -> Vec<f64> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                crate::Shape::Annotation(crate::annotation::Annotation::Text(t))
                    if t.content == reference =>
                {
                    Some(t.height)
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_mark_drawn_on_a_sheet_is_the_same_size_as_one_in_the_model() {
        let (mut doc, object) = line_doc();
        let in_model = reference_heights(&doc, "A");
        assert_eq!(in_model.len(), 2);
        let sheet = doc.add_layout_sized(
            "A-101".to_owned(),
            [420.0, 297.0],
            crate::layouts::PaperUnit::Millimetres,
        );
        doc.set_space(Some(sheet));
        // Moving the line (by nothing) redraws its mark, now with a sheet open.
        doc.translate(&[object], [0.0, 0.0, 0.0]);
        let on_sheet = reference_heights(&doc, "A");
        assert_eq!(on_sheet.len(), 2);
        assert_eq!(on_sheet, in_model, "the mark keeps the model's size");
    }

    #[test]
    fn flipping_the_line_turns_its_view_to_the_other_side() {
        let mut doc = Document::default();
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        let object = doc.add_section_line(points, 3.0, "A").expect("a line");
        let before = doc
            .saved_view("Section A")
            .expect("a view")
            .axes
            .expect("axes")[0];
        doc.flip_section_line(object);
        let after = doc
            .saved_view("Section A")
            .expect("a view")
            .axes
            .expect("axes")[0];
        assert_eq!(after, [-before[0], -before[1], -before[2]]);
    }

    #[test]
    fn a_section_view_cuts_behind_its_line_and_beyond_its_depth() {
        use crate::clipping::ClipView;
        let mut doc = Document::default();
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        let object = doc.add_section_line(points, 3.0, "A").expect("a line");
        let view = doc
            .section_line(object)
            .and_then(|l| l.view)
            .expect("a view");
        let cuts = doc.planes_cutting(ClipView::View(view));
        assert_eq!(cuts.len(), 2);
        // In front of the line and within the depth: kept.
        assert!(!cuts.iter().any(|c| c.cuts([5.0, 1.0, 0.0])));
        // Behind the line: cut.
        assert!(cuts.iter().any(|c| c.cuts([5.0, -1.0, 0.0])));
        // Beyond the depth: cut.
        assert!(cuts.iter().any(|c| c.cuts([5.0, 5.0, 0.0])));
    }

    #[test]
    fn a_pane_that_takes_a_section_view_cuts_as_the_section_does() {
        use crate::clipping::ClipView;
        let mut doc = Document::default();
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        let object = doc.add_section_line(points, 3.0, "A").expect("a line");
        let view = doc
            .section_line(object)
            .and_then(|l| l.view)
            .expect("a view");
        assert!(doc.planes_cutting(ClipView::Viewport(1)).is_empty());
        doc.pane_takes_view_cut(view, 1);
        let cuts = doc.planes_cutting(ClipView::Viewport(1));
        assert_eq!(cuts.len(), 2);
        assert!(cuts.iter().any(|c| c.cuts([5.0, -1.0, 0.0])));
    }

    #[test]
    fn a_line_with_no_length_makes_no_frame() {
        assert!(super::section_frame(&[[1.0, 1.0, 0.0], [1.0, 1.0, 0.0]], false).is_none());
    }

    #[test]
    fn references_run_a_to_z_then_on_and_skip_those_in_use() {
        assert_eq!(super::reference_name(0), "A");
        assert_eq!(super::reference_name(25), "Z");
        assert_eq!(super::reference_name(26), "AA");
        assert_eq!(super::reference_name(27), "AB");
        // The line_doc's line takes A, so the next is B.
        let (doc, _) = line_doc();
        assert_eq!(doc.next_section_reference(), "B");
    }

    #[test]
    fn flip_of_an_object_that_is_no_section_line_changes_nothing() {
        let (mut doc, _) = line_doc();
        assert!(!doc.flip_section_line(999_999));
    }

    #[test]
    fn a_renamed_view_is_still_found_after_undo_brings_back_its_old_name() {
        // The line makes its own view, "Section A".
        let (mut doc, object) = line_doc();
        let id = doc
            .section_line(object)
            .expect("the line")
            .view
            .expect("its view");
        // An earlier step, taken before the rename.
        let before = doc.state().clone();
        assert!(doc.flip_section_line(object));
        doc.record_change(before);
        // The view is renamed; views are outside undo, so it keeps the new name.
        assert!(doc.rename_view("Section A", "A-view"));
        // Undo brings back the line's state from before the flip.
        assert!(doc.undo());
        let line = doc.section_line(object).expect("the line");
        assert!(!line.flip);
        assert_eq!(line.view, Some(id));
        assert_eq!(doc.section_view_name(line), Some("A-view"));
    }

    #[test]
    fn a_view_cannot_be_renamed_to_another_views_name() {
        let (mut doc, object) = line_doc();
        link(&mut doc, object, "A-view");
        doc.save_view(view("Taken"));
        assert!(!doc.rename_view("A-view", "Taken"));
        let line = doc.section_line(object).expect("the line");
        assert_eq!(doc.section_view_name(line), Some("A-view"));
    }

    #[test]
    fn deleting_a_line_drops_its_record_and_undo_brings_it_back() {
        let (mut doc, object) = line_doc();
        let before = doc.state().clone();
        doc.remove(&[object]);
        doc.record_change(before);
        assert!(doc.section_line(object).is_none());
        assert!(doc.state().section_lines.is_empty());
        assert!(doc.undo());
        assert!(doc.section_line(object).is_some());
    }

    #[test]
    fn a_copy_keeps_side_depth_and_reference_but_not_its_view() {
        let (mut doc, object) = line_doc();
        assert!(doc.flip_section_line(object));
        link(&mut doc, object, "A-view");
        let copy = doc.copy(&[object], [100.0, 0.0, 0.0])[0];
        let made = doc.section_line(copy).expect("the copy's record");
        assert!(made.flip);
        assert_eq!(made.depth, 3000.0);
        assert_eq!(made.reference, "A");
        assert!(made.view.is_none() && made.placement.is_none());
    }

    #[test]
    fn views_from_a_file_without_ids_get_their_own() {
        let mut doc = Document::default();
        // Views read from a file saved before ids have none (0).
        doc.views.push(view("One"));
        doc.views.push(view("Two"));
        doc.give_missing_view_ids();
        let ids: Vec<u64> = doc.views().iter().map(|v| v.id).collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        assert!(ids.iter().all(|id| *id != 0));
    }
}

#[cfg(test)]
mod sheet_mark_tests {
    use crate::annotation::Annotation;
    use crate::layouts::PaperUnit;
    use crate::{Document, Shape};

    /// The texts of a section line's marks, in the order they were drawn.
    fn mark_texts(doc: &Document, object: u64) -> Vec<String> {
        let Some(line) = doc.section_line(object) else {
            return Vec::new();
        };
        line.marks
            .iter()
            .filter_map(|id| doc.state().objects.iter().find(|o| o.id == *id))
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
                _ => None,
            })
            .collect()
    }

    /// A section line with its view, and a sheet numbered A-101.
    fn line_and_sheet() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let line = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], 3000.0, "A")
            .unwrap();
        let view = doc.make_view_from_section(line).unwrap();
        let sheet = doc.add_layout_sized("Plan".to_owned(), [420.0, 297.0], PaperUnit::Millimetres);
        doc.set_sheet_number(sheet, "A-101").unwrap();
        (doc, line, view, sheet)
    }

    #[test]
    fn a_view_dragged_onto_a_sheet_shows_the_sheet_number_on_its_mark() {
        let (mut doc, line, view, sheet) = line_and_sheet();
        assert!(!mark_texts(&doc, line).contains(&"1 / A-101".to_owned()));
        doc.place_view_in_free_space(view, sheet, None, None)
            .unwrap();
        assert!(mark_texts(&doc, line).contains(&"1 / A-101".to_owned()));
        assert!(mark_texts(&doc, line).contains(&"A".to_owned()));
    }

    #[test]
    fn removing_a_view_from_its_sheet_clears_the_sheet_number_from_its_mark() {
        let (mut doc, line, view, sheet) = line_and_sheet();
        doc.place_view_in_free_space(view, sheet, None, None)
            .unwrap();
        assert!(mark_texts(&doc, line).contains(&"1 / A-101".to_owned()));
        let frame = doc.layout(sheet).unwrap().details[0].frame;
        doc.remove(&[frame]);
        assert!(!mark_texts(&doc, line).contains(&"1 / A-101".to_owned()));
        assert!(mark_texts(&doc, line).contains(&"A".to_owned()));
    }
}

impl Document {
    /// Adds a jog to a section line: on its segment `segment`, at `fraction` along it, the line
    /// steps `offset` across it, so the cut follows each piece. False when there is no such segment,
    /// the fraction is outside it, or the offset is zero.
    pub fn add_section_jog(
        &mut self,
        object: u64,
        segment: usize,
        fraction: f64,
        offset: f64,
    ) -> bool {
        if !(0.0..=1.0).contains(&fraction) || offset.abs() < 1e-9 {
            return false;
        }
        let Some(points) = self.section_points(object) else {
            return false;
        };
        if segment + 1 >= points.len() {
            return false;
        }
        let (a, b) = (points[segment], points[segment + 1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        if length < 1e-9 {
            return false;
        }
        let on = [a[0] + dx * fraction, a[1] + dy * fraction, a[2]];
        let across = [
            on[0] - dy / length * offset,
            on[1] + dx / length * offset,
            a[2],
        ];
        let mut next = points[..=segment].to_vec();
        next.push(on);
        next.push(across);
        next.extend_from_slice(&points[segment + 1..]);
        self.set_section_points(object, next)
    }

    /// Removes a jog: the point `index` of a section line, which must be one of its inner points.
    /// False when it is an end or not on the line.
    pub fn remove_section_jog(&mut self, object: u64, index: usize) -> bool {
        let Some(mut points) = self.section_points(object) else {
            return false;
        };
        if index == 0 || index + 1 >= points.len() {
            return false;
        }
        points.remove(index);
        self.set_section_points(object, points)
    }

    fn set_section_points(&mut self, object: u64, points: Vec<Point>) -> bool {
        let Ok(curve) = Curve::polyline(points, false) else {
            return false;
        };
        self.replace_shape(object, crate::Shape::Curve(curve));
        true
    }
}

#[cfg(test)]
mod jog_edit_tests {
    use crate::Document;

    fn straight(doc: &mut Document) -> u64 {
        doc.add_section_line(vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]], 3000.0, "A")
            .expect("a section line")
    }

    #[test]
    fn a_jog_steps_the_line_across_its_segment() {
        let mut doc = Document::default();
        let id = straight(&mut doc);
        assert!(doc.add_section_jog(id, 0, 0.5, 1000.0));
        let points = doc.section_points(id).expect("the line's points");
        assert_eq!(points.len(), 4);
        assert!((points[1][0] - 2000.0).abs() < 1e-9);
        assert!(
            (points[2][1] - 1000.0).abs() < 1e-9,
            "the step is across the segment"
        );
    }

    #[test]
    fn removing_a_jog_gives_back_the_straight_line() {
        let mut doc = Document::default();
        let id = straight(&mut doc);
        assert!(doc.add_section_jog(id, 0, 0.5, 1000.0));
        assert!(doc.remove_section_jog(id, 1));
        assert_eq!(doc.section_points(id).expect("points").len(), 3);
    }

    #[test]
    fn a_jog_is_refused_off_the_line_and_an_end_cannot_be_removed() {
        let mut doc = Document::default();
        let id = straight(&mut doc);
        assert!(!doc.add_section_jog(id, 3, 0.5, 1000.0), "no such segment");
        assert!(
            !doc.add_section_jog(id, 0, 1.5, 1000.0),
            "fraction outside the segment"
        );
        assert!(!doc.add_section_jog(id, 0, 0.5, 0.0), "no offset");
        assert!(!doc.remove_section_jog(id, 0), "an end");
    }
}

/// The points of a section line with a jog on segment `segment`, at `fraction` along it, stepped
/// `offset` across it. `None` when there is no such segment, the fraction is outside it, or the
/// offset or the segment is zero.
#[must_use]
pub fn jog_points(
    points: &[Point],
    segment: usize,
    fraction: f64,
    offset: f64,
) -> Option<Vec<Point>> {
    if !(0.0..=1.0).contains(&fraction) || offset.abs() < 1e-9 || segment + 1 >= points.len() {
        return None;
    }
    let (a, b) = (points[segment], points[segment + 1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length < 1e-9 {
        return None;
    }
    let on = [a[0] + dx * fraction, a[1] + dy * fraction, a[2]];
    let across = [
        on[0] - dy / length * offset,
        on[1] + dx / length * offset,
        a[2],
    ];
    let mut next = points[..=segment].to_vec();
    next.push(on);
    next.push(across);
    next.extend_from_slice(&points[segment + 1..]);
    Some(next)
}

/// The points of a section line without its inner point `index`. `None` when that is an end, or
/// not a point of the line.
#[must_use]
pub fn unjog_points(points: &[Point], index: usize) -> Option<Vec<Point>> {
    if index == 0 || index + 1 >= points.len() {
        return None;
    }
    let mut next = points.to_vec();
    next.remove(index);
    Some(next)
}

/// The segment of a section line nearest `at`, and the fraction along it of the point nearest
/// `at`.
#[must_use]
pub fn nearest_segment(points: &[Point], at: Point) -> Option<(usize, f64)> {
    points
        .windows(2)
        .enumerate()
        .map(|(index, pair)| {
            let (a, b) = (pair[0], pair[1]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len2 = dx * dx + dy * dy;
            let fraction = if len2 < 1e-12 {
                0.0
            } else {
                (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
            };
            let (px, py) = (a[0] + dx * fraction, a[1] + dy * fraction);
            ((at[0] - px).hypot(at[1] - py), index, fraction)
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, index, fraction)| (index, fraction))
}

/// The inner point of a section line nearest `at`, or `None` when it has none.
#[must_use]
pub fn nearest_inner_vertex(points: &[Point], at: Point) -> Option<usize> {
    let distance = |p: Point| (p[0] - at[0]).hypot(p[1] - at[1]);
    (1..points.len().saturating_sub(1))
        .min_by(|&i, &j| distance(points[i]).total_cmp(&distance(points[j])))
}

#[cfg(test)]
mod jog_point_tests {
    use super::{jog_points, nearest_inner_vertex, nearest_segment, unjog_points};

    const LINE: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]];

    #[test]
    fn a_jog_on_the_second_segment_steps_across_it() {
        let next = jog_points(&LINE, 1, 0.5, 500.0).expect("a jog");
        assert_eq!(next.len(), 5);
        assert!((next[2][1] - 1500.0).abs() < 1e-9);
        assert!(
            (next[2][0] - 3500.0).abs() < 1e-9,
            "stepped to the side of the segment"
        );
    }

    #[test]
    fn the_segment_and_fraction_nearest_a_pick_are_found() {
        let (index, fraction) = nearest_segment(&LINE, [2000.0, 300.0, 0.0]).expect("a segment");
        assert_eq!(index, 0);
        assert!((fraction - 0.5).abs() < 1e-9);
    }

    #[test]
    fn the_inner_point_nearest_a_pick_is_the_corner() {
        assert_eq!(nearest_inner_vertex(&LINE, [3900.0, 100.0, 0.0]), Some(1));
        assert_eq!(nearest_inner_vertex(&LINE[..2], [0.0, 0.0, 0.0]), None);
    }

    #[test]
    fn an_end_cannot_be_unjogged() {
        assert!(unjog_points(&LINE, 0).is_none());
        assert_eq!(unjog_points(&LINE, 1).expect("the corner").len(), 2);
    }
}

#[cfg(test)]
mod jog_undo_tests {
    use crate::Document;

    #[test]
    fn a_jog_is_one_undo_step_and_the_view_keeps_its_line() {
        let mut doc = Document::default();
        let id = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]], 3000.0, "A")
            .expect("a section line");
        let view = doc.section_line(id).expect("the line").view;
        assert!(view.is_some(), "the line makes its view");
        let before = doc.state().clone();
        assert!(doc.add_section_jog(id, 0, 0.5, 1000.0));
        doc.record_change(before);
        assert_eq!(doc.section_line(id).expect("the line").view, view);
        assert!(doc.undo(), "the jog is one step");
        let points = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
            .and_then(|c| c.control_points().ok())
            .expect("the line's points");
        assert_eq!(points.len(), 2, "undo takes the jog back");
    }
}

impl Document {
    /// Sets the arrow at each end of section line `object`'s mark, and draws the mark again. Refused
    /// when the size is not above zero or the offset is not a number.
    pub fn set_section_arrow(&mut self, object: u64, arrow: ArrowMark) -> bool {
        let valid = arrow.size > 0.0 && arrow.size.is_finite() && arrow.offset.is_finite();
        let Some(index) = self
            .state
            .section_lines
            .iter()
            .position(|line| line.object == object)
        else {
            return false;
        };
        if !valid {
            return false;
        }
        self.state.section_lines[index].arrow = Some(arrow);
        self.draw_section_mark(object);
        true
    }
}

#[cfg(test)]
mod arrow_tests {
    use super::{ArrowMark, ArrowShape, arrow_outline};

    fn outline(shape: ArrowShape) -> Vec<(f64, f64)> {
        arrow_outline(
            ArrowMark {
                shape,
                ..ArrowMark::default()
            },
            1.0,
        )
    }

    #[test]
    fn the_default_is_the_triangle_the_mark_has_always_had() {
        let today = [(0.0, 1.9), (-0.45, 1.0), (0.45, 1.0)];
        let made = outline(ArrowShape::Triangle);
        assert_eq!(made.len(), 3);
        for (got, want) in made.iter().zip(today) {
            assert!((got.0 - want.0).abs() < 1e-12 && (got.1 - want.1).abs() < 1e-12);
        }
    }

    #[test]
    fn the_arrow_has_a_shaft_joining_the_circle() {
        let made = outline(ArrowShape::Arrow);
        assert_eq!(made.len(), 7);
        assert!(
            made.iter().any(|p| p.1 < 0.5),
            "the shaft reaches in to the circle's middle"
        );
    }

    #[test]
    fn the_ribbon_hangs_from_the_circle_with_its_end_square() {
        let made = outline(ArrowShape::Ribbon);
        assert_eq!(made.len(), 5);
        assert!(made.iter().any(|p| (p.1 - 0.6).abs() < 1e-12));
    }

    #[test]
    fn the_line_is_a_thin_bar_standing_off_the_circle() {
        let made = outline(ArrowShape::Line);
        assert_eq!(made.len(), 4);
        let width = made.iter().map(|p| p.0).fold(f64::MIN, f64::max)
            - made.iter().map(|p| p.0).fold(f64::MAX, f64::min);
        assert!(width < 0.1, "a bar, not a shape");
    }

    #[test]
    fn the_circle_is_a_dot_standing_off_the_circle() {
        let made = outline(ArrowShape::Circle);
        assert_eq!(made.len(), 16);
        assert!(made.iter().all(|p| p.1 > 1.0), "clear of the circle's edge");
    }

    #[test]
    fn size_and_offset_scale_and_move_the_arrow() {
        let big = arrow_outline(
            ArrowMark {
                shape: ArrowShape::Triangle,
                size: 2.0,
                offset: 0.5,
            },
            1.0,
        );
        assert!(
            (big[0].1 - (0.9 * 2.0 + 1.0 + 0.5)).abs() < 1e-12,
            "the tip moves out"
        );
        assert!((big[1].0 + 0.9).abs() < 1e-12, "the base widens");
    }
}

impl Document {
    /// Sets the arrow style of section lines that have no arrow of their own, and draws every mark
    /// again. Refused when the size is not above zero or the offset is not a number.
    pub fn set_section_line_arrow_style(&mut self, arrow: Option<ArrowMark>) -> bool {
        if let Some(a) = arrow {
            if !(a.size > 0.0 && a.size.is_finite() && a.offset.is_finite()) {
                return false;
            }
        }
        self.state.section_line_arrow = arrow;
        self.redraw_section_marks();
        true
    }
}

#[cfg(test)]
mod style_order_tests {
    use super::ArrowMark;
    use crate::Document;

    #[test]
    fn a_line_without_an_arrow_takes_the_style_and_a_bad_style_is_refused() {
        let mut doc = Document::default();
        let id = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]], 3000.0, "A")
            .expect("a section line");
        assert!(doc.set_section_line_arrow_style(Some(ArrowMark {
            size: 2.0,
            ..ArrowMark::default()
        })));
        assert!(
            doc.section_line(id).expect("the line").arrow.is_none(),
            "the line keeps no arrow of its own"
        );
        assert_eq!(doc.state().section_line_arrow.map(|a| a.size), Some(2.0));
        assert!(!doc.set_section_line_arrow_style(Some(ArrowMark {
            size: 0.0,
            ..ArrowMark::default()
        })));
        assert_eq!(
            doc.state().section_line_arrow.map(|a| a.size),
            Some(2.0),
            "a refused style changes nothing"
        );
    }
}
