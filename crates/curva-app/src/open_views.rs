//! The views that are open (owner, 22 December 2026): the model from one side, the model in four
//! views, and sheets, each a tab in a row over the command line. One shows at a time. The others
//! keep where they looked and how they were drawn.

mod row;

use crate::*;
use icons::panels::PanelIcon;

/// The model's viewports as a tab keeps them.
pub(crate) struct ModelViews {
    pub(crate) panes: [Pane; VIEW_SLOTS],
    pub(crate) shown: Shown,
    pub(crate) split: Split,
    pub(crate) active: usize,
}

/// What a viewport is called: the saved view it shows, or the side it looks from.
pub(crate) fn pane_name(text: &Translations, pane: &Pane) -> String {
    pane.named
        .clone()
        .unwrap_or_else(|| text.render(&Message::new(view_label(pane.view))))
}

/// What a tab showing these viewports is called and its icon.
fn title(text: &Translations, panes: &[Pane; VIEW_SLOTS], shown: Shown) -> (String, PanelIcon) {
    match shown {
        Shown::Four => {
            let name = text.render(&Message::new("ui.open_views.four"));
            (name, icons::panels::workspaces)
        }
        Shown::Two(first, second) => {
            let [first, second] = [first, second].map(|pane| pane_name(text, &panes[pane]));
            (format!("{first} + {second}"), icons::panels::two_views)
        }
        Shown::One(pane) => {
            let icon = if panes[pane].camera.is_parallel() {
                icons::panels::flat_view
            } else {
                icons::panels::solid_view
            };
            (pane_name(text, &panes[pane]), icon)
        }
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
    /// The view in use beside the plan, or beside Perspective when it is the plan.
    Two,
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

/// The viewport of `panes` for `view`, put in Perspective's place when it is not one of the
/// standard four.
fn slot_for(panes: &mut [Pane; VIEW_SLOTS], view: StandardView) -> usize {
    let slot = panes.iter().position(|pane| pane.view == view);
    slot.unwrap_or_else(|| {
        panes[PERSPECTIVE] = Pane::new(view);
        PERSPECTIVE
    })
}

impl OpenViews {
    /// The tab on screen.
    pub(crate) fn showing(&self) -> u64 {
        self.showing
    }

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

    /// The model's viewports a tab shows, wherever they are now, and which of them show.
    fn views_of<'a>(&'a self, tab: &'a OpenView) -> Option<(&'a [Pane; VIEW_SLOTS], Shown)> {
        match &tab.shows {
            Shows::Sheet(_) => None,
            Shows::Model(Some(kept)) => Some((&kept.panes, kept.shown)),
            Shows::Model(None) => match &self.sheets.open {
                Some(open) => open.model.as_ref().map(|m| (&m.panes, m.shown)),
                None => Some((&self.panes, self.shown)),
            },
        }
    }

    /// What each tab is called, with its icon.
    pub(crate) fn tab_titles(&self) -> Vec<(u64, String, PanelIcon)> {
        let title = |tab: &OpenView| match tab.shows {
            Shows::Sheet(id) => {
                let index = self.doc.layouts().iter().position(|l| l.id == id)?;
                let layout = &self.doc.layouts()[index];
                let name = crate::sheets::layout_title(&self.text, layout, index);
                Some((name, icons::panels::layouts as PanelIcon))
            }
            Shows::Model(_) => {
                let (panes, shown) = self.views_of(tab)?;
                Some(title(&self.text, panes, shown))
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
            shown: std::mem::replace(&mut self.shown, views.shown),
            split: std::mem::replace(&mut self.split, views.split),
            active: std::mem::replace(&mut self.active, views.active),
        }
    }

    /// Opens a view, or goes to it when it is already open.
    pub(crate) fn open_view(&mut self, wanted: Wanted) {
        let open = self.open_views.tabs.iter().find(|tab| match wanted {
            Wanted::Sheet(layout) => matches!(tab.shows, Shows::Sheet(l) if l == layout),
            Wanted::Four => matches!(self.views_of(tab), Some((_, Shown::Four))),
            Wanted::Two => false,
            Wanted::View(view) => match self.views_of(tab) {
                Some((panes, Shown::One(slot))) => {
                    panes[slot].view == view && panes[slot].named.is_none()
                }
                _ => false,
            },
        });
        let id = open.map(|tab| tab.id);
        let id = id.unwrap_or_else(|| match wanted {
            Wanted::Sheet(layout) => self.open_views.add(Shows::Sheet(layout)),
            wanted => self.add_model_views(wanted),
        });
        self.show_tab(id);
    }

    /// A tab with the standard viewports, showing what is `wanted` of them, drawn as the view in
    /// use is.
    fn add_model_views(&mut self, wanted: Wanted) -> u64 {
        self.show_model();
        let in_use = &self.panes[self.active];
        let (drawn, view, camera) = (in_use.drawn(), in_use.view, in_use.camera);
        let mut panes = standard_panes();
        let shown = match wanted {
            Wanted::View(view) => Shown::One(slot_for(&mut panes, view)),
            Wanted::Two => {
                let plan = slot_for(&mut panes, StandardView::Top);
                let beside = if view == StandardView::Top {
                    PERSPECTIVE
                } else {
                    let slot = slot_for(&mut panes, view);
                    panes[slot].camera = camera;
                    slot
                };
                Shown::Two(plan, beside)
            }
            Wanted::Four | Wanted::Sheet(_) => Shown::Four,
        };
        for pane in &mut panes {
            pane.set_drawn(drawn.clone());
        }
        self.open_views.unframed = true;
        let active = match shown {
            Shown::One(pane) | Shown::Two(_, pane) => pane,
            Shown::Four => PERSPECTIVE,
        };
        let views = ModelViews {
            panes,
            shown,
            split: Split::HALVES,
            active,
        };
        self.open_views.add(Shows::Model(Some(Box::new(views))))
    }

    /// Goes to the tab that shows the saved view called `name` by itself. False if none does.
    pub(crate) fn go_to_named(&mut self, name: &str) -> bool {
        let open = self.open_views.tabs.iter().find(|tab| {
            matches!(self.views_of(tab), Some((panes, Shown::One(slot)))
                if panes[slot].named.as_deref() == Some(name))
        });
        let id = open.map(|tab| tab.id);
        id.inspect(|id| self.show_tab(*id)).is_some()
    }

    /// Opens a new tab on `view`, whatever tabs show it already.
    pub(crate) fn open_beside(&mut self, view: StandardView) {
        let id = self.add_model_views(Wanted::View(view));
        self.show_tab(id);
        self.open_views.unframed = false;
    }

    /// Every viewport of the model, those in tabs that are not on screen too.
    pub(crate) fn every_pane(&mut self) -> impl Iterator<Item = &mut Pane> {
        let kept = self
            .open_views
            .tabs
            .iter_mut()
            .filter_map(|tab| match &mut tab.shows {
                Shows::Model(Some(views)) => Some(&mut views.panes),
                _ => None,
            });
        let under = self
            .sheets
            .open
            .as_mut()
            .and_then(|open| open.model.as_mut());
        kept.chain(under.map(|views| &mut views.panes))
            .flatten()
            .chain(&mut self.panes)
    }

    /// Opens another tab on the view in use, looking as it does.
    pub(crate) fn duplicate_view(&mut self) {
        let from = &self.panes[self.active];
        let (view, camera, drawn) = (from.view, from.camera, from.drawn());
        let id = self.add_model_views(Wanted::View(view));
        self.show_tab(id);
        self.look_as(camera, drawn);
    }

    /// Opens one of the views that share the window in a tab of its own, looking as it does.
    pub(crate) fn open_alone(&mut self, pane: usize) {
        let from = &self.panes[pane];
        let (view, camera, drawn) = (from.view, from.camera, from.drawn());
        self.open_view(Wanted::View(view));
        self.look_as(camera, drawn);
    }

    /// Has the view in use look through `camera`, drawn as `drawn`.
    fn look_as(&mut self, camera: Camera, drawn: (DisplayMode, Option<String>)) {
        self.open_views.unframed = false;
        let pane = &mut self.panes[self.active];
        pane.camera = camera;
        pane.settled = camera;
        pane.set_drawn(drawn);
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
