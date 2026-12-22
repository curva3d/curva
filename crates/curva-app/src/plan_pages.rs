//! A viewport's plan drawn from its vector page: the marks the PDF prints, drawn on the screen.
//! Behind the `plan_pages` setting, off until the screen and the PDF are shown to match (live-plans
//! spec §2). Only a top view is drawn this way; the other views keep the 3D model.

use crate::*;
use curva_viewport::page_hatch::MODEL_VIEW_DENOMINATOR;
use curva_viewport::print::{PrintColour, plan_page};
use curva_viewport::{MeshVertex, StandardView, Vertex, plan_screen};

thread_local! {
    /// The page last drawn on the screen. The app draws on one thread, so one cache serves it.
    static PAGE: std::cell::RefCell<PageCache> = std::cell::RefCell::new(PageCache::default());
}

/// The page last built, and the state it was built from. Objects are kept as the same `Arc`s, so an
/// object that is edited (or undone or redone) is a new `Arc` and shows as changed by one pointer
/// comparison; nothing else in the state changes in place (its parts are plain values).
#[derive(Default)]
pub(crate) struct PageCache {
    built: Option<Built>,
}

struct Built {
    /// The state the page was built from, held so its objects' addresses cannot be reused.
    state: State,
    hidden: Vec<u64>,
    cut: f64,
    plan_height: f32,
    lines: Arc<Vec<Vertex>>,
    faces: Arc<Vec<MeshVertex>>,
}

impl PageCache {
    /// The page for `state` on the cut at `cut`, with `hidden` layers left out and the cut's style
    /// giving `plan_height`: the kept page when nothing it reads has changed, else `build`'s.
    pub(crate) fn page(
        &mut self,
        state: &State,
        hidden: &[u64],
        cut: f64,
        plan_height: f32,
        build: impl FnOnce() -> (Vec<Vertex>, Vec<MeshVertex>),
    ) -> (Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>) {
        if let Some(built) = &self.built
            && built.matches(state, hidden, cut, plan_height)
        {
            return (Arc::clone(&built.lines), Arc::clone(&built.faces));
        }
        let (lines, faces) = build();
        let (lines, faces) = (Arc::new(lines), Arc::new(faces));
        self.built = Some(Built {
            state: state.clone(),
            hidden: hidden.to_vec(),
            cut,
            plan_height,
            lines: Arc::clone(&lines),
            faces: Arc::clone(&faces),
        });
        (lines, faces)
    }
}

impl Built {
    /// Whether everything the page reads is what it was built from: the objects (by `Arc`), the
    /// layers, levels, unit and block definitions (by value), the hidden layers, the cut and the plan
    /// height.
    fn matches(&self, state: &State, hidden: &[u64], cut: f64, plan_height: f32) -> bool {
        self.cut.to_bits() == cut.to_bits()
            && self.plan_height.to_bits() == plan_height.to_bits()
            && self.hidden == hidden
            && self.state.unit == state.unit
            && self.state.layers == state.layers
            && self.state.levels == state.levels
            && self.state.blocks == state.blocks
            && self.state.objects.len() == state.objects.len()
            && self
                .state
                .objects
                .iter()
                .zip(&state.objects)
                .all(|(built, now)| Arc::ptr_eq(built, now))
    }
}

impl Curva {
    /// The lines and faces viewport `pane` draws from its plan's page, or `None` when the setting is
    /// off, the pane is not a top view, it shows a sheet, or there is no level to cut at. The page is
    /// built again only when what it reads has changed.
    #[allow(clippy::cast_possible_truncation)]
    pub(crate) fn plan_page_drawing(
        &self,
        pane: usize,
    ) -> Option<(Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>)> {
        if !self.settings.plan_pages
            || self.shows_sheet(pane)
            || self.panes[pane].view != StandardView::Top
        {
            return None;
        }
        let state = self.doc.state();
        let unit_mm = state.unit.millimetres();
        // The cut is the level's elevation plus the plan height of the pane's style, or of the
        // standard style when the pane has none.
        let plan_height = crate::styles::style_of(&self.doc, &self.panes[pane])
            .drawings
            .cut
            .plan_height;
        let cut = plan_screen::pane_plan_cut(state.levels.current(), plan_height, unit_mm)?;
        let hidden: &[u64] = &[];
        Some(PAGE.with(|page| {
            page.borrow_mut().page(state, hidden, cut, plan_height, || {
                let project = |point: Point| Some([point[0] * unit_mm, point[1] * unit_mm]);
                let marks = plan_page(
                    state,
                    cut,
                    hidden,
                    &project,
                    None,
                    MODEL_VIEW_DENOMINATOR,
                    PrintColour::Display,
                );
                // The page is in millimetres on paper; the screen draws model units, so this
                // undoes `project`.
                let to_screen =
                    |page: [f64; 2]| [(page[0] / unit_mm) as f32, (page[1] / unit_mm) as f32, 0.0];
                (
                    plan_screen::page_vertices(&marks, &to_screen),
                    plan_screen::page_faces(&marks, &to_screen),
                )
            })
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Document;
    use std::cell::Cell;

    /// Asks the cache for the page of `doc`'s state, counting the builds it makes.
    fn draws(
        cache: &mut PageCache,
        doc: &Document,
        cut: f64,
        height: f32,
        builds: &Cell<usize>,
    ) -> Arc<Vec<Vertex>> {
        cache
            .page(doc.state(), &[], cut, height, || {
                builds.set(builds.get() + 1);
                (Vec::new(), Vec::new())
            })
            .0
    }

    fn sample() -> Document {
        let mut doc = Document::default();
        doc.add_level("Ground", 0.0);
        doc
    }

    #[test]
    fn nothing_changed_keeps_the_page() {
        let doc = sample();
        let (mut cache, builds) = (PageCache::default(), Cell::new(0));
        let first = draws(&mut cache, &doc, 1200.0, 1.2, &builds);
        let second = draws(&mut cache, &doc, 1200.0, 1.2, &builds);
        assert_eq!(builds.get(), 1, "the page is built once");
        assert!(Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn an_added_object_builds_the_page_again() {
        let mut doc = sample();
        let (mut cache, builds) = (PageCache::default(), Cell::new(0));
        draws(&mut cache, &doc, 1200.0, 1.2, &builds);
        doc.add_opo(curva_document::opo::OpoObject::new("wall"));
        draws(&mut cache, &doc, 1200.0, 1.2, &builds);
        assert_eq!(builds.get(), 2);
    }

    #[test]
    fn a_changed_layer_builds_the_page_again() {
        let mut doc = sample();
        let (mut cache, builds) = (PageCache::default(), Cell::new(0));
        draws(&mut cache, &doc, 1200.0, 1.2, &builds);
        let layer = doc.state().current_layer;
        doc.set_layer_colour(layer, [1.0, 0.0, 0.0]);
        draws(&mut cache, &doc, 1200.0, 1.2, &builds);
        assert_eq!(builds.get(), 2);
    }

    #[test]
    fn a_changed_level_builds_the_page_again() {
        let mut doc = sample();
        let (mut cache, builds) = (PageCache::default(), Cell::new(0));
        draws(&mut cache, &doc, 1200.0, 1.2, &builds);
        let level = doc
            .state()
            .levels
            .current()
            .map(|l| l.id)
            .unwrap_or_default();
        doc.set_level_elevation(level, 300.0);
        draws(&mut cache, &doc, 1200.0, 1.2, &builds);
        assert_eq!(builds.get(), 2);
    }

    #[test]
    fn a_changed_cut_or_plan_height_builds_the_page_again() {
        let doc = sample();
        let (mut cache, builds) = (PageCache::default(), Cell::new(0));
        draws(&mut cache, &doc, 1200.0, 1.2, &builds);
        draws(&mut cache, &doc, 1300.0, 1.2, &builds);
        draws(&mut cache, &doc, 1300.0, 1.5, &builds);
        assert_eq!(builds.get(), 3);
    }

    #[test]
    fn changed_hidden_layers_build_the_page_again() {
        let doc = sample();
        let (mut cache, builds) = (PageCache::default(), Cell::new(0));
        cache.page(doc.state(), &[], 1200.0, 1.2, || {
            builds.set(builds.get() + 1);
            (Vec::new(), Vec::new())
        });
        cache.page(doc.state(), &[3], 1200.0, 1.2, || {
            builds.set(builds.get() + 1);
            (Vec::new(), Vec::new())
        });
        assert_eq!(builds.get(), 2);
    }
}
