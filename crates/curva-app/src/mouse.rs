//! The mouse in the viewports: clicks, selection boxes, sketching, aiming with snaps and guides,
//! and the clipboard keys.

use crate::*;

/// What the mouse is in the middle of in the viewports.
#[derive(Default)]
pub(crate) struct MouseState {
    /// While Sketch draws with the button held: where the last point was fed, and how many.
    pub(crate) sketch_stroke: Option<(egui::Pos2, usize)>,
    /// Snap points held by resting on them, which send out guidelines, as Rhino's SmartTrack.
    pub(crate) held: Vec<Point>,
    /// The snap point the pointer rests on, since when, and whether resting there has acted.
    pub(crate) resting: Option<(Point, f64, bool)>,
    /// Rhino's selection menu, while a click over several objects asks which one (#530).
    pub(crate) choosing: Option<crate::selection_menu::Choosing>,
    /// The menu of the object or the view under the pointer, while it is open.
    pub(crate) object_menu: Option<crate::object_menu::ObjectMenu>,
    /// Whether the right button now held, or just let go, opened that menu: it is then not Enter
    /// and moves no view.
    pub(crate) held_for_menu: bool,
    /// Tab stepping through the objects under the pointer, as the last press left it (#1005).
    pub(crate) stepping: Option<crate::selection_menu::Stepping>,
    /// The viewport the pointer was over at the last frame, for keys read before the viewports.
    pub(crate) over: Option<usize>,
    /// The objects whose edges or faces are picked, each with the copy of it they were picked
    /// on: when one changes, its numbered edges and faces may no longer be the same ones.
    pub(crate) parts_on: Vec<(u64, curva_kernel::Body)>,
    /// The mesh or SubD part the last click on parts took: a double-click takes an edge's loop
    /// only when both its clicks took the same edge (#333).
    pub(crate) last_part_click: Option<curva_document::MeshPick>,
}

pub(crate) use crate::gestures::LeftGestures;

/// The selection after a click or box, as in Rhino: Ctrl removes what was hit, Shift adds it,
/// and with neither it replaces the selection. Ctrl wins if both are held, as it loses nothing.
pub(crate) fn combined_selection<T: PartialEq>(
    current: Vec<T>,
    hits: Vec<T>,
    add: bool,
    remove: bool,
) -> Vec<T> {
    if remove {
        return current
            .into_iter()
            .filter(|id| !hits.contains(id))
            .collect();
    }
    let mut chosen = if add { current } else { Vec::new() };
    for hit in hits {
        if !chosen.contains(&hit) {
            chosen.push(hit);
        }
    }
    chosen
}

/// Whether a click adds to what is picked: Shift always does, and so does any click while a command
/// asks for objects, as Rhino's select prompts do. With no command asking, a plain click starts
/// afresh.
pub(crate) fn click_adds(shift: bool, asking_objects: bool) -> bool {
    shift || asking_objects
}

/// Whether a press that moved from one place to another counts as a drag, not a click.
pub(crate) fn is_box_drag(from: egui::Pos2, to: egui::Pos2) -> bool {
    (to - from).abs().max_elem() >= BOX_MIN_DRAG
}

/// The small label beside the pointer saying what a step measures there, as a dimension's.
pub(crate) fn paint_cursor_tag(ui: &egui::Ui, pointer: egui::Pos2, text: &str) {
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::NULL.with("cursor tag"),
    ));
    let place = (pointer + ui_kit::POINTER_LABEL, egui::Align2::LEFT_TOP);
    let colour = ui_kit::colours::text();
    ui_kit::number_pill(&painter, place, text, ui_kit::small_font(), colour);
}

/// The selection box: solid for a window, dashed for a crossing box, as in Rhino. Dragged
/// rightwards it is a window, unless `mode` says which it is whichever way it is dragged, as
/// while SelWindow or SelCrossing asks.
pub(crate) fn paint_selection_box(
    ui: &egui::Ui,
    viewport: egui::Rect,
    from: egui::Pos2,
    to: egui::Pos2,
    mode: Option<curva_commands::BoxMode>,
) {
    let painter = ui.painter_at(viewport);
    let area = egui::Rect::from_two_pos(from, to);
    painter.rect_filled(area, 0.0, theme::SELECTION_BOX_FILL);
    let stroke = egui::Stroke::new(1.0, theme::SELECTION_BOX_EDGE);
    let edge = vec![
        area.left_top(),
        area.right_top(),
        area.right_bottom(),
        area.left_bottom(),
        area.left_top(),
    ];
    let window = mode.map_or(to.x >= from.x, |mode| {
        mode == curva_commands::BoxMode::Window
    });
    if window {
        painter.add(egui::Shape::line(edge, stroke));
    } else {
        painter.add(egui::Shape::dashed_line(&edge, stroke, 6.0, 4.0));
    }
}

/// What decides where a cursor position lands for the point a command asks for.
pub(crate) struct Aiming<'a> {
    pub(crate) outlines: &'a Outlines,
    pub(crate) request: &'a curva_commands::Request,
    pub(crate) camera: &'a Camera,
    pub(crate) plane: &'a CPlane,
    pub(crate) display: DisplayMode,
    pub(crate) snaps: SnapSet,
    /// The snap on the plan page under the cursor, if the viewport shows a plan; the 3D snaps come after.
    pub(crate) page: Option<SnapHit>,
    pub(crate) guides: curva_viewport::Guides,
    pub(crate) ortho: bool,
    /// Rhino's Planar: the pointer stays level with the last point.
    pub(crate) planar: bool,
    pub(crate) grid_snap: bool,
    /// Shift held on a two-corner step: the corners make a square.
    pub(crate) square: bool,
    /// Alt held: no object snaps for the moment.
    pub(crate) snaps_off: bool,
    /// The objects the pane hides by its own layers, sorted; the snap skips them.
    pub(crate) hidden: &'a [u64],
    pub(crate) screen: [f64; 2],
    pub(crate) size: [f64; 2],
}

/// Where a cursor position lands for the point being asked for: an object snap if one is in reach
/// (in a shaded view only one that can be seen), then the held points' guidelines, then a height
/// along its line, otherwise the viewport's plane with ortho and grid snap applied.
pub(crate) fn aim_at(aiming: &Aiming<'_>) -> Option<(Point, Option<SnapHit>)> {
    let Aiming {
        outlines,
        request,
        camera,
        plane,
        screen,
        size,
        hidden,
        ..
    } = *aiming;
    if request.kind == Kind::PickPart {
        let on = outlines.pick_point(camera, screen, size, PICK_REACH)?;
        return Some((on, None));
    }
    let base = request.preview.last().copied().or(request.from);
    if !aiming.snaps_off {
        let (set, drawing, guides) = aiming::snaps_for(request, aiming.snaps);
        let set = SnapSet {
            // Shaded, hidden and technical views hide what is behind faces; ghosted and wireframe
            // show it all.
            visible_only: !matches!(
                aiming.display,
                DisplayMode::Wireframe | DisplayMode::Ghosted
            ),
            ..set
        };
        let hit = aiming
            .page
            .or_else(|| outlines.snap_hiding(camera, screen, size, &set, base, drawing, hidden))
            .or_else(|| {
                guides
                    .then(|| outlines.guide_snap(camera, screen, size, &aiming.guides))
                    .flatten()
            });
        if let Some(mut hit) = hit {
            // Rhino's Project: the snapped point moves straight onto the construction plane.
            if set.project {
                hit.point = aiming::onto(plane, hit.point);
            }
            return Some((hit.point, Some(hit)));
        }
    }
    // A height or extrusion follows the pointer along its line, as in Rhino.
    if let Some((origin, direction)) = request.along {
        return camera
            .line_point(screen, size, origin, direction)
            .map(|at| (at, None));
    }
    // With Planar on, the pointer moves on a plane level with the last point, as in Rhino.
    let level = match base.filter(|_| aiming.planar) {
        Some(base) => aiming::level_with(plane, base),
        None => *plane,
    };
    let cursor = camera.plane_point(screen, size, &level)?;
    let at = constrained(&level, cursor, base, aiming.ortho, aiming.grid_snap);
    Some((
        match base.filter(|_| aiming.square) {
            Some(base) => aiming::squared(plane, base, at),
            None => at,
        },
        None,
    ))
}

/// The window's Copy, Cut and Paste events that are Curva's to act on, taken out of `events`:
/// copy and cut while objects are selected, and a paste of the mark Curva's own copy left on
/// the system clipboard. Anything else stays for the command line.
pub(crate) fn clipboard_requests(
    events: &mut Vec<egui::Event>,
    anything_selected: bool,
) -> (bool, bool, bool) {
    let (mut copy, mut cut, mut paste) = (false, false, false);
    events.retain(|event| match event {
        egui::Event::Copy if anything_selected => {
            copy = true;
            false
        }
        egui::Event::Cut if anything_selected => {
            cut = true;
            false
        }
        egui::Event::Paste(text) if text == CLIPBOARD_MARK => {
            paste = true;
            false
        }
        _ => true,
    });
    (copy, cut, paste)
}

/// How a click or a box pick in a viewport is read: its view, its corner on screen, its size,
/// and whether Shift adds to the selection or Ctrl takes away from it.
pub(crate) struct Picking {
    pub(crate) camera: Camera,
    pub(crate) origin: egui::Pos2,
    pub(crate) size: [f64; 2],
    pub(crate) shift: bool,
    pub(crate) remove: bool,
    /// Ctrl and Shift held together: parts of objects are picked, as in Rhino (#485).
    pub(crate) parts: bool,
    /// How the view draws, which says whether a crossing box also takes objects by the faces
    /// it touches, as Rhino 8 does in Shaded and not in Wireframe.
    pub(crate) style: curva_viewport::Style,
    /// The objects this pane hides by its own layers; a pick never finds them (`pane_hidden`).
    pub(crate) hidden: std::sync::Arc<Vec<u64>>,
    /// The viewport the pick is made in, which says which plan page it picks on.
    pub(crate) pane: usize,
}

impl Picking {
    /// A point on screen in the viewport's own pixels.
    pub(crate) fn local(&self, position: egui::Pos2) -> [f64; 2] {
        let offset = position - self.origin;
        [f64::from(offset.x), f64::from(offset.y)]
    }
}

impl Curva {
    /// The held points and their guidelines on a viewport's plane: along its X and Y, and at
    /// 45° unless ortho is on (Shift flipping it for the moment).
    pub(crate) fn guides(&self, pane: usize, shift: bool) -> curva_viewport::Guides {
        let plane = self.panes[pane].plane;
        curva_viewport::Guides {
            held: self.mouse.held.clone(),
            axes: [plane.x, plane.y],
            diagonals: self.ortho == shift,
        }
    }

    /// Holds a snap point the pointer has rested on for a moment, or lets it go if it was held,
    /// as Rhino's SmartTrack does. Everything held is let go when no command is asking for a
    /// point.
    pub(crate) fn rest_on(&mut self, ctx: &egui::Context, hit: Option<SnapHit>) {
        if !self.takes_position() {
            self.mouse.held.clear();
            self.mouse.resting = None;
            return;
        }
        let holdable = hit.filter(|hit| {
            matches!(
                hit.kind,
                SnapKind::End | SnapKind::Mid | SnapKind::Center | SnapKind::Intersection
            )
        });
        let Some(hit) = holdable else {
            self.mouse.resting = None;
            return;
        };
        let now = ctx.input(|input| input.time);
        match &mut self.mouse.resting {
            Some((point, since, acted)) if *point == hit.point => {
                if !*acted && now - *since >= HOLD_AFTER {
                    *acted = true;
                    let mut guides = curva_viewport::Guides {
                        held: std::mem::take(&mut self.mouse.held),
                        ..curva_viewport::Guides::default()
                    };
                    guides.toggle(hit.point);
                    self.mouse.held = guides.held;
                } else if !*acted {
                    // Come back when the rest is long enough, even if the mouse stays still.
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(HOLD_AFTER));
                }
            }
            _ => {
                self.mouse.resting = Some((hit.point, now, false));
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(HOLD_AFTER));
            }
        }
    }

    /// The held points and their guidelines, dashed and see-through in the accent orange.
    pub(crate) fn paint_guides(
        &self,
        ui: &egui::Ui,
        pane: usize,
        viewport: egui::Rect,
        size: [f64; 2],
    ) {
        if self.mouse.held.is_empty() {
            return;
        }
        let camera = &self.panes[pane].camera;
        let painter = ui.painter_at(viewport);
        let on_screen = |p: Point| {
            let origin = [f64::from(viewport.min.x), f64::from(viewport.min.y)];
            camera
                .project(p, size)
                .map(|at| [origin[0] + at[0], origin[1] + at[1]])
        };
        let faint = theme::ACCENT.gamma_multiply(0.45);
        let reach = camera.distance * 20.0;
        for (point, direction) in self.guides(pane, false).lines() {
            let end = |sign: f64| std::array::from_fn(|i| point[i] + direction[i] * reach * sign);
            if let (Some(a), Some(b)) = (on_screen(end(-1.0)), on_screen(end(1.0))) {
                let stroke = egui::Stroke::new(1.0, faint);
                if let Some(line) = screen_lines::in_view(viewport, [a, b]) {
                    painter.extend(egui::Shape::dashed_line(&line, stroke, 6.0, 4.0));
                }
            }
        }
        for point in &self.mouse.held {
            if let Some([x, y]) = on_screen(*point) {
                let at = egui::pos2(x as f32, y as f32);
                painter.circle_filled(at, 3.5, theme::ACCENT);
            }
        }
    }

    pub(crate) fn takes_position(&self) -> bool {
        self.processor.current_request().is_some_and(|request| {
            matches!(
                request.kind,
                Kind::Point | Kind::PointOrNumber | Kind::PickPart
            ) || (request.kind == Kind::Number && request.from.is_some())
        })
    }

    /// Where a cursor position in a viewport lands for the point being asked for: an object snap
    /// if one is in reach, otherwise the viewport's plane with ortho and grid snap applied. Shift
    /// flips ortho for the moment and Alt turns object snaps off for the moment, as in Rhino.
    pub(crate) fn aim(
        &self,
        ui: &egui::Ui,
        pane: usize,
        screen: [f64; 2],
        size: [f64; 2],
    ) -> Option<(Point, Option<SnapHit>)> {
        let (shift, alt) = ui.input(|input| (input.modifiers.shift, input.modifiers.alt));
        let request = self.processor.current_request()?;
        let view = &self.panes[pane];
        // The plan page's snap comes first, where the viewport shows a plan and Alt is not held.
        let page = if alt {
            None
        } else {
            let (set, _, _) = aiming::snaps_for(request, self.snaps);
            self.page_snap(pane, screen, size, &set)
        };
        let aimed = aim_at(&Aiming {
            outlines: &self.outlines,
            request,
            camera: &view.camera,
            plane: &view.plane,
            display: view.display,
            snaps: self.snaps,
            guides: self.guides(pane, shift),
            // On a rectangle's or box's opposite corner Shift makes it square (#524), where
            // Ortho would only flatten it; elsewhere Shift is Ortho for the moment, as in Rhino.
            ortho: self.ortho != (shift && !request.corner),
            planar: self.planar,
            square: shift && request.corner,
            grid_snap: self.grid_snap,
            snaps_off: alt,
            hidden: view.hidden.as_slice(),
            page,
            screen,
            size,
        });
        self.plan_floor(pane, aimed)
    }

    /// Sketch draws while the mouse button is held: a point each few pixels the pointer moves,
    /// and letting go ends the curve. Returns whether it took the mouse.
    pub(crate) fn sketch_mouse(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        let sketching = self
            .processor
            .current_request()
            .is_some_and(|request| request.prompt.key == "prompt.sketch.point");
        if !sketching {
            self.mouse.sketch_stroke = None;
            return false;
        }
        let (down, released, at) = ui.input(|input| {
            (
                input.pointer.primary_down(),
                input.pointer.primary_released(),
                input.pointer.latest_pos(),
            )
        });
        if released {
            if let Some((_, fed)) = self.mouse.sketch_stroke.take()
                && fed >= 2
            {
                self.processor.submit(&mut self.doc, "");
            }
            return true;
        }
        let Some(at) = at.filter(|p| response.rect.contains(*p)) else {
            return self.mouse.sketch_stroke.is_some();
        };
        if !down {
            return false;
        }
        let far_enough = self
            .mouse
            .sketch_stroke
            .is_none_or(|(last, _)| last.distance(at) >= SKETCH_STEP);
        if far_enough {
            let offset = at - response.rect.min;
            let local = [f64::from(offset.x), f64::from(offset.y)];
            if let Some((point, _)) = self.aim(ui, pane, local, size) {
                self.active = pane;
                self.processor.click(&mut self.doc, point);
                let fed = self.mouse.sketch_stroke.map_or(0, |(_, n)| n) + 1;
                self.mouse.sketch_stroke = Some((at, fed));
            }
        }
        true
    }

    /// Double-clicking a note edits it in place; a detail is worked in, and beside it left; a wall
    /// or door is selected, so its settings show in Properties. The caller lets go of the second
    /// press, so it is not left under way for a selection box to stretch from (#1003).
    fn object_double_click(
        &mut self,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if self.text_double_click(pane, response, size) {
            self.active = pane;
            return true;
        }
        self.sheet_double_click(pane, response, size) || self.opo_double_click(pane, response, size)
    }

    pub(crate) fn handle_mouse(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) {
        if self.object_double_click(pane, response, size) {
            self.panes[pane].gestures.drop_press();
            return;
        }
        // Dragging a wall corner, or clicking a door arrow, edits it in place (spec §4).
        if self.wall_edit_gesture(ui, pane, response, size) {
            return;
        }
        // Held still, the right button opens the menu of what is under it.
        if self.object_menu_press(ui, pane, response) {
            return;
        }
        // A right-click that does not move the view is Enter, as in Rhino (#697).
        if response.secondary_clicked() {
            self.enter_requested = true;
        }
        self.navigate(ui, pane, response, size);
        let in_title = |position: egui::Pos2| position.y < response.rect.top() + VIEW_TITLE_HEIGHT;
        if response.double_clicked()
            && self.sheets.open.is_none()
            && response.interact_pointer_pos().is_some_and(in_title)
        {
            self.alone_or_four(pane);
        }
        let events = ui.input(|input| input.events.clone());
        let on_viewport = |position: egui::Pos2| {
            response.rect.contains(position)
                && !in_title(position)
                && ui.ctx().layer_id_at(position) == Some(response.layer_id)
        };
        if self.pan_mouse(ui, pane, response, size)
            || self.gumball_mouse(ui, pane, response, size, &events)
            || self.sketch_mouse(ui, pane, response, size)
            || self.frames.rotate_hot
        {
            return;
        }
        let gestures = self.panes[pane].gestures.take(&events, on_viewport);
        // The keys held when the press began, not when the frame ends (#686).
        let keys = if gestures.is_empty() {
            ui.input(|input| input.modifiers)
        } else {
            self.panes[pane].gestures.pressed_with
        };
        let picking = Picking {
            hidden: self.panes[pane].hidden.clone(),
            camera: self.panes[pane].camera,
            origin: response.rect.min,
            size,
            shift: keys.shift,
            remove: keys.command,
            parts: self.picks_parts(keys),
            style: self.pane_style(pane),
            pane,
        };
        // Checked once, so the click that ends a command does not also change the selection.
        if self.takes_position() {
            self.answer_positions(ui, pane, &picking, gestures, size);
        } else {
            let double = ui.input(|i| {
                i.pointer
                    .button_double_clicked(egui::PointerButton::Primary)
            });
            self.route_picks(&picking, gestures, double);
        }
    }

    /// Each click to the step taking a position, where it was pressed, as that is where the user
    /// aimed; a box dragged where SelWindow and its kin ask answers them at once (#851). Stops once
    /// the command takes no more positions.
    fn answer_positions(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        picking: &Picking,
        gestures: Vec<(egui::Pos2, egui::Pos2)>,
        size: [f64; 2],
    ) {
        for (pressed, released) in gestures {
            if !self.takes_position() {
                break;
            }
            if self.answer_box(picking, pressed, released) {
                self.active = pane;
                continue;
            }
            if let Some((at, hit)) = self.aim(ui, pane, picking.local(pressed), size) {
                self.active = pane;
                self.share_work_plane();
                // The object and place the click snapped to, for a dimension to keep and
                // follow (#294); cleared once the click is handled.
                self.doc.set_pick_tie(hit.and_then(|hit| hit.tie));
                self.processor.click(&mut self.doc, at);
                self.doc.set_pick_tie(None);
            }
        }
    }

    /// Each click or box to what the moment asks for: parts of objects (Ctrl+Shift, or a command
    /// asking for mesh parts), faces or edges a command asks for, or else objects. When the
    /// frame's last click ends a `double` click, the parts picking is told of it (#333).
    fn route_picks(
        &mut self,
        picking: &Picking,
        gestures: Vec<(egui::Pos2, egui::Pos2)>,
        double: bool,
    ) {
        let wants = |kind: Kind| {
            self.processor
                .current_request()
                .is_some_and(|request| request.kind == kind)
        };
        let (wants_edges, wants_faces) = (wants(Kind::Edges), wants(Kind::Faces));
        let wants_parts = wants(Kind::MeshParts) || picking.parts;
        let last = gestures.len().saturating_sub(1);
        for (k, (from, to)) in gestures.into_iter().enumerate() {
            if wants_parts {
                self.pick_parts(picking, from, to, double && k == last);
            } else if !is_box_drag(from, to) && self.pick_cage_point(picking, from) {
                // A point of a SubD cage on show, taken with a plain click.
            } else if wants_faces {
                self.pick_faces(picking, from, to);
            } else if wants_edges {
                self.pick_edges(picking, from, to);
            } else {
                self.pick_objects(picking, from, to);
            }
        }
    }

    /// A command is asking for faces, so a click or a box from `from` to `to` picks faces, not
    /// objects.
    fn pick_faces(&mut self, p: &Picking, from: egui::Pos2, to: egui::Pos2) {
        let hits = if is_box_drag(from, to) {
            self.outlines
                .faces_in_box(&p.camera, p.local(from), p.local(to), p.size)
        } else {
            self.outlines
                .pick_face(&p.camera, p.local(from), p.size)
                .into_iter()
                .collect()
        };
        let picked = combined_selection(self.doc.face_selection(), hits, p.shift, p.remove);
        self.doc.select_faces(&picked);
        self.remember_parts_picked();
    }

    /// Lets everything go: objects, control points, and picked edges, faces and mesh parts.
    pub(crate) fn select_nothing(&mut self) {
        self.doc.select(&[]);
        self.doc.select_grips(&[]);
        self.doc.select_edges(&[]);
        self.doc.select_faces(&[]);
        self.doc.select_mesh_parts(&[]);
    }

    /// A command is asking for edges, so a click or a box from `from` to `to` picks edges, not
    /// objects.
    fn pick_edges(&mut self, p: &Picking, from: egui::Pos2, to: egui::Pos2) {
        let hits = if is_box_drag(from, to) {
            self.outlines
                .edges_in_box(&p.camera, p.local(from), p.local(to), p.size)
        } else {
            self.outlines
                .pick_edge(&p.camera, p.local(from), p.size, PICK_REACH)
                .into_iter()
                .collect()
        };
        let picked = combined_selection(self.doc.edge_selection(), hits, p.shift, p.remove);
        self.doc.select_edges(&picked);
        self.remember_parts_picked();
    }

    /// A click or a box from `from` to `to` picks control points if it hits any, and objects
    /// otherwise; picking one member of a group picks the whole group, as in Rhino.
    fn pick_objects(&mut self, p: &Picking, from: egui::Pos2, to: egui::Pos2) {
        // A click away from an open selection menu closes it, keeping the selection as it was.
        if let Some(choosing) = self.mouse.choosing.take() {
            self.doc.select(&choosing.before);
            return;
        }
        let boxed = is_box_drag(from, to);
        // While a command asks for objects, a plain click adds to what is picked, as in Rhino;
        // with no command asking, a plain click starts afresh.
        let asking_objects = self
            .processor
            .current_request()
            .is_some_and(|request| request.kind == Kind::Objects);
        let add = click_adds(p.shift, asking_objects);
        let mut grips = self.grips_hit(&p.camera, (p.local(from), p.local(to)), boxed, p.size);
        grips.retain(|_| self.pick_filter.allows_control_points());
        if !grips.is_empty() {
            // A control point was hit, so the points picked change and the objects do not.
            let picked = combined_selection(self.doc.grip_selection(), grips, p.shift, p.remove);
            self.doc.select_grips(&picked);
            return;
        }
        if !add && !p.remove {
            // A plain pick starts afresh: picked points and parts of objects let go, as in Rhino.
            self.doc.select_grips(&[]);
            self.doc.select_edges(&[]);
            self.doc.select_faces(&[]);
            self.doc.select_mesh_parts(&[]);
        }
        // A viewport that shows its plan picks on the page; the page's answer goes through the same
        // filters, groups and selection as the 3D view's.
        let hits = if let Some(page) = self.page_picks(p, from, to, boxed) {
            page
        } else if boxed {
            self.outlines
                .in_box(&p.camera, p.local(from), p.local(to), p.size, &p.style)
        } else {
            let under = self.filtered_picks(
                self.outlines
                    .pick_all(&p.camera, p.local(from), p.size, PICK_REACH),
                &p.hidden,
            );
            // Several objects under the pointer: ask which one, as Rhino does (#530).
            if under.len() > 1 {
                self.open_selection_menu(from, under, (add, p.remove));
                return;
            }
            under
        };
        let hits = self.picked_with_groups(&self.filtered_picks(hits, &p.hidden));
        let before = self.doc.selection();
        let chosen = combined_selection(before.clone(), hits, add, p.remove);
        self.doc.select(&chosen);
        // What was picked, as Rhino says it: "1 open curve added to selection." (#520)
        let said = curva_commands::selection_report::selection_change(
            &self.doc, &before, &chosen, &self.text,
        );
        if let Some(line) = said {
            self.processor.note(line);
        }
    }

    pub(crate) fn paint_snap_marker(
        &self,
        ui: &egui::Ui,
        pane: usize,
        viewport: egui::Rect,
        size: [f64; 2],
        hit: SnapHit,
    ) {
        let Some(at) = self.panes[pane].camera.project(hit.point, size) else {
            return;
        };
        let centre = viewport.min + egui::vec2(at[0] as f32, at[1] as f32);
        let painter = ui.painter_at(viewport);
        // ArchiCAD's symbols: a cross for an intersection, a triangle for a midpoint, a circle
        // for a centre, a square for an end and the rest.
        let stroke = egui::Stroke::new(2.0, theme::ACCENT);
        let half = SNAP_MARKER_SIZE / 2.0;
        match hit.kind {
            SnapKind::Intersection => {
                for (a, b) in [(-1.0, -1.0), (-1.0, 1.0)] {
                    let offset = egui::vec2(a * half, b * half);
                    painter.line_segment([centre + offset, centre - offset], stroke);
                }
            }
            SnapKind::Mid => {
                let corners = vec![
                    centre + egui::vec2(0.0, -half),
                    centre + egui::vec2(half, half * 0.8),
                    centre + egui::vec2(-half, half * 0.8),
                ];
                painter.add(egui::Shape::closed_line(corners, stroke));
            }
            SnapKind::Center => {
                painter.circle_stroke(centre, half, stroke);
            }
            // Along a guideline: a small dot on it, the guideline itself saying where (#547).
            SnapKind::Track => {
                painter.circle_filled(centre, 3.0, theme::ACCENT);
            }
            _ => {
                painter.rect_stroke(
                    egui::Rect::from_center_size(centre, egui::Vec2::splat(SNAP_MARKER_SIZE)),
                    0.0,
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
        }
        let label = snap_label(hit.kind);
        if !label.is_empty() {
            painter.text(
                centre + egui::vec2(SNAP_MARKER_SIZE, -SNAP_MARKER_SIZE),
                egui::Align2::LEFT_BOTTOM,
                self.text.render(&Message::new(label)),
                egui::TextStyle::Body.resolve(ui.style()),
                theme::ACCENT,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Sense, pos2, vec2};

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn anywhere(_: Pos2) -> bool {
        true
    }

    #[test]
    fn a_quick_click_while_moving_is_kept_though_egui_drops_it() {
        let context = egui::Context::default();
        let mut clicks = LeftGestures::default();
        let (start, end) = (pos2(100.0, 100.0), pos2(130.0, 100.0));
        let frames = [
            vec![],
            vec![Event::PointerMoved(start)],
            vec![button(start, true)],
            vec![Event::PointerMoved(end)],
            vec![button(end, false)],
        ];
        let (mut egui_clicked, mut found) = (false, Vec::new());
        for events in frames {
            let input = RawInput {
                events,
                ..RawInput::default()
            };
            let output = context.run_ui(input, |ui| {
                let (_, response) =
                    ui.allocate_exact_size(vec2(400.0, 400.0), Sense::click_and_drag());
                egui_clicked |= response.clicked();
                let events = ui.input(|input| input.events.clone());
                found.extend(clicks.take(&events, anywhere));
            });
            output.drop_without_applying_deltas();
        }
        assert!(!egui_clicked, "this is the behaviour that lost the points");
        assert_eq!(found, [(start, end)], "both ends of the press are kept");
    }

    #[test]
    fn a_double_click_is_told_in_the_frame_its_second_click_ends() {
        // A Ctrl+Shift double-click on an edge picks its loop (#333): egui's flag must come in the
        // frame that hands over the second click, and not with the first.
        let context = egui::Context::default();
        let mut clicks = LeftGestures::default();
        let at = pos2(100.0, 100.0);
        let frames = [
            vec![Event::PointerMoved(at)],
            vec![button(at, true)],
            vec![button(at, false)],
            vec![button(at, true)],
            vec![button(at, false)],
        ];
        let mut seen = Vec::new();
        for events in frames {
            let input = RawInput {
                events,
                ..RawInput::default()
            };
            let output = context.run_ui(input, |ui| {
                let events = ui.input(|input| input.events.clone());
                let found = clicks.take(&events, anywhere).len();
                let double = ui.input(|i| i.pointer.button_double_clicked(PointerButton::Primary));
                seen.push((found, double));
            });
            output.drop_without_applying_deltas();
        }
        assert_eq!(
            seen,
            [(0, false), (0, false), (1, false), (0, false), (1, true)]
        );
    }

    #[test]
    fn a_double_click_taken_for_a_detail_leaves_no_press_for_a_box_to_stretch_from() {
        // egui says a double-click in the frame its second press is let go, when that press is
        // already held as one under way. `handle_mouse` hands such a frame to the detail or note
        // and goes no further, so it must end the press itself (#1003).
        let context = egui::Context::default();
        let mut clicks = LeftGestures::default();
        let at = pos2(100.0, 100.0);
        let frames = [
            vec![Event::PointerMoved(at)],
            vec![button(at, true)],
            vec![button(at, false)],
            vec![button(at, true)],
            vec![button(at, false)],
        ];
        let (mut doubled, mut found) = (0, Vec::new());
        for (index, events) in frames.into_iter().enumerate() {
            let input = RawInput {
                events,
                time: Some(0.05 * index as f64),
                ..RawInput::default()
            };
            let output = context.run_ui(input, |ui| {
                let (_, response) =
                    ui.allocate_exact_size(vec2(400.0, 400.0), Sense::click_and_drag());
                if response.double_clicked() {
                    doubled += 1;
                    assert_eq!(clicks.pressed_at, Some(at), "the second press is under way");
                    clicks.drop_press();
                } else {
                    let events = ui.input(|input| input.events.clone());
                    found.extend(clicks.take(&events, anywhere));
                }
            });
            output.drop_without_applying_deltas();
        }
        assert_eq!(doubled, 1, "egui saw one double-click");
        assert_eq!(found, [(at, at)], "the first click is a click, as before");
        assert!(clicks.pressed_at.is_none(), "nothing is left under way");
    }

    #[test]
    fn a_height_follows_the_mouse_not_the_corners_just_clicked() {
        use curva_commands::{Kind, Request};
        let every = SnapSet {
            near: true,
            ..SnapSet::default()
        };
        let mut point = Request::new("prompt.box.other", Kind::Point);
        point.preview = vec![[0.0; 3], [4.0, 3.0, 0.0]];
        let (set, drawing, guides) = aiming::snaps_for(&point, every);
        assert_eq!(set, every);
        assert_eq!(drawing.len(), 2);
        assert!(guides);
        let mut height = Request::new("prompt.box.height", Kind::Number);
        height.preview = point.preview.clone();
        height.along = Some(([4.0, 3.0, 0.0], [0.0, 0.0, 1.0]));
        let (set, drawing, guides) = aiming::snaps_for(&height, every);
        assert!(!set.near && !set.perpendicular);
        assert_eq!(set.end, every.end, "other objects' points still snap");
        assert!(drawing.is_empty());
        assert!(!guides);
    }

    #[test]
    fn several_clicks_in_one_frame_all_count() {
        let (a, b) = (pos2(10.0, 10.0), pos2(50.0, 50.0));
        let events = [
            button(a, true),
            button(a, false),
            button(b, true),
            button(b, false),
        ];
        assert_eq!(
            LeftGestures::default().take(&events, anywhere),
            [(a, a), (b, b)]
        );
    }

    #[test]
    fn a_press_outside_the_viewport_is_not_a_click() {
        let at = pos2(10.0, 10.0);
        let events = [button(at, true), button(at, false)];
        assert!(LeftGestures::default().take(&events, |_| false).is_empty());
    }

    #[test]
    fn a_press_and_release_in_separate_frames_is_one_click() {
        let at = pos2(10.0, 10.0);
        let mut clicks = LeftGestures::default();
        assert!(clicks.take(&[button(at, true)], anywhere).is_empty());
        assert_eq!(clicks.take(&[button(at, false)], anywhere), [(at, at)]);
        assert!(clicks.take(&[button(at, false)], anywhere).is_empty());
    }

    #[test]
    fn with_no_key_a_selection_is_replaced() {
        assert_eq!(combined_selection(vec![1, 2], vec![3], false, false), [3]);
        assert!(combined_selection(vec![1, 2], vec![], false, false).is_empty());
    }

    #[test]
    fn a_plain_click_adds_while_a_command_asks_for_objects() {
        assert!(click_adds(false, true));
        // Clicking one already picked keeps it, and a click on nothing changes nothing.
        assert_eq!(
            combined_selection(vec![1, 2], vec![2], click_adds(false, true), false),
            [1, 2]
        );
        assert_eq!(
            combined_selection(vec![1, 2], vec![], click_adds(false, true), false),
            [1, 2]
        );
        // Two plain clicks on two objects pick both, as in Rhino's BooleanUnion prompt.
        assert_eq!(
            combined_selection(vec![1], vec![2], click_adds(false, true), false),
            [1, 2]
        );
    }

    #[test]
    fn a_plain_click_replaces_with_no_command_and_shift_always_adds() {
        assert!(!click_adds(false, false));
        assert!(click_adds(true, false));
    }

    #[test]
    fn ctrl_takes_one_away_while_a_command_asks_for_objects() {
        assert_eq!(
            combined_selection(vec![1, 2], vec![1], click_adds(false, true), true),
            [2]
        );
    }

    #[test]
    fn shift_adds_without_repeating() {
        assert_eq!(
            combined_selection(vec![1, 2], vec![2, 3], true, false),
            [1, 2, 3]
        );
    }

    #[test]
    fn ctrl_removes_only_what_was_hit() {
        assert_eq!(
            combined_selection(vec![1, 2, 3], vec![2, 9], false, true),
            [1, 3]
        );
    }

    #[test]
    fn ctrl_on_nothing_keeps_the_selection() {
        assert_eq!(combined_selection(vec![1, 2], vec![], false, true), [1, 2]);
    }

    #[test]
    fn ctrl_wins_over_shift() {
        assert_eq!(combined_selection(vec![1, 2], vec![2], true, true), [1]);
    }

    #[test]
    fn a_small_movement_is_a_click_and_a_larger_one_a_box() {
        let at = pos2(100.0, 100.0);
        assert!(!is_box_drag(at, pos2(103.0, 104.0)));
        assert!(is_box_drag(at, pos2(120.0, 101.0)));
        assert!(is_box_drag(at, pos2(100.0, 80.0)));
    }

    #[test]
    fn other_buttons_are_not_left_clicks() {
        let at = pos2(10.0, 10.0);
        let events = [Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }];
        let mut clicks = LeftGestures::default();
        assert!(clicks.take(&events, anywhere).is_empty());
        assert!(clicks.pressed_at.is_none());
    }

    #[test]
    fn clicks_snap_to_curves_and_polylines_in_every_display_mode() {
        for display in [
            DisplayMode::Wireframe,
            DisplayMode::Shaded,
            DisplayMode::Ghosted,
            DisplayMode::Hidden,
            DisplayMode::Technical,
            DisplayMode::Massing,
            DisplayMode::Paper,
        ] {
            let mut doc = Document::default();
            doc.add(Curve::line([0.0; 3], [40.0, 0.0, 0.0]).unwrap());
            doc.add(
                Curve::polyline(
                    vec![[0.0, 30.0, 0.0], [30.0, 30.0, 0.0], [30.0, 60.0, 0.0]],
                    false,
                )
                .unwrap(),
            );
            doc.add_body(curva_kernel::Body::cuboid([60.0, 0.0, 0.0], [10.0, 10.0, 10.0]).unwrap());
            let outlines = Outlines::of(doc.state());
            let mut processor = Processor::default();
            processor.submit(&mut doc, "line");
            processor.submit(&mut doc, "0,-20");
            let pane = Pane::new(StandardView::Perspective);
            let size = [800.0, 600.0];
            for target in [[40.0, 0.0, 0.0], [30.0, 30.0, 0.0], [20.0, 0.0, 0.0]] {
                let screen = pane.camera.project(target, size).unwrap();
                let aimed = aim_at(&Aiming {
                    outlines: &outlines,
                    request: processor.current_request().unwrap(),
                    camera: &pane.camera,
                    plane: &pane.plane,
                    display,
                    snaps: SnapSet::default(),
                    page: None,
                    guides: curva_viewport::Guides::default(),
                    ortho: false,
                    planar: false,
                    grid_snap: false,
                    square: false,
                    snaps_off: false,
                    hidden: &[],
                    screen: [screen[0] + 3.0, screen[1] - 2.0],
                    size,
                });
                let (at, hit) = aimed.unwrap();
                assert!(hit.is_some(), "no snap at {target:?} in {display:?}");
                assert!(
                    curva_kernel::gap(at, target) < 1e-6,
                    "{at:?} for {target:?} in {display:?}"
                );
            }
            // A click there ends the line exactly on the snapped point.
            let end = pane.camera.project([30.0, 30.0, 0.0], size).unwrap();
            let (at, _) = aim_at(&Aiming {
                outlines: &outlines,
                request: processor.current_request().unwrap(),
                camera: &pane.camera,
                plane: &pane.plane,
                display,
                snaps: SnapSet::default(),
                page: None,
                guides: curva_viewport::Guides::default(),
                ortho: false,
                planar: false,
                grid_snap: false,
                square: false,
                snaps_off: false,
                hidden: &[],
                screen: end,
                size,
            })
            .unwrap();
            processor.click(&mut doc, at);
            let made = doc
                .state()
                .objects
                .last()
                .unwrap()
                .curve()
                .unwrap()
                .sample()
                .unwrap();
            assert!(
                curva_kernel::gap(*made.last().unwrap(), [30.0, 30.0, 0.0]) < 1e-6,
                "{display:?}"
            );
        }
    }

    #[test]
    fn copy_and_cut_are_taken_for_a_selection_and_left_for_the_command_line_otherwise() {
        let mut events = vec![Event::Copy, Event::Cut, Event::Text("x".to_owned())];
        assert_eq!(clipboard_requests(&mut events, true), (true, true, false));
        assert_eq!(events, [Event::Text("x".to_owned())]);
        let mut events = vec![Event::Copy, Event::Cut];
        assert_eq!(
            clipboard_requests(&mut events, false),
            (false, false, false)
        );
        assert_eq!(events, [Event::Copy, Event::Cut]);
    }

    #[test]
    fn only_curvas_own_mark_pastes_objects() {
        let mut events = vec![Event::Paste(CLIPBOARD_MARK.to_owned())];
        assert_eq!(clipboard_requests(&mut events, false), (false, false, true));
        assert!(events.is_empty(), "the mark never reaches the command line");
        let mut events = vec![Event::Paste(r"C:\models\house.3dm".to_owned())];
        assert_eq!(clipboard_requests(&mut events, true), (false, false, false));
        assert_eq!(
            events.len(),
            1,
            "other text is pasted into the command line"
        );
    }
}
