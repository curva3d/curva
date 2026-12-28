//! The Focus view (owner, 22 December 2026: a view "where everything is hidden to look at the
//! model in focus or quick presentation"): Curva fills the screen with the model alone. A small
//! bar low in the window names the open view and leaves; commands work as everywhere, in a command
//! line that takes the bar's place while it is needed.

use crate::layout::{Align, Dock, Layout, PanelId, Piece, Place};
use crate::panels::frames::PanelEvent;
use crate::ui_kit::Description;
use crate::*;
use curva_commands::HistoryLine;

/// The Focus view while it shows: what to put back on leaving, and what shows in it now.
pub(crate) struct FocusView {
    /// What was selected, to put back unless something is selected or changed meanwhile.
    selection: Vec<u64>,
    /// Where the undo history stood.
    undo_mark: usize,
    /// Whether the window already filled the screen.
    filled: bool,
    /// Whether the grid shows, off to begin with.
    grid: bool,
    /// Whether the command line shows its history (F2).
    history: bool,
    /// Something was done that shows the small bar again.
    woken: bool,
    /// When the pointer last moved, and until when the command line says what was done.
    moved: f64,
    told_until: f64,
    /// Whether a command ran, and the history's length and last line, when last looked at.
    running: bool,
    last: (usize, Option<HistoryLine>),
    /// Whether the command line has the small bar's place, and whether that and the pointer show.
    line: bool,
    awake: bool,
}

/// Whether the small bar and the pointer show: the pointer moved less than two seconds before, or
/// something `holds` them.
fn is_awake(now: f64, moved: f64, holds: bool) -> bool {
    holds || now - moved < ui_kit::FOCUS_REST
}

/// The command line where the Focus view has it, low in the middle of `window`, `tall` with its
/// history or as `layout` has it.
fn line_place(layout: &Layout, tall: bool, window: egui::Rect) -> (Place, egui::Rect) {
    let height = if tall {
        window.height() / 2.0
    } else {
        ui_kit::COMMAND_HEIGHT
    };
    let place = Place {
        pieces: vec![Piece::Command],
        active: 0,
        dock: Dock::Bottom,
        align: Align::Centre,
        size: [ui_kit::COMMAND_WIDTH, height],
        hidden: false,
    };
    let mut alone = layout.clone();
    alone.command_folded &= !tall;
    let width = ui_kit::COMMAND_WIDTH.min(window.width() - 2.0 * layout::GAP);
    let size = egui::vec2(width, alone.command_height(height));
    let foot = window.center_bottom() - egui::vec2(size.x / 2.0, size.y + layout::GAP);
    (place, egui::Rect::from_min_size(foot, size))
}

impl Curva {
    /// Whether the Focus view shows.
    pub(crate) fn is_focused(&self) -> bool {
        self.frames.focus.is_some()
    }

    /// Goes into the Focus view, or out of it, as the next frame starts.
    pub(crate) fn ask_focus(&mut self, on: bool) {
        self.frames.focus_asked = Some(on);
    }

    /// Whether the grid shows: the Focus view has its own answer, which Settings never keeps.
    pub(crate) fn shows_grid(&self) -> bool {
        match &self.frames.focus {
            Some(focus) => focus.grid,
            None => self.settings.grid,
        }
    }

    /// Shows the grid or hides it (F7).
    pub(crate) fn toggle_grid(&mut self) {
        if let Some(focus) = &mut self.frames.focus {
            focus.grid = !focus.grid;
        } else {
            self.settings.grid = !self.settings.grid;
            self.save_settings();
        }
    }

    /// Shows the small bar, as moving the pointer does.
    pub(crate) fn wake_focus(&mut self) {
        if let Some(focus) = &mut self.frames.focus {
            focus.woken = true;
        }
    }

    /// Shows the history in the Focus view's command line, or not; the other way with `None`.
    pub(crate) fn focus_history(&mut self, shown: Option<bool>) {
        if let Some(focus) = &mut self.frames.focus {
            focus.history = shown.unwrap_or(!focus.history);
        }
    }

    /// Goes in or out if that was asked, then works out what shows now.
    pub(crate) fn follow_focus(&mut self, ctx: &egui::Context) {
        match self.frames.focus_asked.take() {
            Some(true) if !self.is_focused() => self.enter_focus(ctx),
            Some(false) => self.leave_focus(ctx),
            _ => {}
        }
        let running = self.processor.is_running();
        let lines = self.processor.history();
        let last = (lines.len(), lines.last().map(|line| (*line).clone()));
        let picked = !self.doc.selection().is_empty();
        let busy = !self.typed.is_empty() || !curva_document::progress::running().is_empty();
        let Some(focus) = &mut self.frames.focus else {
            return;
        };
        if picked {
            focus.selection.clear();
        }
        let (now, moved) = ctx.input(|input| {
            let pointer = &input.pointer;
            let moved = pointer.delta() != egui::Vec2::ZERO || pointer.any_down();
            (input.time, moved)
        });
        if moved || std::mem::take(&mut focus.woken) {
            focus.moved = now;
        }
        if (focus.running && !running) || focus.last != last {
            focus.told_until = now + ui_kit::FOCUS_TOLD;
        }
        focus.running = running;
        focus.last = last;
        focus.line = running || busy || focus.history || now < focus.told_until;
        // The pointer is needed while a command asks for points.
        let holds = running || egui::Popup::is_any_open(ctx) || self.mouse.object_menu.is_some();
        focus.awake = is_awake(now, focus.moved, holds);
        // Nothing else draws a frame when the pointer is still, so the times ask for theirs.
        let next = [focus.told_until, focus.moved + ui_kit::FOCUS_REST];
        for wait in next
            .map(|at| at - now)
            .into_iter()
            .filter(|wait| *wait > 0.0)
        {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
    }

    /// Only the model: the window fills the screen, without the grid or the selection. A command
    /// already running goes on, with what it works on.
    fn enter_focus(&mut self, ctx: &egui::Context) {
        let running = self.processor.is_running();
        let mut selection = Vec::new();
        if !running {
            selection = self.doc.selection();
            self.select_nothing();
        }
        let lines = self.processor.history();
        let last = (lines.len(), lines.last().map(|line| (*line).clone()));
        let (now, filled) = ctx.input(|input| (input.time, input.viewport().fullscreen));
        self.frames.focus = Some(FocusView {
            selection,
            undo_mark: self.doc.undo_mark(),
            filled: filled == Some(true),
            grid: false,
            history: false,
            woken: false,
            moved: now,
            told_until: now,
            running,
            last,
            line: running,
            awake: true,
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
    }

    /// Everything back as it was; the selection too, if nothing was selected or changed meanwhile.
    fn leave_focus(&mut self, ctx: &egui::Context) {
        let Some(focus) = self.frames.focus.take() else {
            return;
        };
        if !focus.filled {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        let untouched = self.doc.selection().is_empty() && self.doc.undo_mark() == focus.undo_mark;
        if untouched && !self.processor.is_running() {
            self.doc.select(&focus.selection);
        }
    }

    /// What the Focus view has over the model in `window`: the command line or the small bar.
    pub(crate) fn focus_pieces(&mut self, ctx: &egui::Context, window: egui::Rect) {
        let Some(focus) = &self.frames.focus else {
            return;
        };
        let (line, history) = (focus.line, focus.history);
        if !line {
            self.focus_keys(ctx);
        }
        self.focus_line(ctx, window, line, history);
        self.focus_bar(ctx, window, line);
    }

    /// Page Up and Page Down go through the open views, as a presenter's remote sends them.
    fn focus_keys(&mut self, ctx: &egui::Context) {
        let pressed = |key| ctx.input(|input| input.key_pressed(key) && !input.modifiers.command);
        let by =
            isize::from(pressed(egui::Key::PageDown)) - isize::from(pressed(egui::Key::PageUp));
        if by != 0 {
            self.step_tab(by);
            self.wake_focus();
        }
    }

    /// The command line, in sight while it is needed. It is drawn past the window's edge the rest
    /// of the time, so that it takes what is typed.
    fn focus_line(&mut self, ctx: &egui::Context, window: egui::Rect, shown: bool, tall: bool) {
        let (place, rect) = line_place(&self.layout, tall, window);
        let away = window.max.y + layout::GAP + SHADOW_ROOM - rect.min.y;
        let target = rect.translate(egui::vec2(0.0, if shown { 0.0 } else { away }));
        let panel: PanelId = place.id();
        let id = egui::Id::NULL.with(("panel place", panel));
        let drawn = ui_kit::glide_rect(ctx, id, target);
        self.frames.drawn_panels.retain(|(p, _)| *p != panel);
        self.frames.drawn_panels.push((panel, drawn));
        if matches!(
            self.panel_area(ctx, &place, drawn, false),
            PanelEvent::Stretched
        ) {
            self.focus_history(None);
        }
    }

    /// The small bar: the open view's name, the ones before and after it, the display style, Done.
    fn focus_bar(&mut self, ctx: &egui::Context, window: egui::Rect, line: bool) {
        let awake = self.frames.focus.as_ref().is_some_and(|focus| focus.awake);
        let id = egui::Id::NULL.with("focus bar shown");
        let seen = ui_kit::fade(ctx, id, awake);
        let here = f32::from(u8::from(!line));
        let here = ui_kit::glide(ctx, id.with("place"), here, ui_kit::SLIDE_TIME);
        if seen <= 0.0 || here <= 0.0 {
            return;
        }
        let titles = self.tab_titles();
        let showing = self.open_views.showing();
        let at = titles.iter().position(|(id, ..)| *id == showing);
        let at = at.unwrap_or_default();
        let count = titles.len();
        let several = count > 1;
        let mut step = 0;
        let mut style = None;
        let below = (1.0 - here) * (ui_kit::BAR_HEIGHT + 2.0 * layout::GAP);
        let foot = window.center_bottom() - egui::vec2(0.0, layout::GAP - below);
        let glass = self.settings.glass;
        let (rect, done) = ui_kit::focus_bar(ctx, foot, glass, seen, |ui| {
            // As wide as the longest name, so that the arrows stay under the pointer.
            let names = titles.iter().map(|(_, name, _)| name.as_str());
            let widest = names.map(|name| ui_kit::focus_words_width(ui, name));
            let widest = widest.fold(0.0, f32::max).min(ui_kit::VIEW_TAB_NAME);
            let mut arrow = |ui: &mut egui::Ui, by: isize, key: &'static str| {
                let towards = egui::vec2(by as f32, 0.0);
                let keys = if by < 0 { "Page Up" } else { "Page Down" };
                let about = Description {
                    keys: keys.to_owned(),
                    ..self.about(key)
                };
                let button = ui_kit::focus_arrow(ui, towards, about);
                ui_checks::note_spot(ui.ctx(), ("focus", key), button.rect);
                if button.clicked() {
                    step = by;
                }
            };
            if several {
                arrow(ui, -1, "ui.open_views.previous");
            }
            if let Some((_, name, _)) = titles.get(at) {
                ui_kit::focus_words(ui, name, widest, false);
            }
            if several {
                let said = |at: usize| {
                    let numbers = vec![at.to_string(), count.to_string()];
                    self.text.render(&Message::with("ui.focus.count", numbers))
                };
                let width = ui_kit::focus_words_width(ui, &said(count));
                ui_kit::focus_words(ui, &said(at + 1), width, true);
                arrow(ui, 1, "ui.open_views.next");
            }
            ui_kit::focus_line(ui);
            let above = |opener: &egui::Response, add: &mut dyn FnMut(&mut egui::Ui)| {
                ui_kit::popup_above(opener, ui_kit::MENU_WIDTH, add);
            };
            let display = self.panes[self.active].display;
            style = self.style_menu(ui, display, ui_kit::Opener::Head, above);
            let done = ui_kit::focus_button(ui, self.about("ui.focus.done"));
            ui_checks::note_spot(ui.ctx(), ("focus", "done"), done.rect);
            done.clicked()
        });
        ui_checks::note_spot(ctx, ("focus", "bar"), rect);
        if ctx.input(|input| input.pointer.hover_pos().is_some_and(|p| rect.contains(p))) {
            self.wake_focus();
        }
        if step != 0 {
            self.step_tab(step);
        }
        if let Some(mode) = style {
            self.panes[self.active].set_display(mode);
        }
        if done {
            self.ask_focus(false);
        }
    }

    /// Hides the pointer once it has rested in the Focus view, after everything else said how it
    /// looks.
    pub(crate) fn rest_pointer(&self, ctx: &egui::Context) {
        if self.frames.focus.as_ref().is_some_and(|focus| !focus.awake) {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_small_bar_goes_after_two_seconds_unless_something_holds_it() {
        assert!(is_awake(11.9, 10.0, false));
        assert!(!is_awake(12.1, 10.0, false));
        assert!(is_awake(60.0, 10.0, true));
    }

    #[test]
    fn the_command_line_is_low_in_the_middle_wherever_it_was() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0));
        let moved = Layout::default().moved(Piece::Command, Dock::Left, egui::Vec2::ZERO);
        let (place, rect) = line_place(&moved, false, window);
        assert_eq!(place.id(), Piece::Command);
        assert_eq!(rect.center().x, 800.0);
        assert_eq!(rect.max.y, 1000.0 - layout::GAP);
        let (_, tall) = line_place(&moved, true, window);
        assert_eq!((tall.max.y, tall.height()), (rect.max.y, 500.0));
    }
}
