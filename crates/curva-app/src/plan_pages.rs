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
use curva_document::fields::FieldContext;
use curva_document::style::ViewStyle;
use curva_viewport::page_hatch::MODEL_VIEW_DENOMINATOR;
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
    /// The fields a page's annotations are worked out with: the file's and the time now.
    fields: FieldContext,
}

impl PlanPages {
    /// The page of viewport `pane` for these inputs: the kept page while it is current, the old page
    /// while a new one is built in the background.
    pub(crate) fn page(
        &mut self,
        pane: usize,
        state: &State,
        identity: u64,
        cut: f64,
        style: &ViewStyle,
    ) -> (Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>) {
        if self.identity != Some(identity) {
            *self = Self {
                identity: Some(identity),
                slots: Default::default(),
            };
        }
        // Layer hiding is not drawn from this view yet, so no layer is left out.
        self.slots[pane].page(state, identity, &[], cut, style, &self.fields)
    }

    /// Sets the fields the pages built from now on are worked out with.
    pub(crate) fn set_fields(&mut self, fields: FieldContext) {
        self.fields = fields;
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

/// A page with the inputs it was built from. Objects are kept as the same `Arc`s, so an object that
/// is edited (or undone or redone) is a new one, which shows by one pointer comparison.
struct Built {
    identity: u64,
    state: State,
    hidden: Vec<u64>,
    cut: f64,
    style: ViewStyle,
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
        cut: f64,
        style: ViewStyle,
        keeper: Option<PlanKeeper>,
        fields: FieldContext,
    ) -> Self {
        let mut keeper = keeper.unwrap_or_else(|| plan_keeper(&state));
        let unit_mm = state.unit.millimetres();
        let project = |point: Point| Some([point[0] * unit_mm, point[1] * unit_mm]);
        let marks = plan_page(
            &mut keeper,
            &state,
            cut,
            &hidden,
            &project,
            None,
            MODEL_VIEW_DENOMINATOR,
            PrintColour::Display,
            Some(CutStyle::of_view(&style)),
            &fields,
        );
        // The page is in millimetres on paper; the screen draws model units, so this undoes `project`.
        let to_screen = |page: [f64; 2]| plan_screen::page_to_screen(page, unit_mm);
        let lines = plan_screen::page_vertices(&marks, &to_screen);
        let faces = plan_screen::page_faces(&marks, &to_screen);
        Self {
            identity,
            state,
            hidden,
            cut,
            style,
            lines: Arc::new(lines),
            faces: Arc::new(faces),
            keeper: Some(keeper),
        }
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
        cut: f64,
        style: &ViewStyle,
    ) -> bool {
        self.identity == identity
            && self.cut.to_bits() == cut.to_bits()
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
        cut: f64,
        style: &ViewStyle,
    ) -> bool {
        self.same_setup(state, identity, hidden, cut, style) && same_objects(&self.state, state)
    }
}

/// Whether the document parts that set how objects draw are unchanged: the layers, linetypes, hatch
/// patterns, clipping planes, levels, blocks, unit, annotation styles and the length display, by value.
/// Object colours and patterns come from these, so they are covered too; so are the dimension and
/// text styles an annotation draws with, and the document text its fields read.
fn same_setting(built: &State, now: &State) -> bool {
    built.unit == now.unit
        && built.layers == now.layers
        && built.linetypes == now.linetypes
        && built.hatch_patterns == now.hatch_patterns
        && built.clipping_planes == now.clipping_planes
        && built.levels == now.levels
        && built.blocks == now.blocks
        && built.annotation_styles == now.annotation_styles
        && built.current_annotation_style == now.current_annotation_style
        && built.length_display == now.length_display
        && built.document_text == now.document_text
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
        cut: f64,
        style: &ViewStyle,
        fields: &FieldContext,
    ) -> (Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>) {
        self.take_finished(state, identity, hidden, cut, style);
        let same_setup = self
            .built
            .as_ref()
            .is_some_and(|built| built.same_setup(state, identity, hidden, cut, style));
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
                cut,
                style.clone(),
                self.keeper.take(),
                fields.clone(),
            );
            self.keeper = built.keeper.take();
            let pages = built.pages();
            self.built = Some(built);
            return pages;
        }
        let current = self
            .built
            .as_ref()
            .is_some_and(|built| built.matches(state, identity, hidden, cut, style));
        if !current && self.pending.is_none() {
            // The old page stays on screen while the new one is built.
            self.pending = Some(spawn(
                state.clone(),
                identity,
                hidden.to_vec(),
                cut,
                style.clone(),
                self.keeper.take(),
                fields.clone(),
            ));
        }
        self.built.as_ref().map(Built::pages).unwrap_or_default()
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
        cut: f64,
        style: &ViewStyle,
    ) {
        let Some(receiver) = &self.pending else {
            return;
        };
        match receiver.try_recv() {
            Ok(mut built) => {
                self.pending = None;
                if built.same_setup(state, identity, hidden, cut, style) {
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
    cut: f64,
    style: ViewStyle,
    keeper: Option<PlanKeeper>,
    fields: FieldContext,
) -> Receiver<Built> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        // If the pane has gone, nobody waits for the page, so it is dropped.
        let _ = sender.send(Built::build(
            state, identity, hidden, cut, style, keeper, fields,
        ));
    });
    receiver
}

/// A viewport's page as drawn: its lines, then its faces.
type PageDrawing = (Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>);

impl Curva {
    /// Whether viewport `pane` draws its plan from a page: the setting is on, the pane is a top view,
    /// and it shows no sheet. The page is drawn at the model view's denominator.
    pub(crate) fn pane_shows_plan_page(&self, pane: usize) -> bool {
        self.settings.plan_pages
            && !self.shows_sheet(pane)
            && self.panes[pane].view == StandardView::Top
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
        let style = crate::styles::style_of(&self.doc, &self.panes[pane]).into_owned();
        let unit_mm = state.unit.millimetres();
        let cut = plan_screen::pane_plan_cut(
            state.levels.current(),
            style.drawings.cut.plan_height,
            unit_mm,
        );
        pages.set_fields(FieldContext::now(self.doc.path()));
        Some(pages.page(pane, state, self.doc.identity(), cut, &style))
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
            1200.0,
            style.clone(),
            None,
            FieldContext::default(),
        )
    }

    fn a_line(doc: &mut Document, end: f64) {
        doc.add(Curve::line([0.0; 3], [end, 0.0, 0.0]).unwrap());
    }

    #[test]
    fn nothing_changed_keeps_the_page() {
        let doc = sample();
        let style = ViewStyle::default();
        assert!(built(&doc, &style).matches(doc.state(), doc.identity(), &[], 1200.0, &style));
    }

    #[test]
    fn an_added_object_changes_the_page() {
        let mut doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        a_line(&mut doc, 1000.0);
        assert!(!page.matches(doc.state(), doc.identity(), &[], 1200.0, &style));
    }

    #[test]
    fn a_changed_layer_changes_the_page() {
        let mut doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        let layer = doc.state().current_layer;
        doc.set_layer_colour(layer, [1.0, 0.0, 0.0]);
        assert!(!page.matches(doc.state(), doc.identity(), &[], 1200.0, &style));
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
        assert!(!page.matches(doc.state(), doc.identity(), &[], 1200.0, &style));
    }

    #[test]
    fn a_changed_cut_or_hidden_layer_changes_the_page() {
        let doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        assert!(!page.matches(doc.state(), doc.identity(), &[], 1300.0, &style));
        assert!(!page.matches(doc.state(), doc.identity(), &[3], 1200.0, &style));
    }

    #[test]
    fn a_changed_plan_height_changes_the_page() {
        let doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        let mut taller = style.clone();
        taller.drawings.cut.plan_height += 0.3;
        assert!(!page.matches(doc.state(), doc.identity(), &[], 1200.0, &taller));
    }

    #[test]
    fn a_changed_plan_line_width_changes_the_page() {
        let doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        let mut thicker = style.clone();
        thicker.drawings.cut.width += 0.5;
        assert!(!page.matches(doc.state(), doc.identity(), &[], 1200.0, &thicker));
    }

    #[test]
    fn a_changed_hatch_scale_changes_the_page() {
        let doc = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        let mut scaled = style.clone();
        scaled.drawings.cut.hatch_scale += 1.0;
        assert!(!page.matches(doc.state(), doc.identity(), &[], 1200.0, &scaled));
    }

    #[test]
    fn another_document_changes_the_page_even_when_its_contents_match() {
        let doc = sample();
        let other = sample();
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        assert!(!page.matches(other.state(), other.identity(), &[], 1200.0, &style));
    }

    #[test]
    fn two_panes_keep_their_own_pages() {
        let doc = sample();
        let style = ViewStyle::default();
        let mut pages = PlanPages::default();
        let (first, _) = pages.page(0, doc.state(), doc.identity(), 1200.0, &style);
        pages.page(1, doc.state(), doc.identity(), 1300.0, &style);
        let (again, _) = pages.page(0, doc.state(), doc.identity(), 1200.0, &style);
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
        let (old, _) = pages.page(0, first.state(), first.identity(), 1200.0, &style);
        let (new, _) = pages.page(0, second.state(), second.identity(), 1200.0, &style);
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
            1200.0,
            &style,
            &FieldContext::default(),
        );
        // A build begun for another cut, and one begun for another document, both finish now.
        let stale = [
            Built::build(
                doc.state().clone(),
                doc.identity(),
                Vec::new(),
                1300.0,
                style.clone(),
                None,
                FieldContext::default(),
            ),
            Built::build(
                other.state().clone(),
                other.identity(),
                Vec::new(),
                1200.0,
                style.clone(),
                None,
                FieldContext::default(),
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
                1200.0,
                &style,
                &FieldContext::default(),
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
            1200.0,
            &style,
            &FieldContext::default(),
        );
        // A build for the state after one edit finishes, but a second edit has arrived since it began.
        a_line(&mut doc, 1000.0);
        let finished = Built::build(
            doc.state().clone(),
            doc.identity(),
            Vec::new(),
            1200.0,
            style.clone(),
            None,
            FieldContext::default(),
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
            1200.0,
            &style,
            &FieldContext::default(),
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
            1200.0,
            &style,
            &FieldContext::default(),
        );
        assert!(
            cache.keeper.is_some(),
            "the first build leaves its keeper behind"
        );
        cache.page(
            doc.state(),
            doc.identity(),
            &[],
            1300.0,
            &style,
            &FieldContext::default(),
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
            keeper.take(),
            FieldContext::default(),
        );
        let scratch = Built::build(
            state.clone(),
            identity,
            Vec::new(),
            500.0,
            style,
            None,
            FieldContext::default(),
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

    fn a_dimension(end: f64) -> Shape {
        Shape::Annotation(curva_document::annotation::Annotation::Dimension(
            curva_document::annotation::Dimension {
                kind: curva_document::annotation::DimensionKind::Horizontal,
                first: [0.0; 3],
                second: [end, 0.0, 0.0],
                line: [0.0, 300.0, 0.0],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                style: 0,
                text: None,
            },
        ))
    }

    /// A page built for `doc` as it is, then `change` made to the document, and whether the page is
    /// still current.
    fn page_after(change: impl FnOnce(&mut Document)) -> bool {
        let mut doc = sample();
        doc.add_shape(a_dimension(1000.0));
        let style = ViewStyle::default();
        let page = built(&doc, &style);
        change(&mut doc);
        page.matches(doc.state(), doc.identity(), &[], 1200.0, &style)
    }

    #[test]
    fn nothing_changed_keeps_a_page_with_a_dimension() {
        assert!(page_after(|_| {}));
    }

    #[test]
    fn an_added_dimension_changes_the_page() {
        assert!(!page_after(|doc| {
            doc.add_shape(a_dimension(500.0));
        }));
    }

    #[test]
    fn a_deleted_dimension_changes_the_page() {
        assert!(!page_after(|doc| {
            let id = doc.state().objects[0].id;
            doc.remove(&[id]);
        }));
    }

    #[test]
    fn a_moved_dimension_changes_the_page() {
        assert!(!page_after(|doc| {
            let id = doc.state().objects[0].id;
            doc.replace_shape(id, a_dimension(1500.0));
        }));
    }

    #[test]
    fn a_dimension_with_another_style_changes_the_page() {
        assert!(!page_after(|doc| {
            let id = doc.state().objects[0].id;
            let style = doc.add_annotation_style(
                curva_document::annotation::standard_styles(false)[0].clone(),
            );
            doc.set_annotation_style_of(&[id], style);
        }));
    }

    #[test]
    fn a_changed_annotation_style_table_changes_the_page() {
        assert!(!page_after(|doc| {
            let style = curva_document::annotation::standard_styles(false)[0].clone();
            doc.add_annotation_style(style);
        }));
    }

    #[test]
    fn a_hidden_layer_changes_the_page() {
        assert!(!page_after(|doc| {
            let layer = doc.state().current_layer;
            doc.set_layer_visible(layer, false);
        }));
    }

    #[test]
    fn a_pane_that_stops_showing_a_plan_forgets_its_page() {
        let doc = sample();
        let style = ViewStyle::default();
        let mut pages = PlanPages::default();
        let (first, _) = pages.page(0, doc.state(), doc.identity(), 1200.0, &style);
        pages.forget(0);
        let (again, _) = pages.page(0, doc.state(), doc.identity(), 1200.0, &style);
        assert!(!Arc::ptr_eq(&first, &again));
    }
}
