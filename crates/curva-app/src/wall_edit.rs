//! Editing a drawn wall in place, as spec `docs/specs/opo-walls-and-doors.md` §4 says: a wall's
//! corners are grips; dragging one moves that corner, and the walls joined there follow. A door
//! has two arrows: one flips its hinge, one its swing. Each drag or click is one undo step, and Esc
//! during a drag leaves the model as it was.

use crate::*;
use curva_architecture::builder;
use curva_architecture::doors::{doors_not_fitting, is_opening};
use curva_architecture::walls::{WALL_TYPE, move_corner};
use curva_commands::DisplayMode;
use curva_document::opo::PATH;
use curva_document::{Document, Shape};
use curva_kernel::Point;
use curva_kernel::{Body, Curve};
use curva_viewport::{CPlane, SnapSet, constrained};
use std::collections::HashSet;

/// A corner grip: the slab its corner belongs to (`None` for walls) and where it is.
type Grip = (Option<u64>, Point);

/// Which side of a door an arrow flips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DoorSide {
    /// The hinge side.
    Hinge,
    /// The swing side.
    Swing,
}

/// The walls in the document, by id. Each object is read where it stands: looking each up by its
/// id searches all of them again, which cost about two seconds a frame on 60,000 objects (#1190).
pub(crate) fn walls(doc: &Document) -> Vec<u64> {
    doc.state()
        .objects
        .iter()
        .filter(|o| matches!(&o.shape, Shape::Opo(x) if x.opo_type == WALL_TYPE))
        .map(|o| o.id)
        .collect()
}

/// The two corners of a wall: the first and last points of its path.
pub(crate) fn corners(doc: &Document, wall: u64) -> Vec<Point> {
    doc.opo_object(wall)
        .and_then(|o| o.inputs.get(PATH))
        .map(|path| {
            let mut ends = vec![path[0]];
            if let Some(last) = path.last().filter(|_| path.len() > 1) {
                ends.push(*last);
            }
            ends
        })
        .unwrap_or_default()
}

/// Moves the corner `from` to `to` in every wall that has it, as one undo step. The walls joined
/// there follow, since each one's path ends at the new point. Returns how many walls moved.
pub(crate) fn move_corner_in_doc(doc: &mut Document, from: Point, to: Point) -> usize {
    let mark = doc.undo_mark();
    let before = doc.state().clone();
    let mut moved = 0;
    for wall in walls(doc) {
        let Some(path) = doc
            .opo_object(wall)
            .and_then(|o| o.inputs.get(PATH))
            .cloned()
        else {
            continue;
        };
        let mut runs = vec![path];
        if move_corner(&mut runs, from, to) > 0 {
            let path = runs.remove(0);
            doc.edit_opo(wall, |o| {
                o.inputs.insert(PATH.to_owned(), path);
            });
            moved += 1;
        }
    }
    doc.squash_undo(mark, before);
    moved
}

/// Flips one side of a door, as one undo step. Returns false when the object is not a door in a
/// wall.
pub(crate) fn flip_door(doc: &mut Document, door: u64, side: DoorSide) -> bool {
    if doc.opo_object(door).and_then(|o| o.host).is_none() {
        return false;
    }
    doc.edit_opo(door, |o| {
        if let Some(host) = o.host.as_mut() {
            match side {
                DoorSide::Hinge => host.hinge_flipped = !host.hinge_flipped,
                DoorSide::Swing => host.swing_flipped = !host.swing_flipped,
            }
        }
    });
    true
}

/// The walls joined to the walls at this corner, directly or through other walls: the cluster a
/// drag of the corner moves. Each is listed once, in id order.
fn joined_walls(doc: &Document, corner: Point) -> Vec<u64> {
    let mut cluster: Vec<u64> = walls(doc)
        .into_iter()
        .filter(|&wall| corners(doc, wall).contains(&corner))
        .collect();
    loop {
        let ends: Vec<Point> = cluster.iter().flat_map(|&w| corners(doc, w)).collect();
        let more: Vec<u64> = walls(doc)
            .into_iter()
            .filter(|w| !cluster.contains(w) && corners(doc, *w).iter().any(|p| ends.contains(p)))
            .collect();
        if more.is_empty() {
            break;
        }
        cluster.extend(more);
    }
    cluster.sort_unstable();
    cluster
}

/// What a drag shows while it lasts: the walls the corner moves, as they would be once moved, as
/// lines and as solids. The solids are built without their doors, so the preview stays quick; the
/// openings come back on release. Empty when no drag is under way, so nothing is left behind.
pub(crate) fn drag_preview(doc: &Document, drag: Option<&CornerDrag>) -> (Vec<Curve>, Vec<Body>) {
    let Some(drag) = drag else {
        return (Vec::new(), Vec::new());
    };
    if let Some(owner) = drag.owner {
        return slab_edit::preview(doc, owner, drag.from, drag.to);
    }
    let group = joined_walls(doc, drag.from);
    let moved_paths = moved_group_paths(doc, &group, drag.from, drag.to);
    let lines: Vec<Curve> = moved_paths
        .iter()
        .filter_map(|(_, path)| Curve::polyline(path.clone(), false).ok())
        .collect();
    // The walls and their doors, built as the release will build them.
    let bodies = builder::preview_moved(doc, &group, &moved_paths);
    (lines, bodies)
}

/// Each of the walls `group` with a path, with its path as a drag of the corner `from` to `to`
/// moves it, in the order of `group`.
fn moved_group_paths(
    doc: &Document,
    group: &[u64],
    from: Point,
    to: Point,
) -> Vec<(u64, Vec<Point>)> {
    let mut moved_paths = Vec::new();
    for &wall in group {
        let Some(path) = doc
            .opo_object(wall)
            .and_then(|object| object.inputs.get(PATH).cloned())
        else {
            continue;
        };
        let mut moved = vec![path];
        move_corner(&mut moved, from, to);
        moved_paths.push((wall, moved.remove(0)));
    }
    moved_paths
}

/// How many doors would no longer fit the walls a drag moves, each on its path as the drag moves
/// it: the same check WallSetPath makes. It is read before the drag is committed. A commit places
/// each door again on the new path (clamped inside its ends), so only the place a door has before
/// the drag says where it stands against the new path.
pub(crate) fn doors_off_drag(doc: &Document, drag: &CornerDrag) -> usize {
    let unit = doc.state().unit.millimetres();
    let group = joined_walls(doc, drag.from);
    moved_group_paths(doc, &group, drag.from, drag.to)
        .iter()
        .map(|(wall, path)| doors_not_fitting(doc, *wall, path, unit).len())
        .sum()
}

/// A corner being dragged. The model is changed only when the drag is committed, so Esc (cancel)
/// leaves it as it was and makes no undo step.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CornerDrag {
    /// The slab whose corner it is; `None` for a corner of walls.
    pub(crate) owner: Option<u64>,
    /// Where the corner was when the drag began.
    pub(crate) from: Point,
    /// Where the corner is now.
    pub(crate) to: Point,
}

impl CornerDrag {
    /// A drag of the corner at `from`, not yet moved.
    pub(crate) fn start(from: Point) -> Self {
        Self {
            owner: None,
            from,
            to: from,
        }
    }

    /// Moves the dragged corner to `to`.
    pub(crate) fn drag_to(&mut self, to: Point) {
        self.to = to;
    }

    /// Ends the drag: the corner moves in the model, as one undo step.
    pub(crate) fn commit(self, doc: &mut Document) -> usize {
        match self.owner {
            Some(owner) => usize::from(slab_edit::move_corner(doc, owner, self.from, self.to)),
            None => move_corner_in_doc(doc, self.from, self.to),
        }
    }

    /// Esc: the drag ends and the model is left as it was.
    pub(crate) fn cancel(self) {}
}

/// How far from a door's place along its wall its arrows sit, in the model's unit.
const ARROW_OFFSET: f64 = 300.0;

/// The walls' corners and the doors' arrows, on screen, with what they are.
impl Curva {
    /// The corners of the selected walls and slabs as screen points in the pane, each with the
    /// slab it belongs to, if it is a slab's.
    fn selected_corners(&self, pane: usize, size: [f64; 2]) -> Vec<(Grip, [f64; 2])> {
        let camera = self.panes[pane].camera;
        // Nothing selected is the usual case, and then no wall need be looked for.
        let selected: HashSet<u64> = self.doc.selection().into_iter().collect();
        if selected.is_empty() {
            return Vec::new();
        }
        walls(&self.doc)
            .into_iter()
            .filter(|wall| selected.contains(wall))
            .flat_map(|wall| corners(&self.doc, wall))
            .map(|at| (None, at))
            .chain(
                slab_edit::selected_corners(&self.doc)
                    .into_iter()
                    .map(|(slab, at)| (Some(slab), at)),
            )
            .filter_map(|grip| camera.project(grip.1, size).map(|s| (grip, s)))
            .collect()
    }

    /// The arrows of the selected doors: the hinge and the swing, on screen.
    fn door_arrows(&self, pane: usize, size: [f64; 2]) -> Vec<(u64, DoorSide, [f64; 2])> {
        let camera = self.panes[pane].camera;
        let selected: HashSet<u64> = self.doc.selection().into_iter().collect();
        let mut arrows = Vec::new();
        // One pass over the objects, not one search of them for each selected id.
        let objects = self.doc.state().objects.iter();
        for entry in objects.filter(|o| selected.contains(&o.id)) {
            let door = entry.id;
            let Shape::Opo(object) = &entry.shape else {
                continue;
            };
            let Some(host) = object.host.filter(|_| is_opening(&object.opo_type)) else {
                continue;
            };
            let ends = corners(&self.doc, host.wall);
            let [start, end] = ends[..] else {
                continue;
            };
            let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
            let length = dx.hypot(dy);
            if length <= 0.0 {
                continue;
            }
            let (ux, uy) = (dx / length, dy / length);
            let centre = [
                start[0] + ux * host.distance,
                start[1] + uy * host.distance,
                start[2],
            ];
            let (nx, ny) = (-uy * ARROW_OFFSET, ux * ARROW_OFFSET);
            for (side, sign) in [(DoorSide::Hinge, -1.0), (DoorSide::Swing, 1.0)] {
                let at = [centre[0] + sign * nx, centre[1] + sign * ny, centre[2]];
                if let Some(s) = camera.project(at, size) {
                    arrows.push((door, side, s));
                }
            }
        }
        arrows
    }

    /// Paints the selected walls' corners as grips, and the selected doors' arrows.
    pub(crate) fn paint_wall_edit(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let corners: Vec<[f64; 2]> = self
            .selected_corners(pane, size)
            .into_iter()
            .map(|(_, s)| s)
            .collect();
        let arrows: Vec<[f64; 2]> = self
            .door_arrows(pane, size)
            .into_iter()
            .map(|(_, _, s)| s)
            .collect();
        Curva::paint_wall_marks(ui, rect, &corners, &arrows);
    }

    /// The selected wall corner nearest a screen point, within reach.
    fn corner_at(&self, pane: usize, at: [f64; 2], size: [f64; 2]) -> Option<Grip> {
        nearest(self.selected_corners(pane, size).into_iter(), at)
    }

    /// The door arrow nearest a screen point, within reach.
    fn arrow_at(&self, pane: usize, at: [f64; 2], size: [f64; 2]) -> Option<(u64, DoorSide)> {
        nearest(
            self.door_arrows(pane, size)
                .into_iter()
                .map(|(door, side, s)| ((door, side), s)),
            at,
        )
    }

    /// Where the pointer puts a corner in a drag: an object snap in reach (not onto the dragged object
    /// itself), else the plane under the pointer with Ortho from the held corner and grid snap, as
    /// drawing does. Alt turns the snaps off and Shift flips Ortho, for the moment.
    fn point_under(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        pane: usize,
        size: [f64; 2],
        drag: &CornerDrag,
    ) -> Option<Point> {
        let pos = ui.input(|i| i.pointer.interact_pos())?;
        let local = pos - response.rect.min;
        let view = &self.panes[pane];
        let level = CPlane {
            origin: [0.0, 0.0, drag.from[2]],
            ..CPlane::WORLD_XY
        };
        let cursor = [f64::from(local.x), f64::from(local.y)];
        let (shift, alt, ctrl) =
            ui.input(|i| (i.modifiers.shift, i.modifiers.alt, i.modifiers.ctrl));
        let rises = may_rise(&self.doc, drag);
        if ctrl && rises {
            // Ctrl runs a railing point up and down its vertical, as a height does in the drawing
            // commands. A wall's or slab's corner stays level, so there Ctrl does nothing.
            return view
                .camera
                .line_point(cursor, size, drag.from, [0.0, 0.0, 1.0]);
        }
        let hit = (!alt)
            .then(|| self.snap_for_corner(pane, cursor, size, &level))
            .flatten();
        let plane = view.camera.plane_point(cursor, size, &level).map(|at| {
            constrained(
                &level,
                at,
                Some(drag.from),
                self.ortho != shift,
                self.grid_snap,
            )
        });
        landing(
            hit,
            plane,
            &dragged_lines(&self.doc, drag),
            drag.from,
            rises,
        )
    }

    /// The object snap under the cursor in a pane, on the drag's level, as the drawing commands take it.
    fn snap_for_corner(
        &self,
        pane: usize,
        cursor: [f64; 2],
        size: [f64; 2],
        level: &CPlane,
    ) -> Option<Point> {
        let view = &self.panes[pane];
        let set = SnapSet {
            visible_only: !matches!(view.display, DisplayMode::Wireframe | DisplayMode::Ghosted),
            ..self.snaps
        };
        let hit = self.outlines.snap(&view.camera, cursor, size, &set, None)?;
        Some(if set.project {
            aiming::onto(level, hit.point)
        } else {
            hit.point
        })
    }

    /// Wall editing in a pane: a press on a corner starts a drag that ends in a commit; Esc
    /// cancels it; a click on an arrow flips its side. Returns true when it took the event.
    pub(crate) fn wall_edit_gesture(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if let Some(mut drag) = self.corner_drag.take() {
            if escape {
                drag.cancel();
                return true;
            }
            if let Some(at) = self.point_under(ui, response, pane, size, &drag) {
                drag.drag_to(at);
            }
            if response.drag_stopped() {
                let walls = joined_walls(&self.doc, drag.from);
                // A door the new ends leave off its wall stays where it was, and the line says so.
                let off = doors_off_drag(&self.doc, &drag);
                drag.commit(&mut self.doc);
                if off > 0 {
                    let key = if off == 1 {
                        "warn.door_off_wall.one"
                    } else {
                        "warn.door_off_wall"
                    };
                    let said = self.text.render(&Message::with(key, vec![off.to_string()]));
                    self.processor.note(said);
                }
                // Solids a wall keeps stay where they were drawn when its path moves; the line says
                // which no longer touch it (the same count the WallSetPath line gives).
                let unit = self.doc.state().unit.millimetres();
                let solids_off: usize = walls
                    .iter()
                    .filter_map(|&wall| {
                        let path = self.doc.opo_object(wall)?.inputs.get(PATH)?.clone();
                        Some(curva_architecture::solids::added_off_path(
                            &self.doc, wall, &path, unit,
                        ))
                    })
                    .sum();
                if solids_off > 0 {
                    let said = self.text.render(&Message::with(
                        "warn.solids_off_wall",
                        vec![solids_off.to_string()],
                    ));
                    self.processor.note(said);
                }
            } else {
                self.corner_drag = Some(drag);
            }
            return true;
        }
        let press = ui.input(|i| i.pointer.press_origin());
        let local = |p: egui::Pos2| {
            let l = p - response.rect.min;
            [f64::from(l.x), f64::from(l.y)]
        };
        if response.drag_started()
            && let Some((owner, corner)) = press.and_then(|p| self.corner_at(pane, local(p), size))
        {
            self.corner_drag = Some(CornerDrag {
                owner,
                ..CornerDrag::start(corner)
            });
            return true;
        }
        if response.clicked()
            && let Some((door, side)) = response
                .interact_pointer_pos()
                .and_then(|p| self.arrow_at(pane, local(p), size))
        {
            flip_door(&mut self.doc, door, side);
            return true;
        }
        false
    }
}

/// The item whose screen point is nearest `at`, if it is within the pick reach.
fn nearest<T>(items: impl Iterator<Item = (T, [f64; 2])>, at: [f64; 2]) -> Option<T> {
    items
        .map(|(item, s)| (item, (s[0] - at[0]).hypot(s[1] - at[1])))
        .filter(|(_, reach)| *reach <= crate::PICK_REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(item, _)| item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_document::opo::{Host, OpoObject};

    /// Two walls meeting at (5000, 0): one from the origin, one up to (5000, 4000).
    fn two_walls() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let a = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let b = doc.add_opo(
            OpoObject::new(WALL_TYPE)
                .with_input(PATH, vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]]),
        );
        (doc, a, b)
    }

    fn path(doc: &Document, wall: u64) -> Vec<Point> {
        doc.opo_object(wall).expect("a wall").inputs[PATH].clone()
    }

    /// Looking each object up by its id took about two seconds a frame on this many (#1190), and
    /// far longer in a test build; reading each where it stands takes milliseconds.
    #[test]
    fn the_walls_of_a_large_model_are_found_in_one_pass() {
        let (mut doc, a, b) = two_walls();
        for i in 0..60_000 {
            doc.add(Curve::Point {
                at: [f64::from(i), 0.0, 0.0],
            });
        }
        let started = std::time::Instant::now();
        assert_eq!(walls(&doc), vec![a, b]);
        let taken = started.elapsed();
        assert!(taken.as_secs_f64() < 2.0, "{taken:?}");
    }

    #[test]
    fn a_corner_drag_moves_both_joined_walls_as_one_undo_step() {
        let (mut doc, a, b) = two_walls();
        let mark = doc.undo_mark();
        let mut drag = CornerDrag::start([5000.0, 0.0, 0.0]);
        drag.drag_to([5500.0, 0.0, 0.0]);
        assert_eq!(drag.commit(&mut doc), 2, "both walls at the corner");
        assert_eq!(path(&doc, a), vec![[0.0, 0.0, 0.0], [5500.0, 0.0, 0.0]]);
        assert_eq!(
            path(&doc, b),
            vec![[5500.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]]
        );
        assert_eq!(doc.undo_mark(), mark + 1, "one undo step for the drag");
        assert!(doc.undo());
        assert_eq!(path(&doc, a), vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        assert_eq!(
            path(&doc, b),
            vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]]
        );
    }

    #[test]
    fn during_a_drag_the_preview_holds_the_moved_walls_and_the_model_is_unchanged() {
        let (doc, _, _) = two_walls();
        let before = doc.state().clone();
        let mut drag = CornerDrag::start([5000.0, 0.0, 0.0]);
        drag.drag_to([5500.0, 0.0, 0.0]);
        let (curves, bodies) = drag_preview(&doc, Some(&drag));
        assert!(!curves.is_empty(), "the walls' lines are previewed");
        assert!(!bodies.is_empty(), "and their solids, ghosted");
        assert!(
            curves.iter().any(|c| c
                .control_points()
                .unwrap_or_default()
                .contains(&[5500.0, 0.0, 0.0])),
            "the moved corner is in the preview"
        );
        assert!(
            *doc.state() == before,
            "the model is untouched while dragging"
        );
    }

    #[test]
    fn after_release_or_esc_no_preview_is_left_behind() {
        let (mut doc, _, _) = two_walls();
        let mut drag = CornerDrag::start([5000.0, 0.0, 0.0]);
        drag.drag_to([5500.0, 0.0, 0.0]);
        assert!(!drag_preview(&doc, Some(&drag)).0.is_empty());
        drag.commit(&mut doc);
        let (curves, bodies) = drag_preview(&doc, None);
        assert!(
            curves.is_empty() && bodies.is_empty(),
            "after release: no preview"
        );

        let mut drag = CornerDrag::start([5000.0, 0.0, 0.0]);
        drag.drag_to([5500.0, 0.0, 0.0]);
        drag.cancel();
        let (curves, bodies) = drag_preview(&doc, None);
        assert!(
            curves.is_empty() && bodies.is_empty(),
            "after Esc: no preview"
        );
    }
    #[test]
    fn esc_during_a_corner_drag_leaves_the_model_unchanged() {
        let (doc, _, _) = two_walls();
        let before = doc.state().clone();
        let mark = doc.undo_mark();
        let mut drag = CornerDrag::start([5000.0, 0.0, 0.0]);
        drag.drag_to([5500.0, 0.0, 0.0]);
        drag.cancel();
        assert!(*doc.state() == before, "the model is as it was");
        assert_eq!(doc.undo_mark(), mark, "and no undo step was made");
    }

    #[test]
    fn a_hosted_door_stays_in_its_wall_when_a_corner_moves() {
        let (mut doc, a, _) = two_walls();
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(a, 2500.0)));
        let mut drag = CornerDrag::start([5000.0, 0.0, 0.0]);
        drag.drag_to([5500.0, 0.0, 0.0]);
        drag.commit(&mut doc);
        let host = doc
            .opo_object(door)
            .and_then(|o| o.host)
            .expect("still hosted");
        assert_eq!((host.wall, host.distance), (a, 2500.0));
        assert!(doc.hosted_by(a).contains(&door));
    }

    #[test]
    fn the_preview_with_doors_is_what_the_release_builds() {
        let (mut doc, a, b) = two_walls();
        doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(a, 2000.0)));
        doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(b, 1500.0)));
        let mut drag = CornerDrag::start([5000.0, 0.0, 0.0]);
        drag.drag_to([5500.0, 0.0, 0.0]);
        let (_, preview) = drag_preview(&doc, Some(&drag));
        let previewed: f64 = preview
            .iter()
            .map(|body| body.volume().expect("a volume"))
            .sum();
        drag.commit(&mut doc);
        // An object whose copy is kept under a key another object built takes that copy.
        let rebuilt = builder::rebuild(&doc, &[a, b]);
        let volume = |shapes: &[curva_document::Shape]| -> f64 {
            shapes
                .iter()
                .filter_map(|shape| match shape {
                    curva_document::Shape::Body(body) => Some(body.volume().expect("a volume")),
                    _ => None,
                })
                .sum()
        };
        let kept: std::collections::HashMap<String, f64> = rebuilt
            .iter()
            .filter_map(|r| r.shapes.as_deref().map(|s| (r.key.clone(), volume(s))))
            .collect();
        let released: f64 = rebuilt
            .iter()
            .map(|r| match &r.shapes {
                Some(shapes) => volume(shapes),
                None => kept.get(&r.key).copied().unwrap_or_else(|| {
                    // Kept by the document before this rebuild: read the copy it keeps.
                    doc.state()
                        .blocks
                        .iter()
                        .find(|d| d.opo.as_deref() == Some(r.key.as_str()))
                        .map(|d| {
                            let shapes: Vec<curva_document::Shape> =
                                d.objects.iter().map(|o| o.shape.clone()).collect();
                            volume(&shapes)
                        })
                        .unwrap_or(0.0)
                }),
            })
            .sum();
        assert!(previewed > 0.0, "the preview has solids");
        assert!(
            (previewed - released).abs() <= 1e-6 * released,
            "the preview ({previewed}) is what the release builds ({released}), doors and all"
        );
    }

    #[test]
    fn each_door_arrow_flips_one_side_as_one_undo_step() {
        let (mut doc, a, _) = two_walls();
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(a, 2500.0)));
        let host = |doc: &Document| doc.opo_object(door).and_then(|o| o.host).expect("a host");
        let mark = doc.undo_mark();
        assert!(flip_door(&mut doc, door, DoorSide::Hinge));
        assert!(host(&doc).hinge_flipped && !host(&doc).swing_flipped);
        assert_eq!(doc.undo_mark(), mark + 1);
        assert!(flip_door(&mut doc, door, DoorSide::Swing));
        assert!(host(&doc).hinge_flipped && host(&doc).swing_flipped);
        assert_eq!(doc.undo_mark(), mark + 2);
        assert!(doc.undo());
        assert!(host(&doc).hinge_flipped && !host(&doc).swing_flipped);
        assert!(doc.undo());
        assert!(!host(&doc).hinge_flipped);
    }

    #[test]
    fn an_arrow_on_a_wall_is_refused() {
        let (mut doc, a, _) = two_walls();
        assert!(!flip_door(&mut doc, a, DoorSide::Hinge));
    }

    #[test]
    fn a_drag_off_a_door_counts_it_and_keeps_the_door_where_it_was() {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 2000.0)));
        // 1 m: the door at 2 m is past the new end, so it is off the wall; it is not moved.
        let mut drag = CornerDrag::start([5000.0, 0.0, 0.0]);
        drag.drag_to([1000.0, 0.0, 0.0]);
        assert_eq!(doors_off_drag(&doc, &drag), 1, "1 m");
        drag.commit(&mut doc);
        let host = doc.opo_object(door).and_then(|o| o.host).expect("hosted");
        assert_eq!(host.distance, 2000.0, "the door keeps its distance");
        // 0.5 m: still off, still one.
        let mut drag = CornerDrag::start([1000.0, 0.0, 0.0]);
        drag.drag_to([500.0, 0.0, 0.0]);
        assert_eq!(doors_off_drag(&doc, &drag), 1, "0.5 m");
        drag.commit(&mut doc);
        // Back to 5 m: the door fits again, and nothing is said.
        let mut drag = CornerDrag::start([500.0, 0.0, 0.0]);
        drag.drag_to([5000.0, 0.0, 0.0]);
        assert_eq!(doors_off_drag(&doc, &drag), 0, "back to 5 m");
    }

    #[test]
    fn the_drag_warning_places_each_door_on_the_new_path_from_where_it_stands() {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let near = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
        let far = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 4000.0)));
        // The corner comes in to 3 m: the door at 1 m is still on the path, the one at 4 m is past
        // its end, so only that one is counted.
        let mut drag = CornerDrag::start([5000.0, 0.0, 0.0]);
        drag.drag_to([3000.0, 0.0, 0.0]);
        let unit = doc.state().unit.millimetres();
        let moved = moved_group_paths(&doc, &[wall], drag.from, drag.to);
        assert_eq!(doors_not_fitting(&doc, wall, &moved[0].1, unit), vec![far]);
        assert_eq!(doors_off_drag(&doc, &drag), 1);
        // A corner that stays out keeps both doors on the path: nothing is counted.
        let mut drag = CornerDrag::start([5000.0, 0.0, 0.0]);
        drag.drag_to([5500.0, 0.0, 0.0]);
        assert_eq!(doors_off_drag(&doc, &drag), 0, "both still on the path");
        assert!(!doors_not_fitting(&doc, wall, &moved[0].1, unit).contains(&near));
    }
}

/// How close a point must be to a dragged object's line to count as on it, in the model's unit.
const ON_LINE: f64 = 1.0;

/// Where a corner drag lands: the snapped point when it is not on the dragged object's own lines or
/// at the corner held, otherwise the plane point.
fn landing(
    hit: Option<Point>,
    plane: Option<Point>,
    dragged: &[Vec<Point>],
    held: Point,
    rises: bool,
) -> Option<Point> {
    // A point of a wall or slab stays at the height of the corner it holds, so a snap at another
    // height takes only its x and y.
    let level = |at: Point| if rises { at } else { [at[0], at[1], held[2]] };
    match hit.map(level) {
        Some(at) if !on_lines(at, dragged) && curva_kernel::gap(at, held) >= ON_LINE => Some(at),
        _ => plane,
    }
}

/// Whether a corner drag may change its point's height: only a railing's, whose path may rise and
/// fall. A wall's path and a slab's outline stay level.
fn may_rise(doc: &Document, drag: &CornerDrag) -> bool {
    drag.owner
        .is_some_and(|owner| is_railing(doc.opo_object(owner)))
}

/// Whether an object is a railing, whose library type starts with `railing`.
fn is_railing(object: Option<&curva_document::opo::OpoObject>) -> bool {
    object.is_some_and(|o| o.opo_type.starts_with("railing"))
}

/// Whether a point lies on one of the lines: on a segment, or at one of the points of a line.
fn on_lines(at: Point, lines: &[Vec<Point>]) -> bool {
    lines.iter().any(|line| {
        line.iter().any(|&p| curva_kernel::gap(at, p) < ON_LINE)
            || line
                .windows(2)
                .any(|pair| distance_to_segment(at, pair[0], pair[1]) < ON_LINE)
    })
}

/// The distance from a point to the segment between two points.
fn distance_to_segment(at: Point, a: Point, b: Point) -> f64 {
    let ab: Point = std::array::from_fn(|i| b[i] - a[i]);
    let ap: Point = std::array::from_fn(|i| at[i] - a[i]);
    let length_sq: f64 = ab.iter().map(|v| v * v).sum();
    let t = if length_sq > 0.0 {
        (ap.iter().zip(&ab).map(|(p, v)| p * v).sum::<f64>() / length_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    curva_kernel::gap(at, std::array::from_fn(|i| a[i] + ab[i] * t))
}

/// The lines of the object a corner drag moves: a slab's or railing's inputs, or the paths of the
/// walls joined at the corner. The drag takes no snap from these.
fn dragged_lines(doc: &Document, drag: &CornerDrag) -> Vec<Vec<Point>> {
    match drag.owner {
        Some(owner) => doc
            .opo_object(owner)
            .map(|object| object.inputs.values().cloned().collect())
            .unwrap_or_default(),
        None => joined_walls(doc, drag.from)
            .into_iter()
            .filter_map(|wall| doc.opo_object(wall)?.inputs.get(PATH).cloned())
            .collect(),
    }
}

#[cfg(test)]
mod snap_tests {
    use super::*;

    #[test]
    fn a_snap_to_another_walls_end_lands_exactly_on_it() {
        let held = [0.0, 0.0, 0.0];
        let own = vec![vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]];
        let end = [5000.0, 3000.0, 0.0];
        assert_eq!(
            landing(Some(end), Some([4990.0, 2990.0, 0.0]), &own, held, true),
            Some(end)
        );
    }

    #[test]
    fn a_snap_onto_the_dragged_wall_itself_is_not_taken() {
        let held = [0.0, 0.0, 0.0];
        let own = vec![vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]];
        let plane = [2000.0, 500.0, 0.0];
        assert_eq!(
            landing(Some([2000.0, 0.0, 0.0]), Some(plane), &own, held, true),
            Some(plane)
        );
    }

    #[test]
    fn no_snap_in_reach_gives_the_plane_point() {
        let plane = [100.0, 200.0, 0.0];
        assert_eq!(landing(None, Some(plane), &[], [0.0; 3], true), Some(plane));
    }
}

#[cfg(test)]
mod undo_tests {
    use super::*;
    use curva_document::opo::OpoObject;

    #[test]
    fn a_corner_drag_is_one_undo_step() {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]),
        );
        let drag = CornerDrag {
            owner: None,
            from: [0.0, 0.0, 0.0],
            to: [0.0, 1000.0, 0.0],
        };
        assert_eq!(drag.commit(&mut doc), 1);
        let path = &doc.opo_object(wall).expect("the wall").inputs[PATH];
        assert_eq!(path[0], [0.0, 1000.0, 0.0]);
        doc.undo();
        let path = &doc.opo_object(wall).expect("the wall").inputs[PATH];
        assert_eq!(path[0], [0.0, 0.0, 0.0]);
    }
}
