//! The card on an empty model (spec `ui-frame.md`, step 11): Add ground floor, Import, Open and the
//! files opened last. It leaves with the first thing drawn and while a command runs, and does not
//! come back when that is undone; a new file has it again.

use crate::recent::{self, Day, RecentFiles};
use crate::*;
use std::path::PathBuf;

/// How many recent files the card shows.
const SHOWN: usize = 4;

/// The card, and the list of recent files behind it.
#[derive(Default)]
pub(crate) struct StartCard {
    /// The files opened last, once read.
    recent: Option<RecentFiles>,
    /// The model (`Document::arrivals`) that has had something in it, so that undoing it all does
    /// not bring the card back.
    used: Option<u64>,
    /// The file last put in the list, and the model it was then.
    noted: Option<(PathBuf, u64)>,
    /// How far it is in sight, from 0 to 1.
    pub(crate) seen: f32,
    /// Whether a check wants the card, which otherwise stays out of the checks' way.
    pub(crate) in_checks: bool,
}

/// What was clicked on the card.
enum Pressed {
    GroundFloor,
    Command(&'static str),
    File(PathBuf),
}

impl Curva {
    /// Puts the model's file first in the list of recent files when it is opened or saved under
    /// another name. Runs that measure or take pictures keep no list.
    pub(crate) fn note_recent_file(&mut self) {
        let now = self
            .doc
            .path()
            .map(|path| (path.to_path_buf(), self.doc.arrivals()));
        if now == self.start.noted {
            return;
        }
        self.start.noted = now;
        let real = self.benchmark.is_none() && (!self.startup.pictures_run || self.start.in_checks);
        let Some((path, _)) = self.start.noted.clone().filter(|_| real) else {
            return;
        };
        let at = jiff::Timestamp::now().as_second();
        self.change_recent(|recent| recent.add(&path, at));
    }

    fn change_recent(&mut self, change: impl FnOnce(&mut RecentFiles)) {
        let file = recent::file();
        // Read again, as another Curva may have changed it.
        let mut list = file.as_deref().map(RecentFiles::load).unwrap_or_default();
        change(&mut list);
        if let Some(file) = &file {
            let _ = list.save(file);
        }
        self.start.recent = Some(list);
    }

    /// Whether the card is to be in sight: on a model with nothing in it and never anything since
    /// it was started, while no command runs, no sheet is open and all panels show.
    fn start_card_wanted(&mut self) -> bool {
        let state = self.doc.state();
        let empty = state.objects.is_empty()
            && state.blocks.is_empty()
            && state.levels.is_empty()
            && self.doc.layouts().is_empty()
            && self.doc.path().is_none();
        if !empty {
            self.start.used = Some(self.doc.arrivals());
        }
        let quiet =
            self.benchmark.is_none() && (!self.startup.pictures_run || self.start.in_checks);
        let asked = self.startup.left_behind.is_some() || self.window_closing != Default::default();
        quiet
            && self.start.used != Some(self.doc.arrivals())
            && !self.processor.is_running()
            && !self.is_focused()
            && !asked
    }

    /// The card, a little above the middle of the room the panels leave (`free`); it gives way to a panel floating there.
    pub(crate) fn start_card(&mut self, ctx: &egui::Context, free: egui::Rect) {
        self.note_recent_file();
        let wanted = self.start_card_wanted();
        let place = free.center() - egui::vec2(0.0, free.height() * ui_kit::START_CARD_ABOVE);
        let covered = self.frames.drawn_panels.iter().any(|(panel, rect)| {
            let half = egui::Vec2::splat(ui_kit::START_CARD / 2.0);
            let card = egui::Rect::from_min_max(place - half, place + half);
            self.layout.floats(*panel) && rect.intersects(card)
        });
        let id = egui::Id::NULL.with("start card shown");
        let seen = ui_kit::fade(ctx, id, wanted && !covered);
        self.start.seen = seen;
        if seen <= 0.0 {
            return;
        }
        let file = recent::file();
        let list = self
            .start
            .recent
            .get_or_insert_with(|| file.as_deref().map(RecentFiles::load).unwrap_or_default());
        let now = jiff::Zoned::now();
        let text = &self.text;
        let say = |key: &'static str| text.render(&Message::new(key));
        let files: Vec<ui_kit::StartFile> = list.files()[..list.files().len().min(SHOWN)]
            .iter()
            .map(|file| {
                let name = |part: Option<&std::ffi::OsStr>| {
                    part.map(|part| part.to_string_lossy().into_owned())
                        .unwrap_or_default()
                };
                ui_kit::StartFile {
                    name: name(file.path.file_name()),
                    folder: name(file.path.parent().and_then(std::path::Path::file_name)),
                    when: match recent::day(file.at, &now) {
                        Day::Today => say("ui.start.today"),
                        Day::Yesterday => say("ui.start.yesterday"),
                        Day::On(day) => day,
                    },
                    path: file.path.display().to_string(),
                }
            })
            .collect();
        let words = ui_kit::StartWords {
            title: say("ui.start.title"),
            line: say("ui.start.line"),
            buttons: ["ui.levels.add_ground", "ui.start.import", "ui.start.open"].map(say),
        };
        let glass = self.settings.glass;
        let pressed = match ui_kit::start_card(ctx, place, glass, seen, &words, &files) {
            Some(ui_kit::StartPressed::Button(0)) => Pressed::GroundFloor,
            Some(ui_kit::StartPressed::Button(1)) => Pressed::Command("Import"),
            Some(ui_kit::StartPressed::Button(_)) => Pressed::Command("Open"),
            Some(ui_kit::StartPressed::File(at)) => Pressed::File(list.files()[at].path.clone()),
            None => return,
        };
        // While it fades out it takes no clicks.
        if wanted {
            self.start_with(pressed);
        }
    }

    fn start_with(&mut self, pressed: Pressed) {
        match pressed {
            Pressed::GroundFloor => self.add_level(),
            Pressed::Command(name) => self.run_from_button(name),
            Pressed::File(path) if path.is_file() => {
                self.run_from_button("Open");
                self.processor
                    .submit(&mut self.doc, &path.display().to_string());
            }
            Pressed::File(path) => {
                self.change_recent(|recent| recent.remove(&path));
                let gone = Message::with("ui.start.gone", vec![path.display().to_string()]);
                let line = self.text.render(&gone);
                self.processor.note(line);
            }
        }
    }
}
