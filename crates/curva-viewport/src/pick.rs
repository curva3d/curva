//! Finding objects under the cursor or inside a box, and the boxes, centres and colours of objects.

mod boundary;
mod geometry;
mod text;

use curva_kernel::Point;

use crate::{
    CURVE_COLOUR, Camera, HIDING_ALLOWANCE, LOCKED_COLOUR, Outlines, PICK_SEARCH_STEPS,
    SELECTED_COLOUR,
};

pub(crate) use geometry::{
    ScreenBox, apart, box_on_screen, box_round, crosses_triangle, enters_box, inside_box,
    inside_triangle, mesh_box, to_segment, touches_box,
};

/// What sort of object a pickable outline belongs to, for the selection filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickKind {
    /// A point object.
    Point,
    /// A curve.
    Curve,
    /// An open surface.
    Surface,
    /// A closed solid.
    Solid,
}

/// Which kinds of object clicking and boxing may pick, as Rhino's selection filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct PickFilter {
    /// Whether the filter is in force; when off, everything can be picked.
    pub on: bool,
    /// Point objects.
    pub points: bool,
    /// Curves.
    pub curves: bool,
    /// Open surfaces.
    pub surfaces: bool,
    /// Closed solids.
    pub solids: bool,
    /// Whether only locked objects can be picked, and no others, as while Rhino's
    /// UnlockSelected asks for the objects to unlock (#715). It holds whether or not the
    /// filter is `on`.
    pub locked_only: bool,
}

impl Default for PickFilter {
    fn default() -> Self {
        Self {
            on: true,
            points: true,
            curves: true,
            surfaces: true,
            solids: true,
            locked_only: false,
        }
    }
}

impl PickFilter {
    /// Whether an object of this kind can be picked.
    #[must_use]
    pub fn allows(&self, kind: PickKind) -> bool {
        !self.on
            || match kind {
                PickKind::Point => self.points,
                PickKind::Curve => self.curves,
                PickKind::Surface => self.surfaces,
                PickKind::Solid => self.solids,
            }
    }
}

impl Outlines {
    /// The lowest and highest corners around everything, if there is anything.
    #[must_use]
    pub fn bounds(&self) -> Option<(Point, Point)> {
        let mut points = self.objects.iter().flat_map(|(_, list)| list.iter());
        let first = *points.next()?;
        Some(points.fold((first, first), |(mut low, mut high), p| {
            for axis in 0..3 {
                low[axis] = low[axis].min(p[axis]);
                high[axis] = high[axis].max(p[axis]);
            }
            (low, high)
        }))
    }

    /// The exact point on the curve under a screen position, if one is within `reach` pixels.
    #[must_use]
    pub fn pick_point(
        &self,
        camera: &Camera,
        screen: [f64; 2],
        size: [f64; 2],
        reach: f64,
    ) -> Option<Point> {
        let view = camera.projector(size);
        let mut best: Option<(f64, Point, Point)> = None;
        for (_, points) in self.selectable() {
            for pair in points.windows(2) {
                // Only the visible part of a segment is picked: the part on the kept side.
                let Some((p, q)) = kept_part(&self.cut, pair[0], pair[1]) else {
                    continue;
                };
                if let (Some(a), Some(b)) = (view.project(p), view.project(q)) {
                    let distance = to_segment(screen, a, b);
                    if distance <= reach && best.is_none_or(|(held, ..)| distance < held) {
                        best = Some((distance, p, q));
                    }
                }
            }
        }
        let (_, a, b) = best?;
        let at = |t: f64| {
            [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]
        };
        let gap = |t: f64| {
            view.project(at(t)).map_or(f64::INFINITY, |p| {
                (p[0] - screen[0]).hypot(p[1] - screen[1])
            })
        };
        let (mut low, mut high) = (0.0_f64, 1.0_f64);
        for _ in 0..PICK_SEARCH_STEPS {
            let third = (high - low) / 3.0;
            if gap(low + third) <= gap(high - third) {
                high -= third;
            } else {
                low += third;
            }
        }
        Some(at((low + high) / 2.0))
    }

    /// The middle of the box around chosen objects, if any of them can be drawn.
    #[must_use]
    pub fn centre_of(&self, ids: &[u64]) -> Option<Point> {
        let mut around: Option<(Point, Point)> = None;
        for (index, (id, _)) in self.objects.iter().enumerate() {
            if ids.binary_search(id).is_err() {
                continue;
            }
            let (low, high) = *self.boxes.get(index)?;
            around = Some(around.map_or((low, high), |(held_low, held_high)| {
                (
                    std::array::from_fn(|axis| held_low[axis].min(low[axis])),
                    std::array::from_fn(|axis| held_high[axis].max(high[axis])),
                )
            }));
        }
        around.map(|(low, high)| std::array::from_fn(|axis| (low[axis] + high[axis]) / 2.0))
    }

    /// Sets which kinds of object clicking and boxing may pick.
    pub fn set_filter(&mut self, filter: PickFilter) {
        self.filter = filter;
    }

    /// Sets the clipping planes of the pane being picked in, in these objects' positions; what
    /// they cut away is passed over by picks and snaps, and the visible part of a line is picked.
    pub fn set_cut(&mut self, planes: &[[f32; 4]]) {
        self.cut = planes.to_vec();
    }

    /// The objects that can be picked: those not locked (or only locked ones, while
    /// [`PickFilter::locked_only`] is set), and of a kind the
    /// selection filter lets through.
    pub(crate) fn selectable(&self) -> impl Iterator<Item = &(u64, std::sync::Arc<[Point]>)> {
        self.objects
            .iter()
            .enumerate()
            .filter(|(index, _)| self.is_selectable(*index))
            .map(|(_, object)| object)
    }

    /// Whether entry `index` of `objects` can be picked: not on a locked layer, and of a kind
    /// the selection filter lets through.
    fn is_selectable(&self, index: usize) -> bool {
        self.lock_passes(self.locked.get(index).copied().unwrap_or(false))
            && self
                .kinds
                .get(index)
                .is_none_or(|kind| self.filter.allows(*kind))
    }

    /// Point objects with the colour to mark them in.
    #[must_use]
    pub fn point_markers(&self, selected: &[u64]) -> Vec<(Point, [f32; 3])> {
        self.objects
            .iter()
            .enumerate()
            .filter_map(|(index, (id, points))| match &points[..] {
                [only] => {
                    let colour = if selected.contains(id) {
                        SELECTED_COLOUR
                    } else if self.locked.get(index).copied().unwrap_or(false) {
                        LOCKED_COLOUR
                    } else {
                        self.colours.get(index).copied().unwrap_or(CURVE_COLOUR)
                    };
                    Some((*only, colour))
                }
                _ => None,
            })
            .collect()
    }

    /// The colour to show an object in, as its points are marked: the selection's, locked
    /// grey, or its own; `None` when it is not drawn here (hidden, or in another space).
    #[must_use]
    pub fn colour_of(&self, id: u64, selected: &[u64]) -> Option<[f32; 3]> {
        let index = self.objects.iter().position(|(held, _)| *held == id)?;
        Some(if selected.contains(&id) {
            SELECTED_COLOUR
        } else if self.locked.get(index).copied().unwrap_or(false) {
            LOCKED_COLOUR
        } else {
            self.colours.get(index).copied().unwrap_or(CURVE_COLOUR)
        })
    }

    /// The lowest and highest corners around chosen objects, if any of them can be drawn.
    #[must_use]
    pub fn bounds_of(&self, ids: &[u64]) -> Option<(Point, Point)> {
        let mut around: Option<(Point, Point)> = None;
        for (index, (id, _)) in self.objects.iter().enumerate() {
            if !ids.contains(id) {
                continue;
            }
            let (low, high) = *self.boxes.get(index)?;
            around = Some(around.map_or((low, high), |(held_low, held_high)| {
                (
                    std::array::from_fn(|axis| held_low[axis].min(low[axis])),
                    std::array::from_fn(|axis| held_high[axis].max(high[axis])),
                )
            }));
        }
        around
    }

    /// The object nearest a screen position, if one is within `reach` pixels.
    #[must_use]
    pub fn pick(
        &self,
        camera: &Camera,
        screen: [f64; 2],
        size: [f64; 2],
        reach: f64,
    ) -> Option<u64> {
        let mut best: Option<(f64, u64)> = None;
        let view = camera.projector(size);
        // Only objects whose boxes come within reach of the cursor (#130).
        for index in self.objects_near(&view, (screen, reach)) {
            if !self.is_selectable(index) {
                continue;
            }
            let (id, points) = &self.objects[index];
            let projected: Vec<Option<[f64; 2]>> =
                points.iter().map(|p| view.project(*p)).collect();
            if let [Some(only)] = projected.as_slice() {
                let distance = (only[0] - screen[0]).hypot(only[1] - screen[1]);
                if distance <= reach
                    && !cut_away(&self.cut, points[0])
                    && best.is_none_or(|(d, _)| distance < d)
                {
                    best = Some((distance, *id));
                }
            }
            for pair in points.windows(2) {
                // Only the visible part of a segment is picked: the part on the kept side.
                let Some((a, b)) = kept_part(&self.cut, pair[0], pair[1]) else {
                    continue;
                };
                if let (Some(a), Some(b)) = (view.project(a), view.project(b)) {
                    let distance = to_segment(screen, a, b);
                    if distance <= reach && best.is_none_or(|(d, _)| distance < d) {
                        best = Some((distance, *id));
                    }
                }
            }
        }
        // Curves, points and edges win within their few pixels; otherwise a click anywhere on a
        // face takes its surface or solid, the nearest if several are under the pointer.
        // Lines first, then an annotation's text, then faces: a text sits over what it labels.
        best.map(|(_, id)| id)
            .or_else(|| self.text_at(camera, screen, size))
            .or_else(|| {
                let (id, _) = self.pick_face(camera, screen, size)?;
                self.can_pick(id).then_some(id)
            })
    }

    /// Every object a click at `screen` could pick, nearest first: those whose lines come within
    /// `reach`, then every surface, solid, mesh or SubD with a face under the pointer, front first,
    /// however far behind. Rhino 8 offers them all, alike in Wireframe, Shaded, Ghosted and
    /// Technical (measured by the features stream with boxes, flat surfaces and lines, 6 December
    /// 2026): a surface lying on a box's face comes with the box, a box behind another with it,
    /// and a curve on or above a surface with the surface. Where several are there, the interface
    /// asks which one, as Rhino's selection menu does (#530), or Tab steps through them (#1005).
    #[must_use]
    pub fn pick_all(
        &self,
        camera: &Camera,
        screen: [f64; 2],
        size: [f64; 2],
        reach: f64,
    ) -> Vec<u64> {
        let view = camera.projector(size);
        let mut found: Vec<(f64, u64)> = Vec::new();
        for index in self.objects_near(&view, (screen, reach)) {
            if !self.is_selectable(index) {
                continue;
            }
            let (id, points) = &self.objects[index];
            let mut nearest = f64::INFINITY;
            // What a cut takes away is not picked: only the kept part of each segment counts.
            if let Some(only) = view
                .project(points[0])
                .filter(|_| points.len() == 1 && !cut_away(&self.cut, points[0]))
            {
                nearest = (only[0] - screen[0]).hypot(only[1] - screen[1]);
            }
            for pair in points.windows(2) {
                let Some((a, b)) = kept_part(&self.cut, pair[0], pair[1]) else {
                    continue;
                };
                if let (Some(a), Some(b)) = (view.project(a), view.project(b)) {
                    nearest = nearest.min(to_segment(screen, a, b));
                }
            }
            if nearest <= reach {
                match found.iter_mut().find(|(_, other)| other == id) {
                    Some(held) => held.0 = held.0.min(nearest),
                    None => found.push((nearest, *id)),
                }
            }
        }
        // The text of an annotation counts as a line at the reach: a line that is nearer wins.
        for id in self.texts_at(camera, screen, size) {
            if !found.iter().any(|(_, other)| *other == id) {
                found.push((reach, id));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut ids: Vec<u64> = found.into_iter().map(|(_, id)| id).collect();
        let mut faces = self.faces_hit(camera, screen, size);
        faces.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, (id, _)) in faces {
            if !ids.contains(&id) && self.can_pick(id) {
                ids.push(id);
            }
        }
        ids
    }

    /// Whether the object `id` can be picked: not on a locked layer, and of a kind the
    /// selection filter lets through. An object drawn by its faces alone, such as a smooth SubD
    /// without creases, is judged by its faces (#324).
    pub(crate) fn can_pick(&self, id: u64) -> bool {
        self.objects.iter().enumerate().any(|(index, (other, _))| {
            *other == id
                && self.lock_passes(self.locked.get(index).copied().unwrap_or(false))
                && self
                    .kinds
                    .get(index)
                    .is_none_or(|kind| self.filter.allows(*kind))
        }) || self.faces.iter().any(|faces| {
            faces.id == id && self.lock_passes(faces.locked) && self.filter.allows(faces.kind)
        })
    }

    /// Whether an object, locked or not, can be picked as far as locking goes: unlocked ones
    /// normally, locked ones alone while [`PickFilter::locked_only`] is set.
    fn lock_passes(&self, locked: bool) -> bool {
        locked == self.filter.locked_only
    }

    /// The surfaces, solids and meshes a crossing box or boundary touches through their faces
    /// alone: those with a face under it, though no edge of them reaches it, of the kinds whose
    /// faces count (`takes`). The region is given by its corners on screen and whether a line
    /// between two points reaches it (`reaches`, counting a line wholly inside): a triangle
    /// reaches it when one of its sides does or it holds one of the corners.
    pub(crate) fn crossed_faces(
        &self,
        camera: &Camera,
        size: [f64; 2],
        corners: &[[f64; 2]],
        reaches: &dyn Fn([f64; 2], [f64; 2]) -> bool,
        takes: &dyn Fn(crate::FaceKind) -> bool,
    ) -> Vec<u64> {
        // What can be picked, gathered once: asking for each body went through every object.
        let pickable: std::collections::HashSet<u64> = self
            .objects
            .iter()
            .enumerate()
            .filter(|(index, _)| self.is_selectable(*index))
            .map(|(_, (id, _))| *id)
            .chain(
                self.faces
                    .iter()
                    .filter(|faces| {
                        self.lock_passes(faces.locked) && self.filter.allows(faces.kind)
                    })
                    .map(|faces| faces.id),
            )
            .collect();
        // What shows wholly beside the box round the region cannot reach it: a body whose box
        // does, or a triangle, is passed over without the closer tests.
        let Some(region) = box_round(corners.iter().copied()) else {
            return Vec::new();
        };
        let view = camera.projector(size);
        self.faces
            .iter()
            .filter(|faces| takes(faces.face_kind) && pickable.contains(&faces.id))
            .filter(|faces| {
                if box_on_screen(&view, faces.around).is_some_and(|seen| apart(seen, region)) {
                    return false;
                }
                let mesh = &faces.mesh;
                mesh.triangles.iter().any(|triangle| {
                    let [Some(a), Some(b), Some(c)] =
                        triangle.map(|i| faces.corner(i).and_then(|p| view.project(p)))
                    else {
                        return false;
                    };
                    let (low, high) = box_round([a, b, c].into_iter()).unwrap_or((a, a));
                    // A corner of the region inside the triangle lies inside its box too.
                    !apart((low, high), region)
                        && (reaches(a, b)
                            || reaches(b, c)
                            || reaches(c, a)
                            || corners
                                .iter()
                                .any(|q| inside_box(*q, low, high) && inside_triangle(*q, a, b, c)))
                })
            })
            .map(|faces| faces.id)
            .collect()
    }

    /// The edge of a surface or solid nearest a screen position, if one is within `reach`
    /// pixels, as the object and the edge's number.
    #[must_use]
    pub fn pick_edge(
        &self,
        camera: &Camera,
        screen: [f64; 2],
        size: [f64; 2],
        reach: f64,
    ) -> Option<(u64, usize)> {
        let mut best: Option<(f64, (u64, usize))> = None;
        for (index, (id, points)) in self.objects.iter().enumerate() {
            let Some(Some(edge)) = self.edge_of.get(index) else {
                continue;
            };
            if self.locked.get(index).copied().unwrap_or(false) {
                continue;
            }
            let projected: Vec<Option<[f64; 2]>> =
                points.iter().map(|p| camera.project(*p, size)).collect();
            for pair in projected.windows(2) {
                if let [Some(a), Some(b)] = pair {
                    let distance = to_segment(screen, *a, *b);
                    if distance <= reach && best.is_none_or(|(d, _)| distance < d) {
                        best = Some((distance, (*id, *edge)));
                    }
                }
            }
        }
        best.map(|(_, pick)| pick)
    }

    /// The edges of surfaces and solids a box takes: wholly inside for a window dragged
    /// rightwards, touched for a crossing box dragged leftwards, as for objects.
    #[must_use]
    pub fn edges_in_box(
        &self,
        camera: &Camera,
        from: [f64; 2],
        to: [f64; 2],
        size: [f64; 2],
    ) -> Vec<(u64, usize)> {
        let low = [from[0].min(to[0]), from[1].min(to[1])];
        let high = [from[0].max(to[0]), from[1].max(to[1])];
        let window = to[0] >= from[0];
        self.objects
            .iter()
            .enumerate()
            .filter(|(index, _)| !self.locked.get(*index).copied().unwrap_or(false))
            .filter_map(|(index, (id, points))| {
                let edge = (*self.edge_of.get(index)?)?;
                let pieces = self.kept_pieces(points);
                let taken = box_takes(camera, size, &pieces, (low, high), window);
                taken.then_some((*id, edge))
            })
            .collect()
    }

    /// The face of a surface or solid under a screen position, the nearest if several are, as
    /// the object and the face's number.
    #[must_use]
    pub fn pick_face(
        &self,
        camera: &Camera,
        screen: [f64; 2],
        size: [f64; 2],
    ) -> Option<(u64, usize)> {
        (self.faces_hit(camera, screen, size).into_iter())
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, pick)| pick)
    }

    /// Every face under a screen position, as the object and the face's number, each with how far
    /// along the view the middle of its triangle there is.
    fn faces_hit(
        &self,
        camera: &Camera,
        screen: [f64; 2],
        size: [f64; 2],
    ) -> Vec<(f64, (u64, usize))> {
        let forward = camera.forward();
        let view = camera.projector(size);
        let mut hits = Vec::new();
        // Only meshes whose boxes reach the cursor on screen (#130).
        let near = self.faces.iter().filter(|faces| {
            self.lock_passes(faces.locked)
                && !crate::snap::box_beyond(&view, faces.around, (screen, 0.0))
        });
        for faces in near {
            let mesh = &faces.mesh;
            for (triangle, face) in mesh.triangles.iter().zip(&mesh.triangle_faces) {
                let corner = |k: usize| faces.corner(triangle[k]);
                let (Some(p), Some(q), Some(r)) = (corner(0), corner(1), corner(2)) else {
                    continue;
                };
                let corners = [p, q, r];
                let (Some(a), Some(b), Some(c)) =
                    (view.project(p), view.project(q), view.project(r))
                else {
                    continue;
                };
                if !inside_triangle(screen, a, b, c) {
                    continue;
                }
                // The point of the face under the pointer, as the screen weights it: a face cut
                // away there is passed over, and the next face behind is taken. A top view has no
                // perspective, so these weights are exact there; in a perspective view they are an
                // approximation of the point the ray meets.
                if !self.cut.is_empty() {
                    let w = barycentric(screen, a, b, c);
                    let at: Point =
                        std::array::from_fn(|i| w[0] * p[i] + w[1] * q[i] + w[2] * r[i]);
                    if cut_away(&self.cut, at) {
                        continue;
                    }
                }
                let depth = corners
                    .iter()
                    .map(|p| p[0] * forward[0] + p[1] * forward[1] + p[2] * forward[2])
                    .sum::<f64>()
                    / 3.0;
                hits.push((depth, (faces.id, *face)));
            }
        }
        hits
    }

    /// The faces of surfaces and solids a box takes: wholly inside for a window dragged
    /// rightwards, partly inside for a crossing box dragged leftwards.
    #[must_use]
    pub fn faces_in_box(
        &self,
        camera: &Camera,
        from: [f64; 2],
        to: [f64; 2],
        size: [f64; 2],
    ) -> Vec<(u64, usize)> {
        let low = [from[0].min(to[0]), from[1].min(to[1])];
        let high = [from[0].max(to[0]), from[1].max(to[1])];
        let window = to[0] >= from[0];
        let mut taken = Vec::new();
        for faces in self.faces.iter().filter(|faces| !faces.locked) {
            let mesh = &faces.mesh;
            let mut verdicts: std::collections::BTreeMap<usize, (bool, bool)> =
                std::collections::BTreeMap::new();
            for (triangle, face) in mesh.triangles.iter().zip(&mesh.triangle_faces) {
                for &corner in triangle {
                    let inside = faces
                        .corner(corner)
                        .and_then(|p| camera.project(p, size))
                        .is_some_and(|p| inside_box(p, low, high));
                    let entry = verdicts.entry(*face).or_insert((true, false));
                    entry.0 &= inside;
                    entry.1 |= inside;
                }
            }
            for (face, (all, any)) in verdicts {
                if (window && all) || (!window && any) {
                    taken.push((faces.id, face));
                }
            }
        }
        taken
    }

    /// The triangles of a picked face, for drawing it highlighted.
    #[must_use]
    pub fn face_triangles(&self, pick: (u64, usize)) -> Vec<[Point; 3]> {
        self.faces
            .iter()
            .filter(|faces| faces.id == pick.0)
            .flat_map(|faces| {
                let mesh = &faces.mesh;
                mesh.triangles
                    .iter()
                    .zip(&mesh.triangle_faces)
                    .filter(move |(_, face)| **face == pick.1)
                    .filter_map(move |(triangle, _)| {
                        let corner = |i: usize| faces.corner(triangle[i]);
                        Some([corner(0)?, corner(1)?, corner(2)?])
                    })
            })
            .collect()
    }

    /// The points along a picked edge, for drawing it highlighted.
    #[must_use]
    pub fn edge_points(&self, pick: (u64, usize)) -> Option<&[Point]> {
        self.objects
            .iter()
            .zip(&self.edge_of)
            .find(|((id, _), edge)| *id == pick.0 && **edge == Some(pick.1))
            .map(|((_, points), _)| &points[..])
    }

    /// The objects chosen by a box dragged on screen from `from` to `to`, as in Rhino.
    ///
    /// Dragged rightwards it is a window, taking objects wholly inside. Dragged leftwards it is
    /// a crossing box, also taking objects it touches, by their faces too where the view's
    /// `style` draws them so that Rhino 8 counts them ([`crate::Style::box_takes_faces`]).
    /// Parts behind the camera are off screen, so they stop an object counting as wholly inside
    /// and cannot be touched.
    #[must_use]
    pub fn in_box(
        &self,
        camera: &Camera,
        from: [f64; 2],
        to: [f64; 2],
        size: [f64; 2],
        style: &crate::Style,
    ) -> Vec<u64> {
        let low = [from[0].min(to[0]), from[1].min(to[1])];
        let high = [from[0].max(to[0]), from[1].max(to[1])];
        let window = to[0] >= from[0];
        let passes: Vec<(u64, bool)> = self
            .selectable()
            .map(|(id, points)| {
                let pieces = self.kept_pieces(points);
                (*id, box_takes(camera, size, &pieces, (low, high), window))
            })
            .collect();
        let mut chosen = chosen_by_pieces(&passes, window);
        if !window {
            let corners = [low, [high[0], low[1]], high, [low[0], high[1]]];
            let reaches = |a, b| touches_box(a, b, low, high);
            let takes = |kind| style.box_takes_faces(kind);
            add_new(
                &mut chosen,
                self.crossed_faces(camera, size, &corners, &reaches, &takes),
            );
        }
        chosen
    }
}

/// Adds to `chosen` the objects in `more` it does not hold yet, in their order.
fn add_new(chosen: &mut Vec<u64>, more: Vec<u64>) {
    let mut taken: std::collections::HashSet<u64> = chosen.iter().copied().collect();
    chosen.extend(more.into_iter().filter(|id| taken.insert(*id)));
}

/// The objects chosen, from whether each piece passed, in the order the objects first come: an
/// object drawn in several pieces, such as a body's edges, is taken by a window only when every
/// piece passed, and by a crossing box or boundary when any did. One pass over the pieces: each
/// piece looking for its object's others took seconds over *Large*'s.
fn chosen_by_pieces(passes: &[(u64, bool)], window: bool) -> Vec<u64> {
    let mut at: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    let mut objects: Vec<(u64, bool)> = Vec::new();
    for &(id, pass) in passes {
        if let Some(&index) = at.get(&id) {
            let taken = &mut objects[index].1;
            *taken = if window {
                *taken && pass
            } else {
                *taken || pass
            };
        } else {
            at.insert(id, objects.len());
            objects.push((id, pass));
        }
    }
    objects
        .into_iter()
        .filter_map(|(id, taken)| taken.then_some(id))
        .collect()
}

impl Outlines {
    /// Whether a face lies between the camera and `point`, so it cannot be seen in a shaded
    /// view. A face the point lies on does not hide it: the test allows a small part of the
    /// body's size for the mesh standing off the true surface.
    #[must_use]
    pub fn hidden(&self, camera: &Camera, size: [f64; 2], point: Point) -> bool {
        let Some(screen) = camera.project(point, size) else {
            return false;
        };
        let (origin, direction) = camera.ray(screen, size);
        let length = direction.iter().map(|v| v * v).sum::<f64>().sqrt();
        if length < 1e-15 {
            return false;
        }
        let direction = direction.map(|v| v / length);
        let reach: f64 = (0..3).map(|i| (point[i] - origin[i]) * direction[i]).sum();
        self.faces.iter().any(|faces| {
            let (low, high) = faces.around;
            let span = (0..3)
                .map(|i| (high[i] - low[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            let allowance = (span * HIDING_ALLOWANCE).max(1e-6);
            if enters_box(origin, direction, faces.around).is_none_or(|t| t > reach - allowance) {
                return false;
            }
            let mesh = &faces.mesh;
            mesh.triangles.iter().any(|triangle| {
                let corner = |i: usize| faces.corner(triangle[i]);
                let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else {
                    return false;
                };
                crosses_triangle(origin, direction, [a, b, c])
                    .is_some_and(|t| t > 0.0 && t < reach - allowance)
            })
        })
    }
}

impl Outlines {
    /// The parts of a line a cut leaves on the kept side, as the pieces a box and a click count.
    pub(crate) fn kept_pieces(&self, points: &[Point]) -> Vec<(Point, Point)> {
        if points.len() == 1 {
            return if cut_away(&self.cut, points[0]) {
                Vec::new()
            } else {
                vec![(points[0], points[0])]
            };
        }
        points
            .windows(2)
            .filter_map(|pair| kept_part(&self.cut, pair[0], pair[1]))
            .collect()
    }
}

/// Whether a box takes a line given as pieces: every end inside for a window, any piece touching
/// the box for a crossing box.
fn box_takes(
    camera: &Camera,
    size: [f64; 2],
    pieces: &[(Point, Point)],
    (low, high): ([f64; 2], [f64; 2]),
    window: bool,
) -> bool {
    if window {
        let ends: Vec<Option<[f64; 2]>> = pieces
            .iter()
            .flat_map(|(a, b)| [*a, *b])
            .map(|p| camera.project(p, size))
            .collect();
        return !ends.is_empty()
            && ends
                .iter()
                .all(|p| p.is_some_and(|p| inside_box(p, low, high)));
    }
    pieces.iter().any(
        |(a, b)| match (camera.project(*a, size), camera.project(*b, size)) {
            (Some(a), Some(b)) => touches_box(a, b, low, high),
            _ => false,
        },
    )
}

/// Whether a point is cut away by one of a pane's clipping planes: `planes` are `[nx, ny, nz, d]`,
/// each cutting away where `n·p + d > 0`, for points measured from the same origin as the planes.
/// A point cut away cannot be picked or snapped to, so the next hit behind it is taken.
#[must_use]
pub fn cut_away(planes: &[[f32; 4]], point: Point) -> bool {
    planes.iter().any(|plane| {
        let [nx, ny, nz, d] = plane.map(f64::from);
        nx * point[0] + ny * point[1] + nz * point[2] + d > 0.0
    })
}

/// The barycentric weights of `p` in the screen triangle `a`, `b`, `c` (they sum to one).
fn barycentric(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> [f64; 3] {
    let denom = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if denom.abs() < f64::EPSILON {
        return [1.0, 0.0, 0.0];
    }
    let w0 = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[1])) / denom;
    let w1 = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[1])) / denom;
    [w0, w1, 1.0 - w0 - w1]
}

/// The part of the segment from `a` to `b` on the kept side of every plane, as its two ends, or
/// `None` where all of it is cut away. A plane cuts away where `n·p + d > 0`.
#[must_use]
pub fn kept_part(planes: &[[f32; 4]], a: Point, b: Point) -> Option<(Point, Point)> {
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for plane in planes {
        let [nx, ny, nz, d] = plane.map(f64::from);
        let value = |p: Point| nx * p[0] + ny * p[1] + nz * p[2] + d;
        let (fa, fb) = (value(a), value(b));
        if fa <= 0.0 && fb <= 0.0 {
            continue;
        }
        if fa > 0.0 && fb > 0.0 {
            return None;
        }
        // Where the segment crosses the plane.
        let t = fa / (fa - fb);
        if fa > 0.0 {
            low = low.max(t);
        } else {
            high = high.min(t);
        }
    }
    if low > high {
        return None;
    }
    let at = |t: f64| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    Some((at(low), at(high)))
}

#[cfg(test)]
mod cut_away_tests {
    use super::cut_away;

    /// A level's plan cuts at z = 1200 and keeps the side below: a point above is cut away, one
    /// below is not, and a point on the plane is kept.
    #[test]
    fn a_hit_above_the_plane_is_passed_over_and_one_below_is_taken() {
        let plane = [[0.0, 0.0, 1.0, -1200.0]];
        assert!(cut_away(&plane, [0.0, 0.0, 3000.0]), "above the cut");
        assert!(!cut_away(&plane, [0.0, 0.0, 0.0]), "below the cut");
        assert!(!cut_away(&plane, [0.0, 0.0, 1200.0]), "on the cut");
    }

    /// With no planes nothing is cut away, so an ordinary view picks as before.
    #[test]
    fn with_no_planes_nothing_is_cut_away() {
        assert!(!cut_away(&[], [0.0, 0.0, 1e9]));
    }

    /// A line from z = 0 to z = 3000 keeps only its part below the cut at 1200: its visible end
    /// is at the cut, and a line wholly above is not picked at all.
    #[test]
    fn a_line_across_the_cut_keeps_its_visible_part() {
        let plane = [[0.0, 0.0, 1.0, -1200.0]];
        let (a, b) = super::kept_part(&plane, [0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]).unwrap();
        assert!(
            a[2].abs() < 1e-9 && (b[2] - 1200.0).abs() < 1e-9,
            "{a:?} {b:?}"
        );
        assert!(super::kept_part(&plane, [0.0, 0.0, 2000.0], [0.0, 0.0, 3000.0]).is_none());
    }
}
