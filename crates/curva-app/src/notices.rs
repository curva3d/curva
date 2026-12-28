//! What happens once Curva opens, the notices above the command line, updates and recovery.

use crate::*;

/// A model left behind by a crash, and the update check and download.
#[derive(Default)]
pub(crate) struct Startup {
    /// A recovery file left by a Curva that did not close normally, waiting for the user to
    /// restore or discard it.
    pub(crate) left_behind: Option<std::path::PathBuf>,
    /// Pictures of the window being taken (`--ui-pictures`).
    pub(crate) ui_pictures: Option<crate::ui_pictures::UiPictures>,
    /// The self-driven checks of the window (`--ui-checks`), while they run.
    pub(crate) ui_checks: Option<crate::ui_checks::UiChecks>,
    /// Whether this run only takes pictures, so it keeps none of its layout or settings.
    pub(crate) pictures_run: bool,
    /// The answer of the check for updates, while it is under way.
    pub(crate) update_check: Option<std::sync::mpsc::Receiver<Option<updates::Release>>>,
    /// The update being downloaded.
    pub(crate) update_download:
        Option<std::sync::mpsc::Receiver<Result<std::path::PathBuf, String>>>,
    /// Whether Bevy's failure to draw has been said (#1028).
    pub(crate) bevy_failure_said: bool,
}

impl Startup {
    /// Nothing under way, with the model a crash left behind, if any.
    pub(crate) fn after(left_behind: Option<std::path::PathBuf>) -> Self {
        Self {
            left_behind,
            ..Self::default()
        }
    }
}

/// What clicking one of the command bar's own lines does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum NoticeAction {
    /// Nothing; it is only said.
    None,
    /// Download and install the update on offer.
    Update,
    /// Open a page in the browser.
    Open(String),
    /// Add Curva to the Linux desktop's applications (spec `feedback-0.4.2.md` §2).
    AddToApplications,
}

/// One of the command bar's own lines, above the command history.
#[derive(Clone, Debug)]
pub(crate) struct Notice {
    pub(crate) text: String,
    pub(crate) action: NoticeAction,
    /// When it was first shown, for its glow.
    pub(crate) born: Option<f64>,
}

impl Notice {
    pub(crate) fn new(text: String, action: NoticeAction) -> Self {
        Self {
            text,
            action,
            born: None,
        }
    }
}

/// The model in a file given at start-up: a `.curva` file as it always was, and any other file
/// by the format that opens it. `None` when it cannot be read; Curva then starts empty.
fn read_at_start(doc: &Document, path: &std::path::Path) -> Option<Document> {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("curva"))
    {
        return Document::open(path).ok();
    }
    let open = doc.formats().of(path).and_then(|format| format.open)?;
    open(path, &path.display().to_string(), doc)
        .ok()
        .map(|(model, _)| model)
}

/// Adds `line` to `curva.log` in Curva's folder, where a user can find it without a console.
pub(crate) fn append_to_log(line: &str) {
    use std::io::Write;
    let Some(folder) = recovery::app_folder() else {
        return;
    };
    let _ = std::fs::create_dir_all(&folder);
    if let Ok(mut log) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("curva.log"))
    {
        let _ = writeln!(log, "{line}");
    }
}

/// Opens a page in the system's browser.
pub(crate) fn open_link(url: &str) {
    let result = if cfg!(target_os = "windows") {
        quiet_command("cmd").args(["/C", "start", "", url]).spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(url).spawn()
    };
    let _ = result;
}

/// Opens a folder in the system's file manager.
pub(crate) fn open_folder(folder: &std::path::Path) {
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program).arg(folder).spawn();
}

impl Curva {
    /// What happens once Curva has opened: the model given on the command line opens, the check
    /// for updates starts in the background, and the command line says what an update brought.
    pub(crate) fn opened(mut self, ctx: &egui::Context, file: Option<&std::path::Path>) -> Self {
        if let Some(path) = file
            && let Some(model) = read_at_start(&self.doc, path)
        {
            self.doc.replace_with(model);
        }
        if self.benchmark.is_some() {
            return self;
        }
        file_templates::use_own_folder();
        if file.is_none() {
            self.start_with_template();
        }
        if let Some(version) = updates::just_updated() {
            let (a, b, c) = version;
            let text = format!("{a}.{b}.{c}");
            let line = self
                .text
                .render(&Message::with("ui.update.done", vec![text.clone()]));
            self.notices.push(Notice::new(
                line,
                NoticeAction::Open(format!("{}{text}", updates::NOTES)),
            ));
        }
        // The first time Curva runs from an AppImage, offer it a place in the applications.
        if !self.settings.desktop_offered
            && desktop::appimage().is_some()
            && desktop::data_home().is_some_and(|data| !desktop::added(&data))
        {
            let line = self.text.render(&Message::new("ui.desktop.offer"));
            self.notices
                .push(Notice::new(line, NoticeAction::AddToApplications));
            self.settings.desktop_offered = true;
            self.save_settings();
        }
        if self.settings.check_updates {
            let (sender, receiver) = std::sync::mpsc::channel();
            let repaint = ctx.clone();
            std::thread::spawn(move || {
                let _ = sender.send(updates::check());
                repaint.request_repaint();
            });
            self.startup.update_check = Some(receiver);
        }
        self
    }

    /// Adds Curva to the desktop's applications, or removes it; returns whether that worked.
    pub(crate) fn set_in_applications(&self, wanted: bool) -> bool {
        let (Some(data), Some(appimage)) = (desktop::data_home(), desktop::appimage()) else {
            return false;
        };
        if wanted {
            desktop::add(&data, &appimage).is_ok()
        } else {
            desktop::remove(&data).is_ok()
        }
    }

    /// Takes in what the command line has to say of its own: an update on offer, what an update
    /// brought, Bevy's failure to draw, and what the document said.
    pub(crate) fn notice_news(&mut self, ctx: &egui::Context) {
        self.receive_update(ctx);
        self.say_bevy_failure();
        self.show_document_notes();
    }

    /// Does what the notice at `index` offers.
    pub(crate) fn notice_clicked(&mut self, ctx: &egui::Context, index: usize) {
        match self.notices[index].action.clone() {
            NoticeAction::Update => self.start_update(ctx),
            NoticeAction::Open(url) => open_link(&url),
            NoticeAction::AddToApplications => {
                let line = self
                    .text
                    .render(&Message::new(if self.set_in_applications(true) {
                        "ui.desktop.added"
                    } else {
                        "ui.desktop.failed"
                    }));
                self.notices
                    .insert(0, Notice::new(line, NoticeAction::None));
            }
            NoticeAction::None => {}
        }
    }

    /// Says which materials a drawing shows as outlines only, having no hatch definition: one
    /// line naming them all, said once however often the drawing is made.
    pub(crate) fn notice_unhatched(&mut self, materials: &[String]) {
        add_unhatched_notice(&self.text, &mut self.notices, materials);
    }

    /// Shows the notices the document said (`log_file::say`), such as a wall that could not be
    /// rebuilt, in the command bar, worded from the text catalogue. Their details are in the log.
    fn show_document_notes(&mut self) {
        for (key, values) in curva_document::log_file::take_said() {
            let line = self.text.render(&Message::with(key, values));
            self.notices.push(Notice::new(line, NoticeAction::None));
        }
    }

    /// Says once, above the command history and in `curva.log`, why Bevy stopped drawing the
    /// views' surfaces, if it has (#1028).
    fn say_bevy_failure(&mut self) {
        if self.startup.bevy_failure_said {
            return;
        }
        let Some(reason) = curva_viewport::bevy_failure() else {
            return;
        };
        self.startup.bevy_failure_said = true;
        append_to_log(&format!("Bevy stopped drawing: {reason}"));
        let line = self
            .text
            .render(&Message::with("ui.bevy.failed", vec![reason]));
        self.notices
            .insert(0, Notice::new(line, NoticeAction::None));
    }

    /// Takes the answer of the check for updates, and the download, when they come.
    pub(crate) fn receive_update(&mut self, ctx: &egui::Context) {
        if let Some(receiver) = &self.startup.update_check
            && let Ok(found) = receiver.try_recv()
        {
            self.startup.update_check = None;
            if let Some(release) = found {
                let line = self.text.render(&Message::with(
                    "ui.update.available",
                    vec![release.version_text()],
                ));
                self.notices
                    .insert(0, Notice::new(line, NoticeAction::Update));
                self.update = Some(release);
            }
        }
        if let Some(receiver) = &self.startup.update_download
            && let Ok(result) = receiver.try_recv()
        {
            self.startup.update_download = None;
            let version = self
                .update
                .as_ref()
                .map(updates::Release::version_text)
                .unwrap_or_default();
            match result
                .and_then(|file| updates::install(&file, &version, self.doc.path()).map(|()| file))
            {
                Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Err(error) => {
                    let line = self
                        .text
                        .render(&Message::with("ui.update.failed", vec![error]));
                    self.notices
                        .insert(0, Notice::new(line, NoticeAction::None));
                }
            }
        }
    }

    /// Downloads the update in the background, saving the model first if it has a file.
    pub(crate) fn start_update(&mut self, ctx: &egui::Context) {
        let Some(release) = self.update.clone() else {
            return;
        };
        if self.startup.update_download.is_some() {
            return;
        }
        // Saving a model with parts it could not read would drop them: the update waits instead.
        if update_waits_for_save(&self.doc) {
            let line = self.text.render(&Message::new("warn.update.left_out"));
            self.notices
                .insert(0, Notice::new(line, NoticeAction::None));
            return;
        }
        if let Some(path) = self.doc.path().map(std::path::Path::to_path_buf)
            && let Err(error) = self.doc.save(&path)
        {
            // The update installs and closes Curva: a model that did not save is not left behind.
            let text = vec![error.to_string()];
            let line = self
                .text
                .render(&Message::with("error.update.save_failed", text));
            self.notices
                .insert(0, Notice::new(line, NoticeAction::None));
            return;
        }
        let line = self.text.render(&Message::with(
            "ui.update.downloading",
            vec![release.version_text()],
        ));
        self.notices
            .insert(0, Notice::new(line, NoticeAction::None));
        let (sender, receiver) = std::sync::mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let _ = sender.send(updates::download(&release));
            repaint.request_repaint();
        });
        self.startup.update_download = Some(receiver);
    }

    /// Offers back the model a Curva that did not close normally left behind.
    pub(crate) fn recovery_window(&mut self, ui: &mut egui::Ui) {
        let Some(file) = self.startup.left_behind.clone() else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let buttons = [
            ui_kit::main_choice(say("ui.recovery.restore")),
            ui_kit::other_choice(say("ui.recovery.discard")),
            // Last, so Escape and a click outside answer with it: the file is kept.
            ui_kit::other_choice(say("ui.recovery.later")),
        ];
        let answer = ui_kit::dialog(ui.ctx(), "recovery", &say("ui.recovery"), &buttons, |ui| {
            ui.label(say("ui.recovery.question"));
        });
        let (restore, discard, later) = (answer == Some(0), answer == Some(1), answer == Some(2));
        if restore {
            self.startup.left_behind = None;
            match recovery::restore(&file) {
                Ok(doc) => {
                    self.doc.replace_with(doc);
                    self.doc.mark_unsaved();
                    self.drawn = None;
                    // The restored model is saved under this Curva's own recovery name before the
                    // old recovery file goes: if this write fails, the old file stays.
                    let saved = self
                        .autosave
                        .as_mut()
                        .is_none_or(|autosave| autosave.write_now(&self.doc));
                    if saved {
                        recovery::discard(&file);
                    }
                    let line = self.text.render(&Message::new("done.recovered"));
                    self.processor.note(line);
                }
                Err(error) => {
                    let line = self
                        .text
                        .render(&Message::with("error.recovery", vec![error]));
                    self.processor.note(line);
                }
            }
        } else if discard {
            self.startup.left_behind = None;
            recovery::discard(&file);
        } else if later {
            self.startup.left_behind = None;
            let line = self.text.render(&Message::new("done.recovery_kept"));
            self.processor.note(line);
        }
    }
}

/// The notice that the settings file could not be read and was kept beside itself, when it was.
pub(crate) fn settings_notice(damaged: bool) -> Vec<Notice> {
    if !damaged {
        return Vec::new();
    }
    let line = Translations::english().render(&Message::new("ui.settings.damaged"));
    vec![Notice::new(line, NoticeAction::None)]
}

/// Adds the notice naming `materials` as having no hatch, unless there are none or it is there.
fn add_unhatched_notice(text: &Translations, notices: &mut Vec<Notice>, materials: &[String]) {
    if materials.is_empty() {
        return;
    }
    let line = text.render(&Message::with(
        "ui.print.no_hatch",
        vec![materials.join(", ")],
    ));
    if notices.iter().all(|notice| notice.text != line) {
        notices.push(Notice::new(line, NoticeAction::None));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_rhino_file_given_at_start_is_read_by_its_format() {
        let path = std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../curva-3dm/tests/files/v5_my_curves.3dm"
        ));
        let doc = curva_formats::new_document();
        assert!(read_at_start(&doc, path).is_some());
    }

    #[test]
    fn a_missing_file_given_at_start_gives_no_model() {
        let path = std::path::Path::new("/nonexistent/curva-test/missing.3dm");
        assert!(read_at_start(&curva_formats::new_document(), path).is_none());
    }

    #[test]
    fn only_files_a_format_opens_start_the_program_with_the_model() {
        assert!(crate::arguments::opens_at_start("model.curva"));
        assert!(crate::arguments::opens_at_start("model.3DM"));
        assert!(crate::arguments::opens_at_start("plan.dwg"));
        assert!(!crate::arguments::opens_at_start("picture.png"));
        assert!(!crate::arguments::opens_at_start("--open"));
    }

    use super::*;

    fn said(materials: &[&str], times: usize) -> Vec<String> {
        let text = Translations::english();
        let materials: Vec<String> = materials.iter().map(|m| (*m).to_owned()).collect();
        let mut notices = Vec::new();
        for _ in 0..times {
            add_unhatched_notice(&text, &mut notices, &materials);
        }
        notices.into_iter().map(|notice| notice.text).collect()
    }

    #[test]
    fn a_material_with_no_hatch_is_named_once() {
        let lines = said(&["cork"], 3);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("cork"), "{lines:?}");
    }

    #[test]
    fn several_materials_share_one_notice_and_none_gets_none() {
        let lines = said(&["cork", "straw"], 1);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("cork, straw"), "{lines:?}");
        assert!(said(&[], 1).is_empty());
    }
}

/// Whether an update must wait: the model has parts that could not be read on opening, and saving it
/// would drop them for good. The user saves it first (Save As), and then updates.
pub(crate) fn update_waits_for_save(doc: &curva_document::Document) -> bool {
    doc.left_out_on_open()
}

#[cfg(test)]
mod update_tests {
    use super::update_waits_for_save;
    use curva_document::Document;

    #[test]
    fn a_model_with_nothing_left_out_updates_as_before() {
        assert!(!update_waits_for_save(&Document::default()));
    }
}
