//! A viewport's plan drawn from its vector page: the marks the PDF prints, drawn on the screen.
//! Behind the `plan_pages` setting, off until the screen and the PDF are shown to match (live-plans
//! spec §2). Only a top view is drawn this way; the other views keep the 3D model.
//!
//! Each viewport keeps the page it last built. A page is built again in the background when what it
//! reads changes, and the old page stays on screen until the new one is ready (spec §3).

use crate::*;
use curva_document::State;
use curva_document::style::ViewStyle;
use curva_viewport::page_hatch::MODEL_VIEW_DENOMINATOR;
use curva_viewport::print::{PrintColour, plan_page};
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
        self.slots[pane].page(state, identity, &[], cut, style)
    }

    /// Forgets viewport `pane`'s page, when it no longer shows a plan.
    pub(crate) fn forget(&mut self, pane: usize) {
        self.slots[pane] = PageCache::default();
    }

    /// Whether any page is being built in the background, so the frames keep coming until it is done.
    pub(crate) fn busy(&self) -> bool {
        self.slots.iter().any(|slot| slot.pending.is_some())
    }
}

/// One viewport's page: the page it has, and a rebuild in progress.
#[derive(Default)]
pub(crate) struct PageCache {
    built: Option<Built>,
    pending: Option<Receiver<Built>>,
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
}

impl Built {
    /// The page for these inputs. Pure, so it can run on another thread.
    #[allow(clippy::cast_possible_truncation)]
    fn build(state: State, identity: u64, hidden: Vec<u64>, cut: f64, style: ViewStyle) -> Self {
        let unit_mm = state.unit.millimetres();
        let project = |point: Point| Some([point[0] * unit_mm, point[1] * unit_mm]);
        let marks = plan_page(
            &state,
            cut,
            &hidden,
            &project,
            None,
            MODEL_VIEW_DENOMINATOR,
            PrintColour::Display,
        );
        // The page is in millimetres on paper; the screen draws model units, so this undoes `project`.
        let to_screen =
            |page: [f64; 2]| [(page[0] / unit_mm) as f32, (page[1] / unit_mm) as f32, 0.0];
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
        }
    }

    fn pages(&self) -> (Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>) {
        (Arc::clone(&self.lines), Arc::clone(&self.faces))
    }

    /// Whether this page is still the one for these inputs. Every input the page reads is compared:
    /// the document, the cut, the hidden layers, the whole plan style (its widths, colours, hatches and
    /// heights), and the document parts that set how objects draw.
    fn matches(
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
            && same_document_parts(&self.state, state)
    }
}

/// Whether the parts of the document the page reads are unchanged: the objects by `Arc`, and the
/// layers, linetypes, hatch patterns, clipping planes, levels, blocks and unit by value (which is how
/// object colours and patterns come out, so they are covered too).
fn same_document_parts(built: &State, now: &State) -> bool {
    built.unit == now.unit
        && built.layers == now.layers
        && built.linetypes == now.linetypes
        && built.hatch_patterns == now.hatch_patterns
        && built.clipping_planes == now.clipping_planes
        && built.levels == now.levels
        && built.blocks == now.blocks
        && built.objects.len() == now.objects.len()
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
    ) -> (Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>) {
        self.take_finished(state, identity, hidden, cut, style);
        if self.built.is_none() {
            // Nothing is on screen yet, so the first page is built here rather than shown empty.
            let built = Built::build(state.clone(), identity, hidden.to_vec(), cut, style.clone());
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
            ));
        }
        self.built.as_ref().map(Built::pages).unwrap_or_default()
    }

    /// Takes the page a background build has finished, if it has. A page begun for other inputs, or for
    /// another document, is dropped rather than shown; the next frame asks again if it is needed.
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
            Ok(built) => {
                self.pending = None;
                if built.matches(state, identity, hidden, cut, style) {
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
) -> Receiver<Built> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        // If the pane has gone, nobody waits for the page, so it is dropped.
        let _ = sender.send(Built::build(state, identity, hidden, cut, style));
    });
    receiver
}

/// A viewport's page as drawn: its lines, then its faces.
type PageDrawing = (Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>);

impl Curva {
    /// The lines and faces viewport `pane` draws from its plan's page, or `None` when the setting is
    /// off, the pane is not a top view, it shows a sheet, or there is no level to cut at.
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
        // standard style when the pane has none.
        let style = crate::styles::style_of(&self.doc, &self.panes[pane]).into_owned();
        let unit_mm = state.unit.millimetres();
        let Some(cut) = plan_screen::pane_plan_cut(
            state.levels.current(),
            style.drawings.cut.plan_height,
            unit_mm,
        ) else {
            pages.forget(pane);
            return None;
        };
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
        )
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
        doc.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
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
    fn a_build_for_older_inputs_or_another_document_is_dropped() {
        let doc = sample();
        let other = sample();
        let style = ViewStyle::default();
        let mut cache = PageCache::default();
        let (current, _) = cache.page(doc.state(), doc.identity(), &[], 1200.0, &style);
        // A build begun for another cut, and one begun for another document, both finish now.
        let stale = [
            Built::build(
                doc.state().clone(),
                doc.identity(),
                Vec::new(),
                1300.0,
                style.clone(),
            ),
            Built::build(
                other.state().clone(),
                other.identity(),
                Vec::new(),
                1200.0,
                style.clone(),
            ),
        ];
        for finished in stale {
            let (sender, receiver) = mpsc::channel();
            let _ = sender.send(finished);
            cache.pending = Some(receiver);
            let (again, _) = cache.page(doc.state(), doc.identity(), &[], 1200.0, &style);
            assert!(Arc::ptr_eq(&current, &again), "the stale page is not shown");
            assert!(cache.pending.is_none(), "and is not kept");
        }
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
