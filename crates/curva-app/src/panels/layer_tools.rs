//! The Layers panel's toolbar, search and filters, as Rhino 8 lays them out (owner, 22 November
//! 2026): a row of small buttons along the top (New layer, New sublayer, Delete, Change object
//! layer, Copy objects to layer, Move up, Move down, Move up one parent, Filters, Tools), then a
//! search box that lists only the layers whose names match, `*` and `?` as wildcards. The icons
//! are drawn in Curva's own line style.

use crate::*;
use std::collections::BTreeSet;

/// What the Layers panel remembers between frames.
#[derive(Default)]
pub(crate) struct LayersUi {
    /// The layer picked last in the list, which the toolbar acts on (the current layer when none).
    pub(crate) selected: Option<u64>,
    /// Every layer picked, with Ctrl and Shift: a change in one of them changes them all.
    pub(crate) picked: BTreeSet<u64>,
    /// The layer being renamed, and its name as typed so far.
    pub(crate) renaming: Option<(u64, String)>,
    /// The name of a layer state to keep, as typed so far.
    pub(crate) naming_state: Option<String>,
    /// The column the layers are sorted by, and whether downwards; the list's own order if none.
    pub(crate) sort: Option<(crate::layout::Column, bool)>,
    /// What the search box holds.
    pub(crate) search: String,
    /// Which layers the Filters menu hides.
    pub(crate) filter: LayerFilter,
    /// The layers the table shows and what its rows look up, made again only when the model's
    /// revision or the sort changes: a copy and a scan of every object, once rather than each frame.
    pub(crate) cache: Option<std::sync::Arc<LayerCache>>,
}

/// What the layer table needs from the model. Made by the table, and kept while the model's
/// revision and the sort stay the same.
pub(crate) struct LayerCache {
    /// The model's revision this was made from.
    pub(crate) revision: u64,
    /// The sort it was made with.
    pub(crate) sort: Option<(crate::layout::Column, bool)>,
    /// The layers as the model holds them, for the rows' look-ups (a parent's visibility and lock).
    pub(crate) state: curva_document::State,
    /// The layers in the order shown.
    pub(crate) sorted: Vec<curva_document::Layer>,
    /// The layers that hold at least one object.
    pub(crate) with_objects: std::collections::HashSet<u64>,
}

/// Rhino's layer filters, each kind of layer shown or hidden. All shown at first.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct LayerFilter {
    pub(crate) on: bool,
    pub(crate) off: bool,
    pub(crate) locked: bool,
    pub(crate) unlocked: bool,
    pub(crate) with_objects: bool,
    pub(crate) empty: bool,
    /// Only the layers picked in the list, whatever kind they are.
    pub(crate) picked_only: bool,
}

impl Default for LayerFilter {
    fn default() -> Self {
        Self {
            on: true,
            off: true,
            locked: true,
            unlocked: true,
            with_objects: true,
            empty: true,
            picked_only: false,
        }
    }
}

impl LayerFilter {
    /// Whether a layer passes: shown if its kind is shown on each count.
    pub(crate) fn passes(self, visible: bool, locked: bool, has_objects: bool) -> bool {
        (if visible { self.on } else { self.off })
            && (if locked { self.locked } else { self.unlocked })
            && (if has_objects {
                self.with_objects
            } else {
                self.empty
            })
    }
}

/// Whether `name` matches the search `pattern`, ignoring case: a plain word anywhere in the
/// name, or with `*` (any run of characters) and `?` (any one) the whole name, as Rhino's search.
pub(crate) fn name_matches(name: &str, pattern: &str) -> bool {
    let pattern = pattern.trim().to_lowercase();
    if pattern.is_empty() {
        return true;
    }
    let name = name.to_lowercase();
    if !pattern.contains(['*', '?']) {
        return name.contains(&pattern);
    }
    let (p, n): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
    // Matching with a table: whether the first i pattern characters match the first j name ones.
    let mut row = vec![false; n.len() + 1];
    row[0] = true;
    for &c in &p {
        let mut next = vec![false; n.len() + 1];
        next[0] = c == '*' && row[0];
        for j in 1..=n.len() {
            next[j] = match c {
                '*' => next[j - 1] || row[j],
                '?' => row[j - 1],
                _ => row[j - 1] && c == n[j - 1],
            };
        }
        row = next;
    }
    row[n.len()]
}

/// The toolbar's buttons.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    NewLayer,
    NewSublayer,
    Delete,
    ChangeObjectLayer,
    CopyToLayer,
    MoveUp,
    MoveDown,
    UpOneParent,
}

/// The buttons in Rhino's order, with the words shown on hover.
const TOOLS: [(Tool, &str); 8] = [
    (Tool::NewLayer, "ui.layer.new"),
    (Tool::NewSublayer, "ui.layer.new_sublayer"),
    (Tool::Delete, "ui.layer.delete"),
    (Tool::ChangeObjectLayer, "ui.layer.change_object_layer"),
    (Tool::CopyToLayer, "ui.layer.copy_to_layer"),
    (Tool::MoveUp, "ui.layer.move_up"),
    (Tool::MoveDown, "ui.layer.move_down"),
    (Tool::UpOneParent, "ui.layer.up_one_parent"),
];

impl Tool {
    /// The icon the button shows.
    fn icon(self) -> &'static str {
        match self {
            Tool::NewLayer => "layer.new",
            Tool::NewSublayer => "layer.new_sublayer",
            Tool::Delete => "layer.delete",
            Tool::ChangeObjectLayer => "layer.change_object_layer",
            Tool::CopyToLayer => "layer.copy_to_layer",
            Tool::MoveUp => "layer.move_up",
            Tool::MoveDown => "layer.move_down",
            Tool::UpOneParent => "layer.up_one_parent",
        }
    }
}

impl Curva {
    /// The toolbar and the search box at the top of the Layers panel.
    pub(crate) fn layer_toolbar(&mut self, ui: &mut egui::Ui) {
        // The words first, as the menus change the model while they are drawn.
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let words: Vec<String> = TOOLS.iter().map(|(_, key)| say(key)).collect();
        let (filters_word, tools_word, search_word) = (
            say("ui.layer.filters"),
            say("ui.layer.tools"),
            say("ui.layer.search"),
        );
        let target = self
            .frames
            .layers_ui
            .selected
            .filter(|id| self.doc.layers().iter().any(|l| l.id == *id))
            .unwrap_or_else(|| self.doc.current_layer());
        let filtering = self.frames.layers_ui.filter != LayerFilter::default();
        let moving = !self.doc.selection().is_empty();
        let under = self
            .doc
            .state()
            .layer(target)
            .is_some_and(|l| l.parent.is_some());
        let ready = |tool| match tool {
            Tool::ChangeObjectLayer | Tool::CopyToLayer => moving,
            Tool::UpOneParent => under,
            _ => true,
        };
        let mut clicked = None;
        ui.horizontal(|ui| {
            ui_kit::with_gap(ui, ui_kit::TIGHT_GAP, |ui| {
                // The room left over goes between Rhino's groups of buttons.
                let buttons = TOOLS.len() as f32 + 2.0;
                let taken = buttons * (ui_kit::TOOL_BUTTON + ui_kit::TIGHT_GAP) - ui_kit::TIGHT_GAP;
                let between = ((ui.available_width() - taken) / 3.0).max(0.0);
                for ((tool, _), word) in TOOLS.into_iter().zip(words) {
                    let ready = ready(tool);
                    if ui_kit::tool_button(ui, tool.icon(), &word, ready, false).clicked() {
                        clicked = Some(tool);
                    }
                    if matches!(tool, Tool::Delete | Tool::CopyToLayer | Tool::UpOneParent) {
                        ui.add_space(between);
                    }
                }
                let filters =
                    ui_kit::tool_button(ui, "layer.filters", &filters_word, true, filtering);
                egui::Popup::menu(&filters).show(|ui| self.layer_filter_menu(ui));
                let tools = ui_kit::tool_button(ui, "layer.tools", &tools_word, true, false);
                egui::Popup::menu(&tools).show(|ui| self.layer_tools_menu(ui, target));
            });
        });
        if let Some(tool) = clicked {
            self.run_layer_tool(tool, target);
        }
        if self.layer_state_name(ui) {
            return;
        }
        ui_kit::panel_search(ui, &mut self.frames.layers_ui.search, &search_word);
    }

    /// The name the next new layer takes.
    fn new_layer_name(&self) -> String {
        let number = self.doc.layers().iter().map(|l| l.id).max().unwrap_or(0) + 1;
        let number = vec![number.to_string()];
        self.text
            .render(&Message::with("ui.layer.new_name", number))
    }

    /// Picks layer `made` alone and opens its name to type over.
    fn show_new_layer(&mut self, made: u64) {
        let name = self.doc.state().layer(made).map(|l| l.name.clone());
        let layers = &mut self.frames.layers_ui;
        layers.selected = Some(made);
        layers.picked = [made].into();
        layers.renaming = name.map(|name| (made, name));
    }

    /// A new layer at the top level.
    pub(super) fn new_layer(&mut self) {
        let (name, mut made) = (self.new_layer_name(), 0);
        self.undoable(|doc| made = doc.add_layer(name));
        self.show_new_layer(made);
    }

    /// A new layer under the layer `parent`.
    pub(super) fn new_sublayer(&mut self, parent: u64) {
        let (name, mut made) = (self.new_layer_name(), 0);
        self.undoable(|doc| {
            made = doc.add_sublayer(parent, name);
            doc.set_layer_collapsed(parent, false);
        });
        self.show_new_layer(made);
    }

    /// Makes layer `id` current and turns every layer off but it, its parents and its sublayers.
    pub(super) fn one_layer_on(&mut self, id: u64) {
        let state = self.doc.state();
        let mut kept = state.layer_tree(id);
        kept.extend(state.layer_chain(id).iter().map(|l| l.id));
        let layers = state.layers.iter().map(|l| l.id);
        let off: Vec<u64> = layers.filter(|l| !kept.contains(l)).collect();
        self.undoable(|doc| {
            doc.set_current_layer(id);
            for layer in off {
                doc.set_layer_visible(layer, false);
            }
        });
    }

    /// What a toolbar button does to the layer picked in the list (else the current one).
    fn run_layer_tool(&mut self, tool: Tool, target: u64) {
        let selection = self.doc.selection();
        match tool {
            Tool::NewLayer => self.new_layer(),
            Tool::NewSublayer => self.new_sublayer(target),
            Tool::Delete => {
                let ids = self.picked_with(target);
                let mut deleted = true;
                self.undoable(|doc| {
                    for id in ids {
                        deleted &= doc.delete_layer(id);
                    }
                });
                if !deleted {
                    let said = self.text.render(&Message::new("ui.layer.cannot_delete"));
                    self.processor.note(said);
                }
            }
            Tool::ChangeObjectLayer => {
                self.undoable(|doc| doc.move_to_layer(&selection, target));
            }
            Tool::CopyToLayer => {
                let mut copies = Vec::new();
                self.undoable(|doc| copies = doc.copy_to_layer(&selection, target));
                self.doc.select(&copies);
            }
            Tool::MoveUp | Tool::MoveDown => {
                let up = tool == Tool::MoveUp;
                self.undoable(|doc| {
                    doc.move_layer(target, up);
                });
            }
            Tool::UpOneParent => {
                let state = self.doc.state();
                if let Some(parent) = state.layer(target).and_then(|l| l.parent) {
                    let above = state.layer(parent).and_then(|p| p.parent);
                    self.undoable(|doc| {
                        doc.set_layer_parent(target, above);
                    });
                }
            }
        }
    }

    /// Rhino's layer filters: each kind of layer shown or hidden, and All layers to show all.
    fn layer_filter_menu(&mut self, ui: &mut egui::Ui) {
        let text = &self.text;
        let say = |key: &'static str| text.render(&Message::new(key));
        let filter = &mut self.frames.layers_ui.filter;
        if ui_kit::menu_item(ui, true, say("ui.layer.filter_all"), None).clicked() {
            *filter = LayerFilter::default();
        }
        ui_kit::menu_line(ui);
        ui_kit::menu_switch(ui, true, &mut filter.on, say("ui.layer.filter_on"));
        ui_kit::menu_switch(ui, true, &mut filter.off, say("ui.layer.filter_off"));
        ui_kit::menu_switch(ui, true, &mut filter.locked, say("ui.layer.filter_locked"));
        ui_kit::menu_switch(
            ui,
            true,
            &mut filter.unlocked,
            say("ui.layer.filter_unlocked"),
        );
        ui_kit::menu_switch(
            ui,
            true,
            &mut filter.with_objects,
            say("ui.layer.filter_with_objects"),
        );
        ui_kit::menu_switch(ui, true, &mut filter.empty, say("ui.layer.filter_empty"));
        ui_kit::menu_switch(
            ui,
            true,
            &mut filter.picked_only,
            say("ui.layer.filter_picked"),
        );
    }

    /// Rhino's Tools menu, the parts Curva has: picking the selected objects' layer, selecting
    /// objects on the layer, turning every layer on, and opening or closing all sublayers.
    fn layer_tools_menu(&mut self, ui: &mut egui::Ui, target: u64) {
        // The words first, as the items change the model.
        let words = [
            "ui.layer.select_object_layer",
            "ui.layer.select_objects",
            "ui.layer.select_sublayer_objects",
            "ui.layer.select_all",
            "ui.layer.invert",
            "ui.layer.one_on",
            "ui.layer.all_on",
            "ui.layer.expand_all",
            "ui.layer.collapse_all",
        ]
        .map(|key| (key, self.text.render(&Message::new(key))));
        let say = |key: &str| {
            words
                .iter()
                .find(|(k, _)| *k == key)
                .map_or_else(String::new, |(_, w)| w.clone())
        };
        if ui_kit::menu_item(ui, true, say("ui.layer.select_object_layer"), None).clicked() {
            let first = self.doc.selection().first().copied();
            let layer = first.and_then(|id| self.doc.layer_of(id));
            self.frames.layers_ui.selected = layer;
            self.frames.layers_ui.picked = layer.into_iter().collect();
        }
        if ui_kit::menu_item(ui, true, say("ui.layer.select_all"), None).clicked() {
            self.frames.layers_ui.picked = self.doc.layers().iter().map(|l| l.id).collect();
        }
        if ui_kit::menu_item(ui, true, say("ui.layer.invert"), None).clicked() {
            let picked = &self.frames.layers_ui.picked;
            let layers = self.doc.layers().iter().map(|l| l.id);
            self.frames.layers_ui.picked = layers.filter(|id| !picked.contains(id)).collect();
        }
        if ui_kit::menu_item(ui, true, say("ui.layer.select_objects"), None).clicked() {
            let picked = self.doc.objects_on_layer(target, false);
            self.doc.select(&picked);
        }
        if ui_kit::menu_item(ui, true, say("ui.layer.select_sublayer_objects"), None).clicked() {
            let picked = self.doc.objects_on_layer(target, true);
            self.doc.select(&picked);
        }
        ui_kit::menu_line(ui);
        if ui_kit::menu_item(ui, true, say("ui.layer.one_on"), None).clicked() {
            self.one_layer_on(target);
        }
        if ui_kit::menu_item(ui, true, say("ui.layer.all_on"), None).clicked() {
            let ids: Vec<u64> = self.doc.layers().iter().map(|l| l.id).collect();
            self.undoable(|doc| {
                for id in ids {
                    doc.set_layer_visible(id, true);
                }
            });
        }
        for (key, collapsed) in [
            ("ui.layer.expand_all", false),
            ("ui.layer.collapse_all", true),
        ] {
            if ui_kit::menu_item(ui, true, say(key), None).clicked() {
                let ids: Vec<u64> = self.doc.layers().iter().map(|l| l.id).collect();
                for id in ids {
                    self.doc.set_layer_collapsed(id, collapsed);
                }
            }
        }
        ui_kit::menu_line(ui);
        self.layer_states_menu(ui);
        ui_kit::menu_line(ui);
        self.columns_menu(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_words_and_wildcards_as_rhino() {
        assert!(name_matches("Curtain walls", "wall"));
        assert!(name_matches("Curtain walls", "WALL"));
        assert!(!name_matches("Doors", "wall"));
        assert!(name_matches("Slabs-Structure", "slabs*"));
        assert!(
            !name_matches("Roof slabs", "slabs*"),
            "a wildcard pattern is the whole name"
        );
        assert!(name_matches("Door1", "door?"));
        assert!(!name_matches("Door12", "door?"));
        assert!(name_matches("anything", "  "));
    }

    #[test]
    fn filters_hide_each_kind_of_layer() {
        let all = LayerFilter::default();
        assert!(all.passes(false, true, false));
        let only_on = LayerFilter { off: false, ..all };
        assert!(only_on.passes(true, false, true));
        assert!(!only_on.passes(false, false, true));
        let with_objects = LayerFilter {
            empty: false,
            ..all
        };
        assert!(!with_objects.passes(true, false, false));
    }
}
