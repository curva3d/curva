//! Workspaces (spec `ui-frame.md`, step 9): arrangements of the panels and the commands on the bar,
//! kept under a name. The one in use changes as panels are moved, and Reset gives back what was
//! saved. Three come with Curva.

use crate::command_bar::BarChoices;
use crate::layout::{Dock, Layout, Piece};
use crate::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The keys that save a workspace.
const SAVE: egui::KeyboardShortcut = egui::KeyboardShortcut::new(
    egui::Modifiers::COMMAND.plus(egui::Modifiers::ALT),
    egui::Key::S,
);

/// The panels and the bar, as a workspace keeps them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Arranged {
    layout: Layout,
    #[serde(default)]
    bar: BarChoices,
}

/// A workspace that comes with Curva.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Standard {
    Modeling,
    Documentation,
    Presentation,
}

impl Standard {
    const ALL: [Self; 3] = [Self::Modeling, Self::Documentation, Self::Presentation];

    fn name_key(self) -> &'static str {
        match self {
            Self::Modeling => "ui.workspace.modeling",
            Self::Documentation => "ui.workspace.documentation",
            Self::Presentation => "ui.workspace.presentation",
        }
    }

    /// Its panels: Layers and Properties at the right; with them the Layouts at the left; or
    /// neither. The bar is the standard one in all three.
    fn arranged(self) -> Arranged {
        let modeling = Layout::default();
        let layout = match self {
            Self::Modeling => modeling,
            Self::Documentation => {
                let size = egui::vec2(ui_kit::LAYOUTS_WIDTH, 0.0);
                let window = egui::Rect::from_min_size(egui::Pos2::ZERO, ui_kit::LEAST_WINDOW);
                let mut layout = modeling.restored(Piece::Layouts, window).moved(
                    Piece::Layouts,
                    Dock::Left,
                    size,
                );
                if let Some(place) = layout.places.iter_mut().find(|p| p.dock == Dock::Left) {
                    place.align = layout::Align::Fill;
                    place.size[0] = ui_kit::LAYOUTS_WIDTH;
                }
                layout
            }
            Self::Presentation => match modeling.panel_of(Piece::Layers) {
                Some(side) => modeling.closing(side),
                None => modeling,
            },
        };
        Arranged {
            layout,
            bar: BarChoices::default(),
        }
    }
}

/// Which workspace: one that comes with Curva, or one the user saved, by its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Which {
    Standard(Standard),
    Saved(String),
}

/// A workspace the user saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Saved {
    name: String,
    arranged: Arranged,
}

/// Every workspace. The one in use is what is on screen, which `layout.json` and the settings
/// keep; the others are here as they were left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Workspaces {
    current: Which,
    #[serde(default)]
    saved: Vec<Saved>,
    /// Those left changed, to come back to as they were.
    #[serde(default)]
    left: Vec<(Which, Arranged)>,
    /// What is being asked about them.
    #[serde(skip)]
    asked: Option<Asked>,
}

/// A question about a workspace, in a dialog.
#[derive(Clone, Debug, PartialEq)]
enum Asked {
    /// The name to save under, as typed.
    Save(String),
    /// The new name of the one in use.
    Rename(String),
    Delete,
}

/// What was chosen in the menu.
enum Chosen {
    Go(Which),
    Ask(Asked),
    Reset,
    HidePanels,
    Focus,
}

impl Default for Workspaces {
    /// Before there were workspaces there was one arrangement: it is Modeling as it was left.
    fn default() -> Self {
        Self {
            current: Which::Standard(Standard::Modeling),
            saved: Vec::new(),
            left: Vec::new(),
            asked: None,
        }
    }
}

impl Workspaces {
    /// Those kept in `file`, or the standard ones when there is none or it cannot be read.
    pub(crate) fn load(file: &Path) -> Self {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let mut read: Self = serde_json::from_str(&text).unwrap_or_default();
        // An arrangement from another version may lack a panel, or have one Curva no longer has.
        for arranged in read.saved.iter_mut().map(|saved| &mut saved.arranged) {
            arranged.layout = arranged.layout.clone().usable();
        }
        for (_, arranged) in &mut read.left {
            arranged.layout = arranged.layout.clone().usable();
        }
        if read.fresh(&read.current).is_none() {
            read.current = Self::default().current;
        }
        read
    }

    fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(file, text)
    }

    /// `which` as it was saved, or as it comes with Curva.
    fn fresh(&self, which: &Which) -> Option<Arranged> {
        match which {
            Which::Standard(standard) => Some(standard.arranged()),
            Which::Saved(name) => {
                let mut saved = self.saved.iter();
                let saved = saved.find(|saved| saved.name == *name)?;
                Some(saved.arranged.clone())
            }
        }
    }

    /// Leaves the one in use as it is `now` for `which`, and returns how that was left.
    fn go(&mut self, which: Which, now: Arranged) -> Option<Arranged> {
        let fresh = self.fresh(&which)?;
        let from = self.current.clone();
        self.left.retain(|(kept, _)| *kept != from);
        self.left.push((from, now));
        let mut left = self.left.iter();
        let there = left.find(|(kept, _)| *kept == which);
        let there = there.map_or(fresh, |(_, arranged)| arranged.clone());
        self.current = which;
        Some(there)
    }

    /// Keeps `now` under `name`, in place of one already called so, and goes on in it.
    fn keep(&mut self, name: &str, now: Arranged) {
        let which = Which::Saved(name.to_owned());
        self.left.retain(|(kept, _)| *kept != which);
        self.saved.retain(|saved| saved.name != name);
        self.saved.push(Saved {
            name: name.to_owned(),
            arranged: now,
        });
        self.current = which;
    }

    /// The name of the one in use, if the user saved it.
    fn current_saved(&self) -> Option<&str> {
        match &self.current {
            Which::Saved(name) => Some(name),
            Which::Standard(_) => None,
        }
    }

    /// Renames the one in use, unless another has that name.
    fn rename(&mut self, name: &str) -> bool {
        let Some(before) = self.current_saved().map(str::to_owned) else {
            return false;
        };
        if before != name && self.saved.iter().any(|saved| saved.name == name) {
            return false;
        }
        for saved in self.saved.iter_mut().filter(|saved| saved.name == before) {
            name.clone_into(&mut saved.name);
        }
        self.current = Which::Saved(name.to_owned());
        true
    }

    /// Deletes the one in use and returns Modeling, to go on in.
    fn delete(&mut self) -> Option<Arranged> {
        let name = self.current_saved()?.to_owned();
        self.saved.retain(|saved| saved.name != name);
        self.left
            .retain(|(kept, _)| *kept != Which::Saved(name.clone()));
        self.current = Self::default().current;
        let left = self.left.iter().find(|(kept, _)| *kept == self.current);
        left.map(|(_, arranged)| arranged.clone())
            .or_else(|| self.fresh(&self.current))
    }
}

/// Where the workspaces are kept, beside the arrangement in use.
pub(crate) fn file() -> Option<PathBuf> {
    Some(crate::recovery::app_folder()?.join("workspaces.json"))
}

impl Curva {
    fn workspace_name(&self, which: &Which) -> String {
        match which {
            Which::Standard(standard) => self.text.render(&Message::new(standard.name_key())),
            Which::Saved(name) => name.clone(),
        }
    }

    /// The panels and the bar as they are now.
    fn arranged_now(&self) -> Arranged {
        Arranged {
            // What the window folded, or a click opened for now, is not part of it.
            layout: self.layout.settled(),
            bar: self.settings.bar.clone(),
        }
    }

    /// Puts the panels and the bar as `arranged`; they glide there.
    fn arrange_as(&mut self, arranged: Arranged) {
        self.show_panels_again();
        self.layout = arranged.layout;
        self.settings.bar = arranged.bar;
        self.frames.narrow = None;
        self.save_layout();
        self.save_settings();
        self.save_workspaces();
    }

    fn save_workspaces(&self) {
        if self.benchmark.is_none()
            && !self.startup.pictures_run
            && let Some(file) = file()
        {
            let _ = self.workspaces.save(&file);
        }
    }

    /// The workspace in use as it was saved, or as it comes with Curva.
    pub(crate) fn reset_workspace(&mut self) {
        if let Some(fresh) = self.workspaces.fresh(&self.workspaces.current) {
            self.arrange_as(fresh);
        }
    }

    /// Ctrl+Alt+S asks for a name to save under. Taken before Ctrl+S, which would answer it too.
    pub(crate) fn workspace_keys(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|input| input.consume_shortcut(&SAVE)) {
            self.workspaces.asked = Some(self.save_asked());
        }
    }

    /// The question for the name to save under, with the one in use to save again, or a new one.
    fn save_asked(&self) -> Asked {
        let new = || self.text.render(&Message::new("ui.workspace.mine"));
        let name = self.workspaces.current_saved().map(str::to_owned);
        Asked::Save(name.unwrap_or_else(new))
    }

    /// What the Workspaces button opens.
    pub(crate) fn workspaces_list(&mut self, ui: &mut egui::Ui) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let current = &self.workspaces.current;
        let all = Standard::ALL.map(Which::Standard).into_iter().chain(
            self.workspaces
                .saved
                .iter()
                .map(|saved| Which::Saved(saved.name.clone())),
        );
        let mut chosen = None;
        for (at, which) in all.enumerate() {
            let button = ui_kit::menu_choice(ui, which == *current, &self.workspace_name(&which));
            if let Some(spot) = ["0", "1", "2", "3", "4"].get(at) {
                ui_checks::note_spot(ui.ctx(), ("workspace", spot), button.rect);
            }
            if button.clicked() {
                chosen = Some(Chosen::Go(which));
            }
        }
        ui_kit::menu_line(ui);
        let mine = self.workspaces.current_saved().map(str::to_owned);
        let keys = ui.ctx().format_shortcut(&SAVE);
        let reset = self.text.render(&Message::with(
            "ui.workspace.reset",
            vec![self.workspace_name(current)],
        ));
        let mut item =
            |enabled: bool, spot: &'static str, word: String, keys: Option<&str>, what| {
                let button = ui_kit::menu_item(ui, enabled, word, keys);
                ui_checks::note_spot(ui.ctx(), ("workspace", spot), button.rect);
                if button.clicked() {
                    chosen = Some(what);
                }
            };
        let save = Chosen::Ask(self.save_asked());
        item(true, "save", say("ui.workspace.save"), Some(&keys), save);
        if let Some(name) = mine {
            let rename = Chosen::Ask(Asked::Rename(name));
            item(true, "rename", say("ui.workspace.rename"), None, rename);
            let delete = Chosen::Ask(Asked::Delete);
            item(true, "delete", say("ui.workspace.delete"), None, delete);
        }
        item(true, "reset", reset, None, Chosen::Reset);
        let hide = say("ui.menu.focus");
        item(true, "hide", hide, Some("F12"), Chosen::HidePanels);
        let focus = say("ui.menu.focus_view");
        item(true, "focus", focus, Some("Shift+F12"), Chosen::Focus);
        if let Some(chosen) = chosen {
            ui.close();
            self.workspace_chosen(chosen);
        }
    }

    fn workspace_chosen(&mut self, chosen: Chosen) {
        match chosen {
            Chosen::Go(which) => {
                let now = self.arranged_now();
                if which != self.workspaces.current
                    && let Some(there) = self.workspaces.go(which, now)
                {
                    self.arrange_as(there);
                }
            }
            Chosen::Ask(asked) => self.workspaces.asked = Some(asked),
            Chosen::Reset => self.reset_workspace(),
            Chosen::HidePanels => self.toggle_panels(),
            Chosen::Focus => self.ask_focus(!self.is_focused()),
        }
    }

    /// The question about a workspace, while one is asked.
    pub(crate) fn workspace_question(&mut self, ctx: &egui::Context) {
        let Some(mut asked) = self.workspaces.asked.take() else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let current = self.workspace_name(&self.workspaces.current);
        let (title, line, done) = match &asked {
            Asked::Save(_) => (
                "ui.workspace.save_title",
                "ui.workspace.keeps",
                "ui.workspace.keep",
            ),
            Asked::Rename(_) => ("ui.workspace.rename_title", "", "ui.workspace.do_rename"),
            Asked::Delete => (
                "ui.workspace.delete",
                "ui.workspace.deletes",
                "ui.workspace.do_delete",
            ),
        };
        let choices = [
            ui_kit::main_choice(say(done)),
            ui_kit::other_choice(say("ui.workspace.cancel")),
        ];
        let line = self.text.render(&Message::with(line, vec![current]));
        let mut entered = false;
        let answer = ui_kit::dialog(ctx, "workspace", &say(title), &choices, |ui| {
            if let Asked::Save(name) | Asked::Rename(name) = &mut asked {
                entered = ui_kit::name_field(ui, name);
            }
            if !matches!(asked, Asked::Rename(_)) {
                ui.label(ui_kit::quiet(line));
            }
        });
        if answer == Some(1) {
            return;
        }
        let answered = entered || answer == Some(0);
        if !(answered && self.workspace_answered(&asked)) {
            self.workspaces.asked = Some(asked);
        }
    }

    /// Does what was asked. False when the name cannot be used, to ask again.
    fn workspace_answered(&mut self, asked: &Asked) -> bool {
        match asked {
            Asked::Save(name) | Asked::Rename(name) if name.trim().is_empty() => return false,
            Asked::Save(name) => {
                let now = self.arranged_now();
                self.workspaces.keep(name.trim(), now);
                self.save_workspaces();
            }
            Asked::Rename(name) => {
                if !self.workspaces.rename(name.trim()) {
                    return false;
                }
                self.save_workspaces();
            }
            Asked::Delete => {
                if let Some(there) = self.workspaces.delete() {
                    self.arrange_as(there);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved() -> Arranged {
        Arranged {
            layout: Layout::default().moved(Piece::Properties, Dock::Left, egui::Vec2::ZERO),
            bar: BarChoices::default(),
        }
    }

    #[test]
    fn a_workspace_comes_back_as_it_was_left_and_resets_to_what_was_saved() {
        let mut all = Workspaces::default();
        all.keep("Mine", moved());
        let changed = Standard::Presentation.arranged();
        let modeling = all.go(Which::Standard(Standard::Modeling), changed.clone());
        assert_eq!(modeling, Some(Arranged::default()));
        let mine = Which::Saved("Mine".to_owned());
        assert_eq!(all.go(mine.clone(), Arranged::default()), Some(changed));
        assert_eq!(all.fresh(&mine), Some(moved()));
    }

    #[test]
    fn they_are_kept_and_one_that_cannot_be_read_gives_the_standard_ones() {
        let folder = std::env::temp_dir().join(format!("curva-workspaces-{}", std::process::id()));
        let file = folder.join("workspaces.json");
        let mut all = Workspaces::default();
        all.keep("Mine", moved());
        all.save(&file).unwrap();
        assert_eq!(Workspaces::load(&file), all);
        std::fs::write(&file, "not one").unwrap();
        assert_eq!(Workspaces::load(&file), Workspaces::default());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn only_a_saved_one_is_renamed_or_deleted() {
        let mut all = Workspaces::default();
        assert!(!all.rename("Other"));
        assert!(all.delete().is_none());
        all.keep("One", moved());
        all.keep("Two", moved());
        assert!(!all.rename("One"), "another has that name");
        assert!(all.rename("Three"));
        assert_eq!(all.current_saved(), Some("Three"));
        assert_eq!(all.delete(), Some(Arranged::default()));
        assert_eq!(all.saved.len(), 1);
        assert_eq!(all.current, Which::Standard(Standard::Modeling));
    }

    #[test]
    fn the_three_that_come_with_curva_hold_every_panel_once() {
        for standard in Standard::ALL {
            let layout = standard.arranged().layout;
            assert_eq!(layout.clone().usable(), layout, "{standard:?}");
        }
        let documentation = Standard::Documentation.arranged().layout;
        assert_eq!(documentation.on_side(Dock::Left).count(), 1);
        let presentation = Standard::Presentation.arranged().layout;
        assert_eq!(presentation.on_side(Dock::Right).count(), 0);
    }
}
