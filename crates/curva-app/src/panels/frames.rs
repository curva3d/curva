//! The floating panels' frames: docking, dragging, resizing, titles and focus.

use super::resize::resize_handles;
use crate::*;

/// The panels' focus, sliding and dragging.
#[derive(Default)]
pub(crate) struct Frames {
    /// Whether the panels are out of the way (F12), all but the command line, the drawing aids and
    /// the corner.
    pub(crate) bare: bool,
    /// The Focus view, while only the model shows, and whether it was asked for or asked to end.
    pub(crate) focus: Option<crate::focus_view::FocusView>,
    pub(crate) focus_asked: Option<bool>,
    /// Keys typed faster than the frames come.
    pub(crate) typed_ahead: crate::gestures::typed_ahead::TypedAhead,
    /// The command line's own state.
    pub(crate) command: crate::command_line::CommandLook,
    /// The command whose settings Properties shows.
    pub(crate) brought: super::properties::Brought,
    /// The widest one of the pointer's coordinates has been, with its decimals and without.
    pub(crate) coordinate_widths: [f32; 2],
    /// How wide the coordinates, the drawing aids and the corner were when last drawn.
    pub(crate) bar_widths: Option<[f32; 3]>,
    /// The Layers panel's own state: the layer picked in it, the search and the filters.
    pub(crate) layers_ui: super::layer_tools::LayersUi,
    /// The Layouts panel's own state.
    pub(crate) layouts_ui: super::layouts::LayoutsUi,
    /// Where each panel was last drawn, for hovering over a hidden one.
    pub(crate) drawn_panels: Vec<(layout::PanelId, egui::Rect)>,
    /// A panel being moved by its grip.
    pub(crate) panel_drag: Option<PanelDrag>,
    /// The section depth grip being dragged, if any.
    pub(crate) section_drag: Option<crate::section_grips::SectionDrag>,
    /// While a panel's edge is held, the arrangement as it was when the drag began, so the
    /// edge follows the pointer from there and the arrangement is saved once, when let go.
    pub(crate) resize_from: Option<layout::Layout>,
    /// Set when Escape gave up a panel's move or resize, until the pointer is let go: the drag and
    /// resize events of that gesture are dropped.
    pub(crate) gesture_cancelled: bool,
    /// Whether the window was narrow when last drawn, to fold the right side as it becomes so.
    pub(crate) narrow: Option<bool>,
    /// An opening's size being typed or dragged in the view, if any.
    pub(crate) opening_edit: Option<crate::opening_dimensions::OpeningEdit>,
    /// A window's sill or head being dragged, if any.
    pub(crate) sill_drag: Option<crate::window_sill_head::SillDrag>,
    /// An opening's slide along its wall being dragged, if any.
    pub(crate) slide_drag: Option<crate::grip_drag::Drag<()>>,
    /// A wall's side or down arrow being dragged, if any.
    pub(crate) arrow_drag: Option<crate::wall_arrows::ArrowDrag>,
    /// A wall's height grip being dragged, if any.
    pub(crate) height_drag: Option<crate::wall_handles::HeightDrag>,
    /// A door's head grip being dragged or typed, if any.
    pub(crate) door_head_drag: Option<crate::grip_drag::Drag<()>>,
    /// A rotate grip's turn being dragged or typed, if any.
    pub(crate) rotate_drag: Option<crate::grip_drag::Drag<()>>,
    /// Whether the pointer was on a rotate handle when the view last drew, so the view's own box
    /// selection leaves its press alone.
    pub(crate) rotate_hot: bool,
    /// A straight wall's rotate grip being dragged or typed, if any.
    pub(crate) wall_rotate_drag: Option<crate::grip_drag::Drag<()>>,
    /// Why the last turn of a wall was refused, shown at its handle until the selection changes.
    pub(crate) wall_rotate_refusal: Option<&'static str>,
    /// Where the wall's rotate handle was grabbed, from the wall's middle, once a drag starts.
    pub(crate) wall_rotate_grab: Option<egui::Vec2>,
    /// A curtain wall's height grip being dragged or typed, if any.
    pub(crate) curtain_height_drag: Option<crate::grip_drag::Drag<()>>,
    /// A curtain wall's end square being dragged, if any.
    pub(crate) curtain_end_drag: Option<crate::grip_drag::Drag<usize>>,
    /// A curtain wall's end arrow being dragged or typed, if any.
    pub(crate) curtain_arrow_drag: Option<crate::grip_drag::Drag<usize>>,
    /// A section line's depth grip being dragged or typed, if any.
    pub(crate) section_depth_drag: Option<crate::grip_drag::Drag<()>>,
    /// A wall's thickness grip being dragged, if any: true for the left face.
    pub(crate) thickness_drag: Option<crate::grip_drag::Drag<bool>>,
    /// A size line of the selected object being typed in the view, if any.
    pub(crate) size_edit: Option<crate::size_dimensions::SizeEdit>,
    pub(crate) side_edit: Option<crate::side_dimensions::SideEdit>,
    /// The window as the panels were last laid out in it: when it changes, they follow at once.
    laid_out_in: Option<egui::Rect>,
    /// How tall a panel at the side is with all that each piece holds, when last drawn, so it ends
    /// under that rather than at the window's foot.
    heights: std::collections::HashMap<layout::Piece, f32>,
    /// Whether a grip was being dragged or typed when this frame began. Then the keys are the grip's:
    /// the command line keeps out of them and Escape cancels the drag, not the selection.
    pub(crate) grip_owns_keys: bool,
}

impl Frames {
    /// Whether a grip is being dragged or typed over, on any object, so its keys are its own.
    pub(crate) fn grip_dragging(&self) -> bool {
        self.door_head_drag.is_some()
            || self.rotate_drag.is_some()
            || self.wall_rotate_drag.is_some()
            || self.curtain_height_drag.is_some()
            || self.curtain_end_drag.is_some()
            || self.curtain_arrow_drag.is_some()
            || self.section_depth_drag.is_some()
            || self.section_drag.is_some()
            || self.thickness_drag.is_some()
            || self.slide_drag.is_some()
            || self.sill_drag.is_some()
            || self.arrow_drag.is_some()
            || self.height_drag.is_some()
    }
}

/// What happened to a panel this frame.
pub(crate) enum PanelEvent {
    Nothing,
    /// A hidden panel's tab at the window's edge was clicked.
    StripClicked,
    /// Its title began to be dragged, held this far from its corner: one tab's piece, or the
    /// whole panel.
    DragStarted(egui::Vec2, Option<layout::Piece>),
    /// These sides of it are being dragged to resize it, this far since the drag began.
    Resized(layout::Sides, egui::Vec2),
    /// Reset layout was chosen from its grip's menu.
    Reset,
    /// Its hide control was clicked.
    Hide,
    /// One of its tabs was clicked.
    TabChosen(usize),
    /// A tab was dragged along the row from one place to another.
    TabMoved(usize, usize),
    /// The command line's top edge was double-clicked: full height, or its three lines again.
    Stretched,
    /// Its cross was clicked: ask, then close it.
    Close,
}

/// A panel being moved by its grip.
#[derive(Clone, Copy)]
pub(crate) struct PanelDrag {
    pub(crate) panel: layout::PanelId,
    /// The piece being pulled out by its tab, if only one is.
    pub(crate) piece: Option<layout::Piece>,
    /// Where the grip was held, from the panel's corner.
    pub(crate) grab: egui::Vec2,
    /// Its size while it moves.
    pub(crate) size: egui::Vec2,
}

/// The ground, edge and shadow the panel at `place` is drawn with, and the room inside its edge;
/// `lifted` is 1 while it is dragged.
fn frame_of(place: &layout::Place, glass: bool, lifted: f32) -> (egui::Frame, f32) {
    let radius = if place.is_bar() {
        ui_kit::BAR_RADIUS
    } else {
        ui_kit::PANEL_RADIUS
    };
    let pad = match place.showing() {
        layout::Piece::Corner if place.is_bar() => ui_kit::CORNER_PAD,
        // The names of its pages stand on a ground that reaches its edge.
        layout::Piece::Settings if place.is_dialog() => 0.0,
        _ if place.is_dialog() => f32::from(ui_kit::DIALOG_PAD),
        _ => PANEL_MARGIN,
    };
    let frame = if place.is_command_alone() && lifted <= 0.0 {
        ui_kit::command_line_frame()
    } else if place.is_dialog() && lifted <= 0.0 {
        ui_kit::dialog_frame()
    } else {
        ui_kit::panel_frame_for(glass, lifted)
    };
    (frame.corner_radius(radius).inner_margin(pad), pad)
}

/// What every panel drawn in one frame shares: the window below the top bar, whether a command
/// is being typed, the pointer, whether the mouse button is up, the panel a dragged one would
/// merge into, and the rectangles of the panels not being dragged.
struct PanelPass<'a> {
    window: egui::Rect,
    /// The window hidden panels slide to the edges of: the whole window while F12 has hidden them,
    /// where the top bar has slid away too, else the window below the top bar (#473).
    edges: egui::Rect,
    typing: bool,
    pointer: Option<egui::Pos2>,
    released: bool,
    merge_into: Option<layout::PanelId>,
    floating: &'a [egui::Rect],
    /// Whether the panels follow what the pointer drags at once, rather than glide: an edge, or
    /// the window's own.
    at_once: bool,
}

/// Where the dragged `piece` would dock in `landing`, outlined in the accent.
fn dock_preview(
    ctx: &egui::Context,
    landing: &layout::Layout,
    piece: layout::Piece,
    window: egui::Rect,
) {
    if let Some(id) = landing.panel_of(piece)
        && let Some((_, spot)) = landing
            .arrange(window)
            .0
            .into_iter()
            .find(|(p, _)| *p == id)
    {
        ui_kit::dock_preview(ctx, spot);
    }
}

/// Whether a panel made of `pieces` closes at once, without asking: those a command opens come
/// back by running it again, so there is nothing to warn about (#483). The others ask, saying
/// where to bring them back.
pub(super) fn closes_without_asking(pieces: &[layout::Piece]) -> bool {
    use super::list::Start;
    !pieces.is_empty()
        && pieces
            .iter()
            .all(|piece| matches!(piece.entry().start, Start::Called(_)))
}

impl Curva {
    /// Makes the command tabs, docked at the top or bottom on their own, exactly as tall as what
    /// they hold, as measured when last drawn (owner, 22 November 2026: no room to spare below
    /// the buttons). Not while a panel is being dragged or resized.
    fn fit_command_tabs(&mut self) {
        if self.frames.panel_drag.is_some() {
            return;
        }
        let fit = self.command_bar.fit;
        if fit <= 0.0 {
            return;
        }
        if let Some(place) = self.layout.places.iter_mut().find(|p| {
            p.is_command_tabs_alone()
                && !p.hidden
                && matches!(p.dock, layout::Dock::Top | layout::Dock::Bottom)
        }) && (place.size[1] - fit).abs() > 0.5
        {
            place.size[1] = fit;
        }
    }

    /// Lays out and draws the panels, sliding hidden ones to their edges. Returns the area left for the viewports, and how far they may reach to be seen
    /// through glass panels.
    pub(crate) fn panels(
        &mut self,
        ctx: &egui::Context,
        window: egui::Rect,
    ) -> (egui::Rect, egui::Rect) {
        self.panel_keys(ctx);
        self.history_keys(ctx);
        self.window_rect = window;
        let full_window = window;
        let focused = self.is_focused();
        let narrow = window.width() < ui_kit::NARROW_WINDOW;
        if !focused && self.frames.narrow.replace(narrow) != Some(narrow) {
            self.layout = self.layout.with_narrow_window(narrow);
        }
        let window = self.top_bar_slot(ctx, window);
        self.fit_command_tabs();
        self.follow_command_settings();
        self.layout.command_lines = self.past_lines();
        if let Some(widths) = self.frames.bar_widths {
            self.layout.fit_bars(widths, window);
        }
        let bare = self.frames.bare || focused;
        let arranged = bare.then(|| self.layout.bare());
        let arranged = arranged.as_ref().unwrap_or(&self.layout);
        let (placed, mut free) = arranged.arrange(window);
        if bare {
            free.min.y = full_window.min.y + layout::GAP;
        }
        // While a panel is dragged over another, that one lights up to show they would merge.
        let merge_into = self.frames.panel_drag.and_then(|drag| {
            let at = ctx.pointer_latest_pos()?;
            self.frames
                .drawn_panels
                .iter()
                .find(|(p, rect)| *p != drag.panel && rect.contains(at))
                .map(|(p, _)| *p)
        });
        let floating = settle_obstacles(&placed, self.frames.panel_drag);
        let pass = PanelPass {
            window,
            edges: if bare { full_window } else { window },
            // Typing brings the command line's panel out until the command ends.
            typing: !self.typed.is_empty() || self.processor.is_running(),
            pointer: ctx.pointer_hover_pos(),
            released: !ctx.input(|input| input.pointer.primary_down()),
            merge_into,
            floating: &floating,
            at_once: self.frames.resize_from.is_some()
                || self.frames.laid_out_in.replace(full_window) != Some(full_window),
        };
        for (panel, rect) in placed {
            let typed_in = |place: &layout::Place| place.pieces.contains(&layout::Piece::Command);
            if !(focused && self.layout.place(panel).is_some_and(typed_in)) {
                self.one_panel(ctx, panel, rect, &pass);
            }
        }
        if pass.released {
            self.frames.gesture_cancelled = false;
        }
        // A resize is kept once its edge is let go.
        if pass.released && self.frames.resize_from.take().is_some() {
            self.save_layout();
        }
        self.side_strips(ctx, window, bare);
        self.show_panels_button(ctx, full_window);
        self.open_views_row(ctx, free);
        if focused {
            self.focus_pieces(ctx, full_window);
            return (full_window, full_window);
        }
        // What a view frames stays clear of the open views' tabs too.
        let tabs = ui_kit::VIEW_TABS_HEIGHT + ui_kit::VIEW_TABS_GAP;
        let free = free.with_max_y((free.max.y - tabs).max(free.min.y));
        // The viewports reach under the glass panels, so there is something to see through
        // them; their titles and frames stay in the free area.
        (free, full_window)
    }

    /// Every panel back where it starts, at the size it starts.
    pub(crate) fn reset_layout(&mut self) {
        self.layout = layout::Layout::default();
        self.frames.narrow = None;
        self.save_layout();
    }

    /// The top bar, fixed along the top and sliding up out of view while the panels are hidden; returns the
    /// window below it, where the other panels are laid out.
    fn top_bar_slot(&mut self, ctx: &egui::Context, window: egui::Rect) -> egui::Rect {
        let bar = egui::Rect::from_min_size(
            window.min + egui::Vec2::splat(layout::GAP),
            egui::vec2(window.width() - 2.0 * layout::GAP, TOP_BAR_HEIGHT),
        );
        let lift = ui_kit::glide(
            ctx,
            egui::Id::NULL.with("top bar slide"),
            if self.frames.bare || self.is_focused() {
                bar.max.y - window.min.y + SHADOW_ROOM
            } else {
                0.0
            },
            SLIDE_TIME,
        );
        self.top_bar(ctx, bar.translate(egui::vec2(0.0, -lift)));
        egui::Rect::from_min_max(egui::pos2(window.min.x, bar.max.y), window.max)
    }

    /// One panel, laid out at `rect`: shown, or slid to its edge leaving a tab there (peeking
    /// out while the pointer is over it), or following the pointer while dragged.
    fn one_panel(
        &mut self,
        ctx: &egui::Context,
        panel: layout::PanelId,
        rect: egui::Rect,
        pass: &PanelPass<'_>,
    ) {
        let window = pass.window;
        let Some(place) = self.layout.place(panel).cloned() else {
            return;
        };
        let focused = self.is_focused();
        let bare = self.frames.bare || focused;
        let away = if focused {
            true
        } else if bare {
            self.layout.bare().place(panel).is_none_or(|p| p.hidden)
        } else {
            place.hidden || self.layout.is_tucked(&place)
        };
        let shown = !away
            || (place.pieces.contains(&layout::Piece::Command) && pass.typing && !place.hidden);
        // Behind an icon, or hidden with all the others, it leaves no tab at the edge.
        let has_tab = !shown && place.hidden && !bare;
        let edge = self.layout.edge_of(panel, rect, window);
        let (tab, upright) = layout::edge_tab(rect, edge, pass.edges);
        let hovered = pass.pointer.is_some_and(|at| {
            (has_tab && tab.contains(at))
                || self
                    .frames
                    .drawn_panels
                    .iter()
                    .any(|(p, drawn)| *p == panel && drawn.contains(at))
        });
        let target = if shown {
            rect
        } else {
            let visible = if hovered && has_tab {
                layout::PEEK
            } else {
                0.0
            };
            // The view's buttons stand over the corner, and leave with it.
            let more = if focused && place.pieces.contains(&layout::Piece::Corner) {
                ui_kit::CORNER_GAP + ui_kit::NAVIGATION_HEIGHT
            } else {
                0.0
            };
            layout::slid(rect, edge, pass.edges, visible).translate(egui::vec2(0.0, more))
        };
        // It follows the pointer at once, and finds its place gently when let go.
        let id = egui::Id::NULL.with(("panel place", panel));
        let dragged = self.dragged_panel(ctx, panel, pass);
        if let Some(at) = dragged.or(pass.at_once.then_some(target)) {
            ui_kit::place_rect(ctx, id, at);
        }
        let drawn = dragged.unwrap_or_else(|| {
            let drawn = ui_kit::glide_rect(ctx, id, target);
            self.ends_under_its_contents(&place, drawn)
        });
        self.frames.drawn_panels.retain(|(p, _)| *p != panel);
        if shown || hovered || self.frames.panel_drag.is_some_and(|d| d.panel == panel) {
            self.frames.drawn_panels.push((panel, drawn));
        }
        let mut events = Vec::new();
        if has_tab {
            events.push(self.edge_tab(ctx, &place, tab, upright));
        }
        if shown || hovered || drawn != target {
            events.push(self.panel_area(ctx, &place, drawn, pass.merge_into == Some(panel)));
        }
        for event in events {
            self.panel_event(event, panel, &place, drawn, window);
        }
    }

    /// What a panel shows under its title, in the panels' smaller text, keeping how tall it is.
    fn panel_body(&mut self, ui: &mut egui::Ui, piece: layout::Piece) {
        ui.add_space(TITLE_ROW + ui_kit::TITLE_GAP - ui.spacing().item_spacing.y);
        if !matches!(piece, layout::Piece::Settings | layout::Piece::Print) {
            ui_kit::panel_text(ui);
        }
        let ((), more) = ui_kit::with_hidden_height(ui, |ui| piece.entry().show(self, ui));
        let tall = ui.min_rect().height() + more + 2.0 * PANEL_MARGIN;
        self.frames.heights.insert(piece, tall.ceil());
    }

    /// `drawn` no taller than what a panel at the window's side holds, when nothing is docked
    /// under it. The assistant keeps the whole height, for its conversation.
    fn ends_under_its_contents(&self, place: &layout::Place, drawn: egui::Rect) -> egui::Rect {
        let piece = place.showing();
        let at_side = matches!(place.dock, layout::Dock::Left | layout::Dock::Right);
        if !at_side || place.is_bar() || piece == layout::Piece::Agent {
            return drawn;
        }
        let under = |other: &layout::Place| {
            other.dock == place.dock && !other.hidden && other.id() != place.id()
        };
        let mut column = self
            .layout
            .places
            .iter()
            .skip_while(|p| p.id() != place.id());
        let Some(tall) = self.frames.heights.get(&piece) else {
            return drawn;
        };
        if column.any(under) {
            return drawn;
        }
        drawn.with_max_y(drawn.max.y.min(drawn.min.y + tall))
    }

    /// If `panel` is being dragged: where it is drawn, following the pointer. It shows where it
    /// would land, and lands there when let go.
    fn dragged_panel(
        &mut self,
        ctx: &egui::Context,
        panel: layout::PanelId,
        pass: &PanelPass<'_>,
    ) -> Option<egui::Rect> {
        // Escape gives up a move or a resize in progress: the panel goes back where it was, and its
        // events are dropped until the pointer is let go.
        let busy = self.frames.panel_drag.is_some() || self.frames.resize_from.is_some();
        if busy
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.frames.panel_drag = None;
            if let Some(start) = self.frames.resize_from.take() {
                self.layout = start;
            }
            self.frames.gesture_cancelled = true;
        }
        let (Some(drag), Some(at)) = (self.frames.panel_drag, ctx.pointer_latest_pos()) else {
            return None;
        };
        if drag.panel != panel {
            return None;
        }
        let drawn = egui::Rect::from_min_size(at - drag.grab, drag.size);
        let landing = self.landing(drag, at, drawn, pass.window, pass.merge_into, pass.floating);
        if pass.merge_into.is_none() {
            dock_preview(ctx, &landing, drag.piece.unwrap_or(panel), pass.window);
        }
        if pass.released {
            self.layout = landing;
            self.frames.panel_drag = None;
            self.save_layout();
        }
        Some(drawn)
    }

    /// Where a dragged panel would go if let go with the pointer at `at`: merged into the panel
    /// under the pointer, docked to a near edge, or floating, settled on the grid.
    pub(crate) fn landing(
        &self,
        drag: PanelDrag,
        at: egui::Pos2,
        drawn: egui::Rect,
        window: egui::Rect,
        merge_into: Option<layout::PanelId>,
        others: &[egui::Rect],
    ) -> layout::Layout {
        if let Some(onto) = merge_into {
            return match drag.piece {
                Some(piece) => {
                    let alone = self.layout.pulled(
                        piece,
                        layout::Dock::Floating { x: 0.0, y: 0.0 },
                        drag.size,
                    );
                    alone.merged(piece, onto)
                }
                None => self.layout.merged(drag.panel, onto),
            };
        }
        let mut size = drag.size;
        let mut dock = layout::drop_dock(at, drawn.min, window);
        if matches!(dock, layout::Dock::Floating { .. }) {
            let settled = layout::settle(drawn, window, others);
            size = settled.size();
            dock = layout::Dock::Floating {
                x: settled.min.x - window.min.x,
                y: settled.min.y - window.min.y,
            };
        }
        match drag.piece {
            Some(piece) => self.layout.pulled(piece, dock, size),
            None => self.layout.moved(drag.panel, dock, size),
        }
    }

    /// Carries out what happened on one panel.
    pub(crate) fn panel_event(
        &mut self,
        event: PanelEvent,
        panel: layout::PanelId,
        place: &layout::Place,
        drawn: egui::Rect,
        window: egui::Rect,
    ) {
        match event {
            PanelEvent::Nothing => {}
            PanelEvent::StripClicked => {
                self.layout = self.layout.with_hidden(panel, false);
                self.save_layout();
            }
            PanelEvent::DragStarted(..) | PanelEvent::Resized(..)
                if self.frames.gesture_cancelled => {}
            PanelEvent::DragStarted(grab, piece) => {
                self.frames.panel_drag = Some(PanelDrag {
                    panel,
                    piece: piece.filter(|_| place.pieces.len() > 1),
                    grab,
                    size: drawn.size().min(window.size() * 0.6).max(layout::MIN_PANEL),
                });
            }
            PanelEvent::Resized(sides, by) => {
                let start = self
                    .frames
                    .resize_from
                    .get_or_insert_with(|| self.layout.clone());
                self.layout = start.resized_from(panel, sides, by, window);
            }
            PanelEvent::Stretched => {
                self.layout = self.layout.stretched(window);
                self.save_layout();
            }
            PanelEvent::Reset => {
                self.reset_layout();
            }
            PanelEvent::Hide => {
                self.layout = match self.layout.tucks_to(panel, drawn, window) {
                    Some(side) => self.layout.tucked(panel, side),
                    None => self.layout.with_hidden(panel, true),
                };
                self.save_layout();
            }
            PanelEvent::TabMoved(from, to) => {
                self.layout = self.layout.reordered(panel, from, to);
                self.save_layout();
            }
            PanelEvent::Close => {
                let pieces = self.layout.place(panel).map(|p| p.pieces.clone());
                if pieces.is_some_and(|pieces| closes_without_asking(&pieces)) {
                    self.layout = self.layout.closing(panel);
                    self.save_layout();
                } else {
                    self.closing = Some(panel);
                }
            }
            PanelEvent::TabChosen(index) => {
                self.layout = self.layout.with_active(panel, index);
                self.save_layout();
            }
        }
    }

    /// The tab a hidden panel leaves at its edge, with its pieces' names written along it:
    /// hovering it peeks the panel out, clicking brings it back, dragging pulls it out.
    pub(crate) fn edge_tab(
        &self,
        ctx: &egui::Context,
        place: &layout::Place,
        tab: egui::Rect,
        upright: bool,
    ) -> PanelEvent {
        let mut event = PanelEvent::Nothing;
        let names: Vec<String> = place
            .pieces
            .iter()
            .map(|piece| self.text.render(&Message::new(piece.name_key())))
            .collect();
        egui::Area::new(egui::Id::NULL.with(("edge tab", place.id())))
            .fixed_pos(tab.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(tab.size(), egui::Sense::click_and_drag());
                ui_kit::edge_strip(ui, rect, response.hovered(), names.join(" · "), upright);
                if response.clicked() {
                    event = PanelEvent::StripClicked;
                } else if response.drag_started() {
                    event = PanelEvent::DragStarted(egui::vec2(24.0, 12.0), None);
                }
            });
        event
    }

    /// Draws one panel at `drawn`, with rounded corners and a soft shadow: its name centred
    /// along its top, or a tab per piece, which are its grips; a control to hide it; and on a
    /// floating one a corner to resize it by. `glowing` lights it in the accent while another
    /// panel dragged over it would merge into it.
    pub(crate) fn panel_area(
        &mut self,
        ctx: &egui::Context,
        place: &layout::Place,
        drawn: egui::Rect,
        glowing: bool,
    ) -> PanelEvent {
        if place.is_command_tabs_alone() {
            return self.command_islands(ctx, place, drawn, glowing);
        }
        let rect = drawn;
        let panel = place.id();
        let mut event = PanelEvent::Nothing;
        let dragged = self.frames.panel_drag.is_some_and(|d| d.panel == panel);
        let lifted = ui_kit::glide(
            ctx,
            egui::Id::NULL.with(("panel lift", panel)),
            f32::from(u8::from(dragged)),
            ui_kit::QUICK_TIME,
        );
        // Over another panel it is solid, or that one's words would show through its own.
        let over = |(other, at): &(layout::PanelId, egui::Rect)| {
            *other != panel && at.shrink(layout::GAP).intersects(rect)
        };
        let glass = self.settings.glass && !self.frames.drawn_panels.iter().any(over);
        let (frame, pad) = frame_of(place, glass, lifted);
        egui::Area::new(egui::Id::NULL.with(("panel", panel)))
            .fixed_pos(rect.min)
            .order(egui::Order::Middle)
            .constrain(false)
            .show(ctx, |ui| {
                // Nothing a panel holds may spill outside its place.
                ui.set_clip_rect(rect.expand(SHADOW_ROOM));
                // A bar has no title: any empty part of it moves it, so its grip lies under what
                // it holds.
                if place.is_bar()
                    && let Some(grabbed) = self.title_grip(ui, rect, rect, true)
                {
                    event = grabbed;
                }
                // Where the panel is drawn: its place, or wider when what it holds will not fit
                // (the Display panel's view field), so the glow and the resize edges follow the
                // edge that shows rather than cutting through the panel (owner, 22 November 2026).
                let shown = frame
                    .show(ui, |ui| {
                        let inner = rect.size() - egui::Vec2::splat(2.0 * pad);
                        ui.set_min_width(inner.x);
                        ui.set_max_size(inner);
                        if place.is_bar() || place.is_dialog() {
                            place.showing().entry().show(self, ui);
                        } else {
                            self.panel_body(ui, place.showing());
                        }
                        ui.expand_to_include_y(rect.max.y - pad);
                    })
                    .response
                    .rect
                    .union(rect);
                // A dragged panel would merge into this one: it glows inside its edge, most
                // where the mouse is.
                if glowing {
                    ui_kit::glow::merge_glow(ui, shown);
                }
                // Added after the contents, so these sit above the panel's own controls.
                if place.is_dialog() {
                    event = self.dialog_head(ui, place, rect);
                } else if !place.is_bar() {
                    event = self.panel_title(ui, place, rect);
                }
                if let Some(resize) = resize_handles(ui, place, shown) {
                    event = resize;
                }
            });
        event
    }

    /// F12 hides the panels, brings them back, or leaves the Focus view; Shift+F12 goes into that
    /// and out of it. Then the drawing aids' keys.
    fn panel_keys(&mut self, ctx: &egui::Context) {
        let (pressed, shift) =
            ctx.input(|input| (input.key_pressed(egui::Key::F12), input.modifiers.shift));
        if pressed && (shift || self.is_focused()) {
            self.ask_focus(!self.is_focused());
        } else if pressed {
            self.toggle_panels();
        }
        self.aid_keys(ctx);
        self.follow_focus(ctx);
    }

    /// Ends the Focus view and brings hidden panels back, for a panel that is asked for.
    pub(crate) fn show_panels_again(&mut self) {
        self.frames.bare = false;
        if self.is_focused() {
            self.ask_focus(false);
        }
    }

    /// Hides the panels, or brings back those that were showing.
    pub(crate) fn toggle_panels(&mut self) {
        self.frames.bare = !self.frames.bare;
    }

    /// Keeps the panel arrangement for the next session. Losing it only loses the arrangement.
    pub(crate) fn save_layout(&self) {
        if self.benchmark.is_none()
            && !self.startup.pictures_run
            && let Some(file) = layout::file()
        {
            let _ = self.layout.save(&file);
        }
    }

    /// Closes a panel at once and says, quietly in the command bar, where to bring it back:
    /// closing a panel is common and easy to undo, so it no longer asks first (Apple's guidelines;
    /// owner, 23 November 2026).
    pub(crate) fn close_question(&mut self, _ctx: &egui::Context) {
        let Some(panel) = self.closing else {
            return;
        };
        let names: Vec<String> = self
            .layout
            .place(panel)
            .map(|p| {
                p.pieces
                    .iter()
                    .map(|piece| self.text.render(&Message::new(piece.name_key())))
                    .collect()
            })
            .unwrap_or_default();
        self.closing = None;
        self.layout = self.layout.closing(panel);
        self.save_layout();
        let note = self
            .text
            .render(&Message::with("ui.close.done", vec![names.join(", ")]));
        self.processor.note(note);
    }
}

/// The rectangles a dragged panel settles clear of. A whole panel dragged is left out of its own
/// obstacles; a tab pulled out leaves its place where it was, and that place stays one.
fn settle_obstacles(
    placed: &[(layout::PanelId, egui::Rect)],
    drag: Option<PanelDrag>,
) -> Vec<egui::Rect> {
    placed
        .iter()
        .filter(|(panel, _)| drag.is_none_or(|drag| drag.piece.is_some() || drag.panel != *panel))
        .map(|(_, rect)| *rect)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{PanelDrag, closes_without_asking, settle_obstacles};
    use crate::layout::Piece;
    use crate::{egui, layout};

    #[test]
    fn settings_and_command_panels_close_without_asking_the_others_ask() {
        assert!(closes_without_asking(&[Piece::Settings]));
        assert!(closes_without_asking(&[Piece::Print, Piece::Layouts]));
        assert!(!closes_without_asking(&[Piece::Layers]));
        assert!(!closes_without_asking(&[
            Piece::Settings,
            Piece::Properties
        ]));
        assert!(!closes_without_asking(&[]));
    }

    /// While F12 hides the panels, one at the top slides to the top of the whole window, as the
    /// others slide to theirs, and not to where the top bar was (#473).
    #[test]
    fn a_top_panel_hidden_with_the_others_goes_to_the_window_edge() {
        let full = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 900.0));
        let bar = egui::Rect::from_min_max(egui::pos2(24.0, 90.0), egui::pos2(1576.0, 170.0));
        let hidden = layout::slid(bar, layout::Edge::Top, full, 0.0);
        assert!(hidden.max.y <= full.min.y + 0.5, "{hidden:?}");
        let (tab, _) = layout::edge_tab(bar, layout::Edge::Top, full);
        assert_eq!(tab.min.y, full.min.y);
    }

    #[test]
    fn a_tab_pulled_out_settles_clear_of_the_place_it_came_from() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 729.0));
        // Properties, Layers and Layouts share one place as tabs, and Layers is pulled out.
        let shared = layout::Layout::default().merged(Piece::Layouts, Piece::Properties);
        let (placed, _) = shared.arrange(window);
        let source = placed
            .iter()
            .find(|(p, _)| *p == Piece::Properties)
            .unwrap()
            .1;
        let size = egui::vec2(408.0, 360.0);
        // Let go over the left edge of the place it came from.
        let dropped = egui::Rect::from_min_size(source.min - egui::vec2(size.x - 32.0, -3.0), size);
        assert!(dropped.intersects(source));
        let drag = PanelDrag {
            panel: Piece::Properties,
            piece: Some(Piece::Layers),
            grab: egui::Vec2::ZERO,
            size,
        };
        let obstacles = settle_obstacles(&placed, Some(drag));
        assert!(obstacles.contains(&source));
        let settled = layout::settle(dropped, window, &obstacles);
        assert!(
            !settled.intersects(source),
            "{settled:?} settles over {source:?}"
        );
    }

    #[test]
    fn a_panel_dragged_whole_is_left_out_of_its_own_obstacles() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 729.0));
        let (placed, _) = layout::Layout::default().arrange(window);
        let layers = placed
            .iter()
            .find(|(p, _)| *p == Piece::Properties)
            .unwrap()
            .1;
        let drag = PanelDrag {
            panel: Piece::Properties,
            piece: None,
            grab: egui::Vec2::ZERO,
            size: layers.size(),
        };
        let obstacles = settle_obstacles(&placed, Some(drag));
        assert!(!obstacles.contains(&layers));
        assert_eq!(obstacles.len(), placed.len() - 1);
    }
}
