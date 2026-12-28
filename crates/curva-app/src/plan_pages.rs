//! A viewport's plan drawn from its vector page: the marks the PDF prints, drawn on the screen.
//! Behind the `plan_pages` setting, off until the screen and the PDF are shown to match (live-plans
//! spec §2). Only a top view is drawn this way; the other views keep the 3D model.
//!
//! Each viewport keeps the page it last built, and the keeper of the placed plans behind it. A page
//! is built again in the background when what it reads changes; the old page stays on screen until
//! the new one is ready (spec §3). The keeper is what makes a rebuild after an edit cheap: only the
//! objects that changed are placed again.

use crate::*;
use curva_document::State;
use curva_document::style::ViewStyle;
use curva_viewport::page_hatch::{MODEL_VIEW_DENOMINATOR, PageSpace};
use curva_viewport::print::{CutStyle, PlanKeeper, PrintColour, plan_keeper, plan_page};
use curva_viewport::{MeshVertex, StandardView, Vertex, plan_screen};
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// The plan pages of the viewports, one entry per viewport slot, so two plans side by side each keep
/// their own page. The slots belong to one document. When another document is open (a new or opened
/// file), they are all forgotten, so nothing built from the old file shows in the new one, not even
/// for a frame.
#[derive(Default)]
pub(crate) struct PlanPages {
    /// The document the slots were built for.
    identity: Option<u64>,
    slots: [PageCache; VIEW_SLOTS],
    /// The overhead lines of the plan drawn over the model, kept until the model or the cut changes.
    pub(crate) overhead: crate::pane_drawing::OverheadOverlay,
}

impl PlanPages {
    /// The page of viewport `pane` for these inputs: the kept page while it is current, the old page
    /// while a new one is built in the background.
    pub(crate) fn page(
        &mut self,
        pane: usize,
        state: &State,
        identity: u64,
        setup: PlanSetup,
        style: &ViewStyle,
        origin: Point,
    ) -> (Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>) {
        if self.identity != Some(identity) {
            *self = Self {
                identity: Some(identity),
                slots: Default::default(),
                overhead: Default::default(),
            };
        }
        // Layer hiding is not drawn from this view yet, so no layer is left out.
        self.slots[pane].page(state, identity, &[], setup, style, origin)
    }

    /// Forgets viewport `pane`'s page and its keeper, when it no longer shows a plan.
    pub(crate) fn forget(&mut self, pane: usize) {
        self.slots[pane] = PageCache::default();
    }

    /// The objects of each page shown, one list for each viewport that shows one. An edit's preview is
    /// held until every one of these contains the edit (live-plans spec §3).
    pub(crate) fn shown_objects(&self) -> Vec<&[Arc<curva_document::Object>]> {
        self.slots
            .iter()
            .filter_map(|slot| {
                slot.built
                    .as_ref()
                    .map(|built| built.state.objects.as_slice())
            })
            .collect()
    }

    /// Whether any page is being built in the background, so the frames keep coming until it is done.
    pub(crate) fn busy(&self) -> bool {
        self.slots.iter().any(|slot| slot.pending.is_some())
    }
}

/// One viewport's page: the page it has, a rebuild in progress, and the keeper between builds. While
/// a build runs, its keeper is with that build, and comes back to the slot when the build is used.
#[derive(Default)]
pub(crate) struct PageCache {
    built: Option<Built>,
    pending: Option<Receiver<Built>>,
    keeper: Option<PlanKeeper>,
}

/// What a plan page is built from besides the document, the view and the objects: the cut's height,
/// whether the objects' shadows are drawn under the lines (the plan's switch "Show shadows"), and the
/// sun the shadows are cast by (the direction from the ground toward the sun).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PlanSetup {
    pub(crate) cut: f64,
    pub(crate) shadows: bool,
    pub(crate) sun: [f64; 3],
}

impl PlanSetup {
    /// A page cut at `cut`, with no shadows, and the built-in style's sun (150 degrees, 40 up).
    pub(crate) fn at(cut: f64) -> Self {
        Self {
            cut,
            shadows: false,
            sun: crate::shadows::sun_direction(150.0, 40.0),
        }
    }
}

/// A page with the inputs it was built from. Objects are kept as the same `Arc`s, so an object that
/// is edited (or undone or redone) is a new one, which shows by one pointer comparison.
struct Built {
    identity: u64,
    state: State,
    hidden: Vec<u64>,
    setup: PlanSetup,
    style: ViewStyle,
    /// The page itself, in its millimetres; the lines and faces are these, placed on the screen.
    marks: Vec<curva_document::drawing::Mark>,
    /// The point the lines and faces are measured from, as the scene and the camera are.
    origin: Point,
    lines: Arc<Vec<Vertex>>,
    faces: Arc<Vec<MeshVertex>>,
    /// The keeper the page was built with, until it is taken back into its slot.
    keeper: Option<PlanKeeper>,
}

impl Built {
    /// The page for these inputs, built with `keeper` (or a new one). Pure apart from the keeper, so
    /// it can run on another thread.
    #[allow(clippy::cast_possible_truncation)]
    fn build(
        state: State,
        identity: u64,
        hidden: Vec<u64>,
        setup: PlanSetup,
        style: ViewStyle,
        origin: Point,
        keeper: Option<PlanKeeper>,
    ) -> Self {
        let mut keeper = keeper.unwrap_or_else(|| plan_keeper(&state));
        let unit_mm = state.unit.millimetres();
        let project = |point: Point| Some([point[0] * unit_mm, point[1] * unit_mm]);
        // The shadows come first, so the plan's lines are drawn over them.
        let mut marks = crate::shadows::page_shadows(&state, setup.shadows, setup.sun);
        marks.extend(plan_page(
            &mut keeper,
            &state,
            setup.cut,
            &hidden,
            &project,
            None,
            PageSpace::Model,
            MODEL_VIEW_DENOMINATOR,
            PrintColour::Display,
            Some(CutStyle::of_view(&style)),
        ));
        let mut built = Self {
            identity,
            state,
            hidden,
            setup,
            style,
            marks,
            origin,
            lines: Arc::default(),
            faces: Arc::default(),
            keeper: Some(keeper),
        };
        built.place(origin);
        built
    }

    /// Places the page's lines and faces on the screen, measured from `origin`.
    fn place(&mut self, origin: Point) {
        let unit_mm = self.state.unit.millimetres();
        // The page is in millimetres on paper; the screen draws model units, so this undoes `project`.
        let to_screen = |page: [f64; 2]| plan_screen::page_to_screen(page, unit_mm, origin);
        self.lines = Arc::new(plan_screen::page_vertices(&self.marks, &to_screen));
        self.faces = Arc::new(plan_screen::page_faces(&self.marks, &to_screen));
        self.origin = origin;
    }

    fn pages(&self) -> (Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>) {
        (Arc::clone(&self.lines), Arc::clone(&self.faces))
    }

    /// Whether the page was built for this setup: the document, the cut, the hidden layers, the whole
    /// plan style (its widths, colours, hatches and heights), and the document parts that set how
    /// objects draw. The objects themselves may have changed; see `matches`.
    fn same_setup(
        &self,
        state: &State,
        identity: u64,
        hidden: &[u64],
        setup: PlanSetup,
        style: &ViewStyle,
    ) -> bool {
        self.identity == identity
            && self.setup == setup
            && self.hidden == hidden
            && self.style == *style
            && same_setting(&self.state, state)
    }

    /// Whether this page is current: the same setup, and the same objects.
    fn matches(
        &self,
        state: &State,
        identity: u64,
        hidden: &[u64],
        setup: PlanSetup,
        style: &ViewStyle,
    ) -> bool {
        self.same_setup(state, identity, hidden, setup, style) && same_objects(&self.state, state)
    }
}

/// Whether the document parts that set how objects draw are unchanged: the layers, linetypes, hatch
/// patterns, clipping planes, levels, blocks and unit, by value. Object colours and patterns come from
/// these, so they are covered too.
fn same_setting(built: &State, now: &State) -> bool {
    built.unit == now.unit
        && built.layers == now.layers
        && built.linetypes == now.linetypes
        && built.hatch_patterns == now.hatch_patterns
        && built.clipping_planes == now.clipping_planes
        && built.levels == now.levels
        && built.blocks == now.blocks
}

/// Whether the objects are the same ones, each the same `Arc`.
fn same_objects(built: &State, now: &State) -> bool {
    built.objects.len() == now.objects.len()
        && built
            .objects
            .iter()
            .zip(&now.objects)
            .all(|(a, b)| Arc::ptr_eq(a, b))
}

impl PageCache {
    fn page(
        &mut self,
        state: &State,
        identity: u64,
        hidden: &[u64],
        setup: PlanSetup,
        style: &ViewStyle,
        origin: Point,
    ) -> (Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>) {
        self.take_finished(state, identity, hidden, setup, style);
        let same_setup = self
            .built
            .as_ref()
            .is_some_and(|built| built.same_setup(state, identity, hidden, setup, style));
        if !same_setup {
            // The cut, view, style or document setting changed, so the kept results were made for
            // other inputs and go; the next build starts from an empty keeper.
            self.keeper = None;
        }
        if self.built.is_none() {
            // Nothing is on screen yet, so the first page is built here rather than shown empty.
            let mut built = Built::build(
                state.clone(),
                identity,
                hidden.to_vec(),
                setup,
                style.clone(),
                origin,
                self.keeper.take(),
            );
            self.keeper = built.keeper.take();
            let pages = built.pages();
            self.built = Some(built);
            return pages;
        }
        let current = self
            .built
            .as_ref()
            .is_some_and(|built| built.matches(state, identity, hidden, setup, style));
        if !current && self.pending.is_none() {
            // The old page stays on screen while the new one is built.
            self.pending = Some(spawn(
                state.clone(),
                identity,
                hidden.to_vec(),
                setup,
                style.clone(),
                origin,
                self.keeper.take(),
            ));
        }
        let Some(built) = self.built.as_mut() else {
            return PageDrawing::default();
        };
        // The scene is measured from another point after some edits. The page on screen moves with it
        // at once, or it would be drawn beside the model until its next build is ready.
        if built.origin != origin {
            built.place(origin);
        }
        built.pages()
    }

    /// Takes the page a background build has finished, if it has. A build for another document, cut,
    /// hidden layers, style or setting is dropped. One for the same setup is shown even when an object
    /// has changed since it began, since it is newer than the page on screen; the next frame then
    /// starts the build for the current objects.
    fn take_finished(
        &mut self,
        state: &State,
        identity: u64,
        hidden: &[u64],
        setup: PlanSetup,
        style: &ViewStyle,
    ) {
        let Some(receiver) = &self.pending else {
            return;
        };
        match receiver.try_recv() {
            Ok(mut built) => {
                self.pending = None;
                if built.same_setup(state, identity, hidden, setup, style) {
                    self.keeper = built.keeper.take();
                    self.built = Some(built);
                }
            }
            Err(TryRecvError::Empty) => {}
            // The build stopped without a page; the next frame asks for it again.
            Err(TryRecvError::Disconnected) => self.pending = None,
        }
    }
}

/// Builds a page on its own thread, so the frames keep drawing the old page meanwhile.
fn spawn(
    state: State,
    identity: u64,
    hidden: Vec<u64>,
    setup: PlanSetup,
    style: ViewStyle,
    origin: Point,
    keeper: Option<PlanKeeper>,
) -> Receiver<Built> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        // If the pane has gone, nobody waits for the page, so it is dropped.
        let _ = sender.send(Built::build(
            state, identity, hidden, setup, style, origin, keeper,
        ));
    });
    receiver
}

/// A viewport's page as drawn: its lines, then its faces.
type PageDrawing = (Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>);

impl Curva {
    /// Whether plan pane `pane` shows what lies above its cut: the switch of the saved view it shows,
    /// or the pane's own when it is not a saved view.
    pub(crate) fn pane_shows_above(&self, pane: usize) -> bool {
        match self.panes[pane].named.as_deref() {
            Some(name) if self.doc.saved_view(name).is_some() => self.doc.shows_above(name),
            _ => !self.panes[pane].plan_above_off,
        }
    }

    /// Whether plan pane `pane` draws the shadows of its objects under its lines. Off by default; kept
    /// in memory per pane, not in the document (saved views get it later).
    pub(crate) fn pane_shows_shadows(&self, pane: usize) -> bool {
        self.panes[pane].plan_shadows
    }

    /// Sets the plan switch "Show shadows" of plan pane `pane`.
    pub(crate) fn set_pane_shows_shadows(&mut self, pane: usize, shown: bool) {
        self.panes[pane].plan_shadows = shown;
    }

    /// Sets the plan switch "Show what is above" of plan pane `pane`: kept on its saved view when it
    /// shows one, otherwise on the pane.
    pub(crate) fn set_pane_shows_above(&mut self, pane: usize, shown: bool) {
        match self.panes[pane].named.clone() {
            Some(name) if self.doc.saved_view(&name).is_some() => {
                self.doc.set_shows_above(&name, shown);
            }
            _ => self.panes[pane].plan_above_off = !shown,
        }
    }

    /// The lines and faces viewport `pane` draws from its plan's page, or `None` when the setting is
    /// off, the pane is not a top view, or it shows a sheet.
    pub(crate) fn plan_page_drawing(&self, pane: usize) -> Option<PageDrawing> {
        let mut pages = self.plan_pages.borrow_mut();
        if !self.settings.plan_pages
            || self.shows_sheet(pane)
            || self.panes[pane].view != StandardView::Top
        {
            pages.forget(pane);
            return None;
        }
        let state = self.doc.state();
        // The cut is the level's elevation plus the plan height of the pane's style, or of the
        // standard style when the pane has none; a model without a level cuts from height zero.
        let mut style = crate::styles::style_of(&self.doc, &self.panes[pane]).into_owned();
        // The plan's switch "Show what is above": off hides what lies above the cut, as the style's
        // Above setting does, so the plan and its page are built as one.
        if !self.pane_shows_above(pane) {
            style.drawings.above = curva_document::style::Above::Hide;
        }
        let unit_mm = state.unit.millimetres();
        let cut = plan_screen::pane_plan_cut(
            state.levels.current(),
            style.drawings.cut.plan_height,
            unit_mm,
        );
        let origin = self.drawing.origin;
        let setup = PlanSetup {
            cut,
            shadows: self.pane_shows_shadows(pane),
            sun: self.pane_sun(pane, &style),
        };
        Some(pages.page(pane, state, self.doc.identity(), setup, &style, origin))
    }

    /// The sun plan pane `pane`'s shadows are cast by: its saved view's own sun when it shows one, else
    /// the sun of its style (compass and height, in degrees).
    fn pane_sun(&self, pane: usize, style: &ViewStyle) -> [f64; 3] {
        let view_sun = self.panes[pane]
            .named
            .as_deref()
            .and_then(|name| self.doc.saved_view(name))
            .and_then(|view| view.sun);
        let [compass, height] =
            view_sun.unwrap_or([f64::from(style.sun.compass), f64::from(style.sun.height)]);
        crate::shadows::sun_direction(compass, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn sample() -> Document {
        let mut doc = Document::default();
        doc.add_level("Ground", 0.0);
        doc
    }

    fn built(doc: &Document, style: &ViewStyle) -> Built {
        Built::build(
            doc.state().clone(),
            doc.identity(),
            Vec::new(),
            PlanSetup::at(1200.0),
            style.clone(),
            [0.0; 3],
            None,
        )
    }

    fn a_line(doc: &mut Document, end: f64) {
        doc.add(Curve::line([0.0; 3], [end, 0.0, 0.0]).unwrap());
    }

    #[test]
    fn nothing_changed_keeps_the_page() {
        let doc = sample();
        let style = ViewStyle::default();
        assert!(built(&doc, &style).matches(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1200.0),
            &style
        ));
    }

    #[test]
    fn an_added_object_changes_the_page() {
        let mut doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        a_line(&mut doc, 1000.0);
        assert!(!page.matches(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1200.0),
            &style
        ));
    }

    #[test]
    fn a_changed_layer_changes_the_page() {
        let mut doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        let layer = doc.state().current_layer;
        doc.set_layer_colour(layer, [1.0, 0.0, 0.0]);
        assert!(!page.matches(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1200.0),
            &style
        ));
    }

    #[test]
    fn a_changed_level_changes_the_page() {
        let mut doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        let level = doc
            .state()
            .levels
            .current()
            .map(|level| level.id)
            .unwrap_or_default();
        doc.set_level_elevation(level, 300.0);
        assert!(!page.matches(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1200.0),
            &style
        ));
    }

    #[test]
    fn a_changed_cut_or_hidden_layer_changes_the_page() {
        let doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        assert!(!page.matches(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1300.0),
            &style
        ));
        assert!(!page.matches(
            doc.state(),
            doc.identity(),
            &[3],
            PlanSetup::at(1200.0),
            &style
        ));
    }

    #[test]
    fn a_changed_plan_height_changes_the_page() {
        let doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        let mut taller = style.clone();
        taller.drawings.cut.plan_height += 0.3;
        assert!(!page.matches(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1200.0),
            &taller
        ));
    }

    #[test]
    fn a_changed_plan_line_width_changes_the_page() {
        let doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        let mut thicker = style.clone();
        thicker.drawings.cut.width += 0.5;
        assert!(!page.matches(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1200.0),
            &thicker
        ));
    }

    #[test]
    fn a_changed_hatch_scale_changes_the_page() {
        let doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        let mut scaled = style.clone();
        scaled.drawings.cut.hatch_scale += 1.0;
        assert!(!page.matches(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1200.0),
            &scaled
        ));
    }

    #[test]
    fn another_document_changes_the_page_even_when_its_contents_match() {
        let doc = sample();
        let other = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        assert!(!page.matches(
            other.state(),
            other.identity(),
            &[],
            PlanSetup::at(1200.0),
            &style
        ));
    }

    #[test]
    fn two_panes_keep_their_own_pages() {
        let doc = sample();
        let style = ViewStyle::default();
        let mut pages = PlanPages::default();
        let (first, _) = pages.page(
            0,
            doc.state(),
            doc.identity(),
            PlanSetup::at(1200.0),
            &style,
            [0.0; 3],
        );
        pages.page(
            1,
            doc.state(),
            doc.identity(),
            PlanSetup::at(1300.0),
            &style,
            [0.0; 3],
        );
        let (again, _) = pages.page(
            0,
            doc.state(),
            doc.identity(),
            PlanSetup::at(1200.0),
            &style,
            [0.0; 3],
        );
        assert!(
            Arc::ptr_eq(&first, &again),
            "pane 0 keeps its page while pane 1 shows another"
        );
    }

    #[test]
    fn a_new_document_clears_every_pane() {
        let first = sample();
        let second = sample();
        let style = ViewStyle::default();
        let mut pages = PlanPages::default();
        let (old, _) = pages.page(
            0,
            first.state(),
            first.identity(),
            PlanSetup::at(1200.0),
            &style,
            [0.0; 3],
        );
        let (new, _) = pages.page(
            0,
            second.state(),
            second.identity(),
            PlanSetup::at(1200.0),
            &style,
            [0.0; 3],
        );
        assert!(
            !Arc::ptr_eq(&old, &new),
            "nothing built from the old file is shown"
        );
    }

    #[test]
    fn a_build_for_another_setup_or_document_is_dropped() {
        let doc = sample();
        let other = sample();
        let style = ViewStyle::default();
        let mut cache = PageCache::default();
        let (current, _) = cache.page(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1200.0),
            &style,
            [0.0; 3],
        );
        // A build begun for another cut, and one begun for another document, both finish now.
        let stale = [
            Built::build(
                doc.state().clone(),
                doc.identity(),
                Vec::new(),
                PlanSetup::at(1300.0),
                style.clone(),
                [0.0; 3],
                None,
            ),
            Built::build(
                other.state().clone(),
                other.identity(),
                Vec::new(),
                PlanSetup::at(1200.0),
                style.clone(),
                [0.0; 3],
                None,
            ),
        ];
        for finished in stale {
            let (sender, receiver) = mpsc::channel();
            let _ = sender.send(finished);
            cache.pending = Some(receiver);
            let (again, _) = cache.page(
                doc.state(),
                doc.identity(),
                &[],
                PlanSetup::at(1200.0),
                &style,
                [0.0; 3],
            );
            assert!(Arc::ptr_eq(&current, &again), "the stale page is not shown");
            assert!(cache.pending.is_none(), "and is not kept");
        }
    }

    #[test]
    fn edits_faster_than_builds_show_the_finished_page_and_start_the_next() {
        let mut doc = sample();
        let style = ViewStyle::default();
        let mut cache = PageCache::default();
        let (first, _) = cache.page(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1200.0),
            &style,
            [0.0; 3],
        );
        // A build for the state after one edit finishes, but a second edit has arrived since it began.
        a_line(&mut doc, 1000.0);
        let finished = Built::build(
            doc.state().clone(),
            doc.identity(),
            Vec::new(),
            PlanSetup::at(1200.0),
            style.clone(),
            [0.0; 3],
            None,
        );
        let expected = finished.pages().0;
        a_line(&mut doc, 2000.0);
        let (sender, receiver) = mpsc::channel();
        let _ = sender.send(finished);
        cache.pending = Some(receiver);
        let (shown, _) = cache.page(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1200.0),
            &style,
            [0.0; 3],
        );
        assert!(
            Arc::ptr_eq(&shown, &expected),
            "the finished page is shown, one edit behind"
        );
        assert!(
            !Arc::ptr_eq(&shown, &first),
            "and it replaces the older page"
        );
        assert!(
            cache.pending.is_some(),
            "the build for the current objects is started at once"
        );
    }

    #[test]
    fn a_changed_cut_empties_the_keeper() {
        let doc = sample();
        let style = ViewStyle::default();
        let mut cache = PageCache::default();
        cache.page(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1200.0),
            &style,
            [0.0; 3],
        );
        assert!(
            cache.keeper.is_some(),
            "the first build leaves its keeper behind"
        );
        cache.page(
            doc.state(),
            doc.identity(),
            &[],
            PlanSetup::at(1300.0),
            &style,
            [0.0; 3],
        );
        assert!(
            cache.keeper.is_none(),
            "a new cut starts from an empty keeper"
        );
    }

    /// The page the keeper gives is the page a build from scratch gives, line for line and face for
    /// face, so a move, a delete and an undo leave no stale piece behind (live-plans spec §5).
    fn same_as_from_scratch(state: &State, identity: u64, keeper: &mut Option<PlanKeeper>) {
        let style = ViewStyle::default();
        let built = Built::build(
            state.clone(),
            identity,
            Vec::new(),
            500.0,
            style.clone(),
            [0.0; 3],
            keeper.take(),
        );
        let scratch = Built::build(
            state.clone(),
            identity,
            Vec::new(),
            500.0,
            style,
            [0.0; 3],
            None,
        );
        assert!(
            built.lines == scratch.lines,
            "the lines differ from a page built from scratch"
        );
        assert!(
            built.faces == scratch.faces,
            "the faces differ from a page built from scratch"
        );
        *keeper = built.keeper;
    }

    #[test]
    fn a_page_as_it_changes_equals_one_built_from_scratch() {
        let mut doc = sample();
        doc.add(curva_kernel::Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
        doc.add(curva_kernel::Curve::line([0.0, 5.0, 0.0], [1000.0, 5.0, 0.0]).unwrap());
        let identity = doc.identity();
        let mut keeper = None;
        same_as_from_scratch(doc.state(), identity, &mut keeper);
        // A move: the first line is shorter and shifted.
        let mut moved = doc.state().clone();
        let first = moved.objects[0].id;
        Arc::make_mut(&mut moved.objects[0]).shape = curva_document::Shape::Curve(
            curva_kernel::Curve::line([2.0, 0.0, 0.0], [600.0, 3.0, 0.0]).unwrap(),
        );
        same_as_from_scratch(&moved, identity, &mut keeper);
        // A delete of the second line.
        let second = doc.state().objects[1].id;
        // A command records its change for undo when it ends; a direct removal must do the same.
        let before = doc.state().clone();
        doc.remove(&[second]);
        doc.record_change(before);
        same_as_from_scratch(doc.state(), identity, &mut keeper);
        // An undo brings the second line back, as the state it was.
        assert!(doc.undo(), "the delete can be undone");
        same_as_from_scratch(doc.state(), identity, &mut keeper);
        assert!(doc.state().objects.iter().any(|object| object.id == second));
        assert_ne!(first, second);
    }

    #[test]
    fn the_cut_lines_take_the_views_width_and_colour() {
        let mut style = ViewStyle::default();
        style.drawings.cut.width = 0.7;
        style.drawings.cut.colour = curva_document::style::Colour([255, 0, 0]);
        let cut = CutStyle::of_view(&style);
        assert_eq!(cut.colour, [1.0, 0.0, 0.0]);
        assert!((cut.width - 0.7).abs() < 1e-6);
    }

    #[test]
    fn a_pane_that_stops_showing_a_plan_forgets_its_page() {
        let doc = sample();
        let style = ViewStyle::default();
        let mut pages = PlanPages::default();
        let (first, _) = pages.page(
            0,
            doc.state(),
            doc.identity(),
            PlanSetup::at(1200.0),
            &style,
            [0.0; 3],
        );
        pages.forget(0);
        let (again, _) = pages.page(
            0,
            doc.state(),
            doc.identity(),
            PlanSetup::at(1200.0),
            &style,
            [0.0; 3],
        );
        assert!(!Arc::ptr_eq(&first, &again));
    }

    /// The page is measured from the point the scene is: a wall fifty kilometres out is drawn, from a
    /// point beside it, as the same wall at the model's origin is, and a page already on screen moves
    /// with that point at once, before anything is built again.
    #[test]
    fn a_page_is_measured_from_the_scenes_origin() {
        let style = ViewStyle::default();
        let wall_at = |start: &str, end: &str| {
            let mut doc = sample();
            run_lines(&mut doc, &["wall", start, end, ""]);
            doc
        };
        // The low and high corners of what is drawn; the wall's hatch lines keep their place in the
        // model, so they fall differently in the two walls.
        let drawn = |cache: &mut PageCache, doc: &Document, origin: Point| {
            let (lines, _) = cache.page(
                doc.state(),
                doc.identity(),
                &[],
                PlanSetup::at(1200.0),
                &style,
                origin,
            );
            assert!(cache.pending.is_none(), "nothing is built again");
            assert!(!lines.is_empty(), "the wall is drawn");
            let ends = |k: usize| lines.iter().map(move |vertex| vertex.position[k]);
            [0, 1].map(|k| {
                [
                    ends(k).fold(f32::MAX, f32::min),
                    ends(k).fold(f32::MIN, f32::max),
                ]
            })
        };
        let near = wall_at("0,0", "5000,0");
        let far = wall_at("50000000,50000000", "50005000,50000000");
        let (mut here, mut there) = (PageCache::default(), PageCache::default());
        for [x, y] in [[0.0, 0.0], [1000.0, -2000.0]] {
            let a = drawn(&mut here, &near, [x, y, 0.0]);
            let b = drawn(&mut there, &far, [50_000_000.0 + x, 50_000_000.0 + y, 0.0]);
            let same = (a.iter().flatten())
                .zip(b.iter().flatten())
                .all(|(a, b)| (a - b).abs() < 0.01);
            assert!(same, "from {x}, {y}: {a:?} and {b:?}");
            assert!((a[0][0] + x as f32).abs() < 1.0, "from {x}: {a:?}");
        }
    }

    fn run_lines(doc: &mut curva_document::Document, lines: &[&str]) {
        let mut processor = curva_commands::Processor::default();
        for line in lines {
            processor.submit(doc, line);
        }
    }

    #[test]
    fn a_window_above_the_cut_has_no_cut_lines_and_the_wall_is_unchanged() {
        let mut doc = sample();
        run_lines(&mut doc, &["wall", "height", "3000", "0,0", "5000,0", ""]);
        run_lines(
            &mut doc,
            &["window", "height", "600", "sill", "2000", "2000,300", ""],
        );
        let state = doc.state();
        let objects: Vec<&curva_document::Object> = state.objects.iter().map(|o| &**o).collect();
        assert_eq!(objects.len(), 2, "a wall and a window");
        let keep = |_: &[curva_kernel::Point]| true;
        let low = curva_viewport::print::plan::placed_sheet_cut(
            state,
            None,
            Some(1200.0),
            &objects,
            &keep,
        );
        let high = curva_viewport::print::plan::placed_sheet_cut(
            state,
            None,
            Some(2300.0),
            &objects,
            &keep,
        );
        let (wall_low, wall_high) = (low[0].as_ref().unwrap(), high[0].as_ref().unwrap());
        assert_eq!(wall_low.regions.len(), wall_high.regions.len());
        assert_eq!(wall_low.cut_outlines.len(), wall_high.cut_outlines.len());
        // What is drawn: the lines, the cut outlines and the parts below the cut, drawn dashed.
        let drawn = |placed: &curva_viewport::print::plan::Placed| {
            placed.lines.len() + placed.cut_outlines.len() + placed.below.len()
        };
        let (window_low, window_high) = (low[1].as_ref().unwrap(), high[1].as_ref().unwrap());
        assert!(drawn(window_high) > drawn(window_low));
    }

    /// The lines and fills of a page, each as its points, width and dashes; a fill's points are all its
    /// contours' points together. The sheet's own frame is left out.
    fn page_items(
        marks: &[curva_document::drawing::Mark],
        frame: u64,
    ) -> Vec<(Vec<[f64; 2]>, f64, Vec<f64>)> {
        use curva_document::drawing::Mark;
        marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line {
                    points,
                    width,
                    dashes,
                    source,
                    ..
                } if *source != Some(frame) => Some((points.clone(), *width, dashes.clone())),
                Mark::Fill { contours, .. } => Some((contours.concat(), 0.0, Vec::new())),
                Mark::Hatch { rings, source, .. } if *source != Some(frame) => {
                    Some((rings.concat(), 0.0, Vec::new()))
                }
                _ => None,
            })
            .collect()
    }

    /// A wall corner, a door, a window and a slab, cut by a level plane: its printed plan on a sheet, at
    /// 1:50 and 1:100 with the detail off the sheet's origin, is the screen's plan page of the same cut, each
    /// point within 0.01 mm where the detail's camera puts it. Every screen item is found on paper with the
    /// same width and dashes, and the counts agree. Written, not run.
    #[test]
    fn a_printed_plan_matches_the_screen_page_at_its_scale() {
        use curva_architecture::builder::rebuild;
        use curva_architecture::doors::DOOR_TYPE;
        use curva_architecture::walls::{WALL_TYPE, WallSettings};
        use curva_architecture::windows::WINDOW_TYPE;
        use curva_document::clipping::{ClipView, ClippingPlane, SectionFill};
        use curva_document::layouts::Detail;
        use curva_document::opo::{Host, OpoObject, PATH};
        use curva_document::{Document, Unit};
        use curva_kernel::{Body, Curve};
        use curva_viewport::Camera;
        use curva_viewport::print::{PrintColour, layout_drawing, plan_keeper, plan_page};

        for denominator in [50.0, 100.0] {
            let mut doc = Document::default();
            doc.set_unit(Unit::Millimetres, false);
            doc.set_opo_builder(Some(rebuild));
            // Two walls meeting at a corner, a door in the first and a window in the second.
            let mut wall = OpoObject::new(WALL_TYPE).with_input(
                PATH,
                vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]],
            );
            wall.values = WallSettings::default().values();
            let wall = doc.add_opo(wall);
            let door = OpoObject::new(DOOR_TYPE).hosted(Host {
                wall,
                ..Host::new(0, 2000.0)
            });
            doc.add_opo(door);
            let window = OpoObject::new(WINDOW_TYPE).hosted(Host {
                wall,
                ..Host::new(0, 2500.0)
            });
            doc.add_opo(window);
            // A slab above the cut, as a block.
            doc.add_body(Body::cuboid([-200.0, -200.0, 2900.0], [4400.0, 3400.0, 200.0]).unwrap());
            doc.refresh_history();

            // The sheet: a detail framed 20–180 mm, at the scale, with the level plane at 1000 mm.
            let paper = curva_document::layouts::paper_size("A4").unwrap();
            let sheet = doc.add_layout("Plan".to_owned(), paper, true);
            doc.set_space(Some(sheet));
            let frame_corners = vec![
                [20.0, 20.0, 0.0],
                [180.0, 20.0, 0.0],
                [180.0, 180.0, 0.0],
                [20.0, 180.0, 0.0],
            ];
            let frame = doc.add(Curve::polyline(frame_corners, true).unwrap());
            doc.add_detail(
                sheet,
                Detail {
                    frame,
                    projection: "Top".to_owned(),
                    target: [2000.0, 1500.0, 0.0],
                    distance: 8000.0,
                    scale: Some(1.0 / denominator),
                    display: "Wireframe".to_owned(),
                    locked: false,
                    hidden_layers: Vec::new(),
                    look: None,
                },
            );
            let level = doc.add(
                Curve::polyline(
                    vec![
                        [-1000.0, -1000.0, 1000.0],
                        [6000.0, -1000.0, 1000.0],
                        [6000.0, 5000.0, 1000.0],
                        [-1000.0, 5000.0, 1000.0],
                    ],
                    true,
                )
                .unwrap(),
            );
            doc.add_clipping_plane(ClippingPlane {
                frame: level,
                flipped: true,
                views: vec![ClipView::Detail(frame)],
                section: SectionFill::Solid([0.0; 3]),
                hatch: None,
            });
            doc.set_space(None);

            let printed = layout_drawing(
                &doc,
                sheet,
                &curva_document::fields::FieldContext::default(),
                PrintColour::Display,
            )
            .unwrap()
            .page
            .marks;
            let kinds = |marks: &[curva_document::drawing::Mark]| {
                let count = |f: fn(&curva_document::drawing::Mark) -> bool| {
                    marks.iter().filter(|m| f(m)).count()
                };
                (
                    count(|m| matches!(m, curva_document::drawing::Mark::Line { .. })),
                    count(|m| matches!(m, curva_document::drawing::Mark::Fill { .. })),
                    count(|m| matches!(m, curva_document::drawing::Mark::Hatch { .. })),
                )
            };
            let _ = kinds;
            let printed_raw = printed.clone();
            let printed_kinds = kinds(&printed);
            let printed = page_items(&printed, frame);

            // Where the detail's camera puts a model point on the sheet, as printing does.
            let (detail, [low, high]) = doc.details_on(sheet).remove(0);
            let model_height = (high[1] - low[1]) * 1.0 * denominator;
            let camera = Camera::of_detail(&detail, model_height);
            let size = [(high[0] - low[0]), (high[1] - low[1])];
            let corner = [low[0], high[1]];
            let on_paper = |q: [f64; 2]| {
                let p = [q[0], q[1], 0.0];
                camera
                    .project(p, size)
                    .map(|[x, y]| [corner[0] + x, corner[1] - y])
                    .unwrap()
            };
            // The screen's page of the same cut, placed on the sheet by the same camera as printing.
            let state = doc.state();
            let project = |p: curva_kernel::Point| Some(on_paper([p[0], p[1]]));
            let mut keeper = plan_keeper(state);
            let screen = plan_page(
                &mut keeper,
                state,
                1000.0,
                &[],
                &project,
                None,
                PageSpace::Sheet,
                denominator,
                PrintColour::Display,
                None,
            );
            let screen_kinds = kinds(&screen);
            let screen_raw = screen.clone();
            let screen = page_items(&screen, frame);

            assert_eq!(
                printed.len(),
                screen.len(),
                "1:{denominator}: item count, printed {printed_kinds:?} screen {screen_kinds:?}"
            );
            // The same picture, drawn as segments: a run may be split at other points, or drawn
            // from its other end, so each screen segment must lie on a printed one.
            type Item = (Vec<[f64; 2]>, f64, Vec<f64>);
            let segments = |items: &[Item]| {
                let mut out = Vec::new();
                for (points, width, dashes) in items {
                    for pair in points.windows(2) {
                        out.push((pair[0], pair[1], *width, dashes.clone()));
                    }
                }
                out
            };
            // A screen segment is on paper when its middle lies on a printed segment of its weight.
            let on_segment = |m: [f64; 2], p: [f64; 2], q: [f64; 2]| {
                let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 {
                    (((m[0] - p[0]) * dx + (m[1] - p[1]) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let c = [p[0] + t * dx, p[1] + t * dy];
                (c[0] - m[0]).abs() < 0.01 && (c[1] - m[1]).abs() < 0.01
            };
            // Lines only: a fill or hatch is an item of its own (checked above), not an outline drawn.
            let drawn_lines = |marks: &[curva_document::drawing::Mark]| {
                curva_document::drawing::with_strokes(marks)
                    .iter()
                    .filter_map(|mark| match mark {
                        curva_document::drawing::Mark::Line {
                            points,
                            width,
                            dashes,
                            source,
                            ..
                        } if *source != Some(frame) => {
                            Some((points.clone(), *width, dashes.clone()))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            let printed_segments = segments(&drawn_lines(&printed_raw));
            for (a, b, width, dashes) in segments(&drawn_lines(&screen_raw)) {
                let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                let found = printed_segments
                    .iter()
                    .any(|(p, q, w, d)| *w == width && *d == dashes && on_segment(mid, *p, *q));
                assert!(
                    found,
                    "1:{denominator}: no printed segment at {a:?} to {b:?} w={width} d={dashes:?}"
                );
            }
        }
    }
}
