//! The views that are open (owner, 22 December 2026): the model from one side, the model in four
//! views, and sheets, each a tab in a row over the command line. One shows at a time. The others
//! keep where they looked and how they were drawn.

mod row;

use crate::*;
use icons::panels::PanelIcon;

/// The model's viewports as a tab keeps them.
pub(crate) struct ModelViews {
    pub(crate) panes: [Pane; VIEW_SLOTS],
    /// The one that fills the window, or `None` when all four show.
    pub(crate) maximised: Option<usize>,
    pub(crate) active: usize,
}

impl ModelViews {
    /// What a tab showing them is called and its icon.
    fn title(
        text: &Translations,
        panes: &[Pane; VIEW_SLOTS],
        maximised: Option<usize>,
    ) -> (String, PanelIcon) {
        let Some(pane) = maximised.map(|slot| &panes[slot]) else {
            let name = text.render(&Message::new("ui.open_views.four"));
            return (name, icons::panels::workspaces);
        };
        let name = pane
            .named
            .clone()
            .unwrap_or_else(|| text.render(&Message::new(view_label(pane.view))));
        let icon = if pane.camera.is_parallel() {
            icons::panels::flat_view
        } else {
            icons::panels::solid_view
        };
        (name, icon)
    }
}

/// What a tab shows.
enum Shows {
    /// The model, through these viewports while another tab shows, or `None` when its own are the
    /// window's ([`OpenViews::live`]).
    Model(Option<Box<ModelViews>>),
    /// A layout's sheet.
    Sheet(u64),
}

struct OpenView {
    id: u64,
    shows: Shows,
}

/// What can be opened from the plus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Wanted {
    View(StandardView),
    Four,
    Sheet(u64),
}

/// The open views, in the order of their tabs.
#[derive(Default)]
pub(crate) struct OpenViews {
    tabs: Vec<OpenView>,
    /// The tab on screen.
    showing: u64,
    /// The tab whose viewports are the window's own, or the ones an open sheet put aside.
    live: Option<u64>,
    /// The number the next tab gets.
    next: u64,
    /// Which model they are of, as [`Document::arrivals`] counts them.
    model: u64,
    /// Whether the viewports on screen are new and have yet to be framed on the model.
    unframed: bool,
    look: row::RowLook,
}

impl OpenViews {
    fn add(&mut self, shows: Shows) -> u64 {
        self.next += 1;
        self.tabs.push(OpenView {
            id: self.next,
            shows,
        });
        self.next
    }

    fn index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }
}

impl Curva {
    /// Keeps the tabs true to what is on screen, whatever opened it: a sheet opened from the
    /// Layouts panel gets a tab, a deleted one loses its own, and another model starts afresh.
    pub(crate) fn follow_tabs(&mut self) {
        let views = &mut self.open_views;
        if std::mem::replace(&mut views.model, self.doc.arrivals()) != self.doc.arrivals() {
            views.tabs.clear();
            views.live = None;
        }
        let doc = &self.doc;
        views.tabs.retain(|tab| match tab.shows {
            Shows::Sheet(layout) => doc.layout(layout).is_some(),
            Shows::Model(_) => true,
        });
        let sheet = self.sheets.open.as_ref().map(|open| open.layout);
        views.showing = if let Some(layout) = sheet {
            let tab = views
                .tabs
                .iter()
                .find(|tab| matches!(tab.shows, Shows::Sheet(l) if l == layout))
                .map(|tab| tab.id);
            tab.unwrap_or_else(|| views.add(Shows::Sheet(layout)))
        } else {
            let live = views.live.unwrap_or_else(|| views.add(Shows::Model(None)));
            views.live = Some(live);
            live
        };
    }

    /// The model's viewports a tab shows, wherever they are now, and which of them is maximised.
    fn views_of<'a>(
        &'a self,
        tab: &'a OpenView,
    ) -> Option<(&'a [Pane; VIEW_SLOTS], Option<usize>)> {
        match &tab.shows {
            Shows::Sheet(_) => None,
            Shows::Model(Some(kept)) => Some((&kept.panes, kept.maximised)),
            Shows::Model(None) => match &self.sheets.open {
                Some(open) => open.model.as_ref().map(|m| (&m.panes, m.maximised)),
                None => Some((&self.panes, self.maximised)),
            },
        }
    }

    /// What each tab is called, with its icon.
    fn tab_titles(&self) -> Vec<(u64, String, PanelIcon)> {
        let title = |tab: &OpenView| match tab.shows {
            Shows::Sheet(id) => {
                let index = self.doc.layouts().iter().position(|l| l.id == id)?;
                let layout = &self.doc.layouts()[index];
                let name = crate::sheets::layout_title(&self.text, layout, index);
                Some((name, icons::panels::layouts as PanelIcon))
            }
            Shows::Model(_) => {
                let (panes, maximised) = self.views_of(tab)?;
                Some(ModelViews::title(&self.text, panes, maximised))
            }
        };
        let tabs = self.open_views.tabs.iter();
        tabs.map(|tab| {
            let (name, icon) = title(tab).unwrap_or((String::new(), icons::panels::layouts));
            (tab.id, name, icon)
        })
        .collect()
    }

    /// Shows an open view.
    pub(crate) fn show_tab(&mut self, id: u64) {
        let Some(at) = self.open_views.index(id) else {
            return;
        };
        if let Shows::Sheet(layout) = self.open_views.tabs[at].shows {
            if self.open_layout() != Some(layout) {
                // A sheet is another space, where a command begun on the model cannot go on.
                self.stop_command();
                self.go_to_space(Some(layout));
                self.follow_space();
            }
        } else {
            self.show_model();
            if self.open_views.live != Some(id)
                && let Shows::Model(kept) = &mut self.open_views.tabs[at].shows
                && let Some(kept) = kept.take()
            {
                let before = self.swap_views(*kept);
                let live = self.open_views.live.replace(id);
                if let Some(at) = live.and_then(|live| self.open_views.index(live)) {
                    self.open_views.tabs[at].shows = Shows::Model(Some(Box::new(before)));
                }
            }
        }
        self.follow_tabs();
    }

    /// Leaves a sheet, if one is open, for the model.
    fn show_model(&mut self) {
        if self.open_layout().is_some() {
            self.stop_command();
            self.go_to_space(None);
            self.follow_space();
        }
    }

    /// Puts `views` in the window, giving back those that were there.
    pub(crate) fn swap_views(&mut self, views: ModelViews) -> ModelViews {
        self.held_aim = None;
        ModelViews {
            panes: std::mem::replace(&mut self.panes, views.panes),
            maximised: std::mem::replace(&mut self.maximised, views.maximised),
            active: std::mem::replace(&mut self.active, views.active),
        }
    }

    /// Opens a view, or goes to it when it is already open.
    pub(crate) fn open_view(&mut self, wanted: Wanted) {
        let open = self.open_views.tabs.iter().find(|tab| match wanted {
            Wanted::Sheet(layout) => matches!(tab.shows, Shows::Sheet(l) if l == layout),
            Wanted::Four => matches!(self.views_of(tab), Some((_, None))),
            Wanted::View(view) => match self.views_of(tab) {
                Some((panes, Some(slot))) => {
                    panes[slot].view == view && panes[slot].named.is_none()
                }
                _ => false,
            },
        });
        let id = open.map(|tab| tab.id);
        let id = id.unwrap_or_else(|| match wanted {
            Wanted::Sheet(layout) => self.open_views.add(Shows::Sheet(layout)),
            Wanted::View(view) => self.add_model_views(Some(view)),
            Wanted::Four => self.add_model_views(None),
        });
        self.show_tab(id);
    }

    /// A tab with the standard viewports, one of them showing `view` alone or, for `None`, all
    /// four, drawn as the view in use is.
    fn add_model_views(&mut self, view: Option<StandardView>) -> u64 {
        self.show_model();
        let mut panes = standard_panes();
        let slot = view.map(|view| {
            let slot = panes.iter().position(|pane| pane.view == view);
            slot.unwrap_or_else(|| {
                panes[PERSPECTIVE] = Pane::new(view);
                PERSPECTIVE
            })
        });
        let drawn = self.panes[self.active].drawn();
        for pane in &mut panes {
            pane.set_drawn(drawn.clone());
        }
        self.open_views.unframed = true;
        self.open_views.add(Shows::Model(Some(Box::new(ModelViews {
            panes,
            maximised: slot,
            active: slot.unwrap_or(PERSPECTIVE),
        }))))
    }

    /// Closes an open view, showing the one before it if it was on screen. The last stays.
    pub(crate) fn close_tab(&mut self, id: u64) {
        let Some(at) = self
            .open_views
            .index(id)
            .filter(|_| self.open_views.tabs.len() > 1)
        else {
            return;
        };
        if self.open_views.showing == id {
            let next = if at == 0 { 1 } else { at - 1 };
            self.show_tab(self.open_views.tabs[next].id);
        }
        self.open_views.tabs.retain(|tab| tab.id != id);
        if self.open_views.live == Some(id) {
            self.open_views.live = None;
        }
    }

    /// Closes every open view but one, and shows that one.
    pub(crate) fn close_other_tabs(&mut self, id: u64) {
        self.show_tab(id);
        self.open_views.tabs.retain(|tab| tab.id == id);
        if self.open_views.live != Some(id) {
            self.open_views.live = None;
        }
    }

    /// Goes `by` tabs along, round to the start again.
    pub(crate) fn step_tab(&mut self, by: isize) {
        let views = &self.open_views;
        if let Some(at) = views.index(views.showing) {
            let count = views.tabs.len() as isize;
            let next = (at as isize + by).rem_euclid(count) as usize;
            self.show_tab(views.tabs[next].id);
        }
    }

    /// The box new viewports are framed on, once.
    pub(crate) fn new_views_frame(&mut self) -> Option<(Point, Point)> {
        if !std::mem::take(&mut self.open_views.unframed) || self.in_flat_space() {
            return None;
        }
        self.refresh_scene();
        self.outlines.bounds()
    }
}
