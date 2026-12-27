//! The held-button steps of the window checks: `Step::Press`, `Step::Move` and `Step::Release`,
//! which keep a button down across steps so that a picture can be taken while a drag is held.

use super::*;

impl Curva {
    /// Presses a button on a spot and keeps it down with `modifiers` held.
    pub(super) fn press_step(
        &mut self,
        ctx: &egui::Context,
        run: &mut UiChecks,
        spot: Spot,
        button: egui::PointerButton,
        modifiers: egui::Modifiers,
    ) -> bool {
        match self.resolve(ctx, spot) {
            Some(at) => {
                run.timed.push((0, egui::Event::PointerMoved(at)));
                // egui reads the held keys from these events, so they come before the press.
                run.timed
                    .push((HOVER, egui::Event::ModifiersChanged(modifiers)));
                run.timed
                    .push((HOVER, pointer_button_with(at, button, true, modifiers)));
                run.held = Some(at);
                run.record(&format!("INFO press {spot:?} with {button:?}, held"));
                run.wait = HOVER + 2;
                false
            }
            None => {
                run.report(true, "press", Err(format!("{spot:?} is not on screen")));
                true
            }
        }
    }

    /// Moves the held pointer to a spot in steps, the button still down.
    pub(super) fn move_step(
        &mut self,
        ctx: &egui::Context,
        run: &mut UiChecks,
        spot: Spot,
    ) -> bool {
        let (Some(from), Some(to)) = (run.held, self.resolve(ctx, spot)) else {
            run.report(
                true,
                "move",
                Err("no button is held, or the spot is not on screen".to_owned()),
            );
            return true;
        };
        const STEPS: u32 = 10;
        for step in 1..=STEPS {
            let pos = from + (to - from) * (step as f32 / STEPS as f32);
            run.timed.push((2 * step, egui::Event::PointerMoved(pos)));
        }
        run.held = Some(to);
        run.record(&format!("INFO move {spot:?}, button still held"));
        run.wait = 2 * STEPS + AFTER;
        false
    }

    /// Releases the held button where the pointer is, with `modifiers` for that frame.
    pub(super) fn release_step(
        &mut self,
        run: &mut UiChecks,
        button: egui::PointerButton,
        modifiers: egui::Modifiers,
    ) -> bool {
        let Some(at) = run.held.take() else {
            run.report(true, "release", Err("no button is held".to_owned()));
            return true;
        };
        run.timed
            .push((0, egui::Event::ModifiersChanged(modifiers)));
        run.timed
            .push((0, pointer_button_with(at, button, false, modifiers)));
        // The modifiers go off on the frame after the release.
        run.timed
            .push((1, egui::Event::ModifiersChanged(egui::Modifiers::NONE)));
        run.record("INFO release");
        run.wait = AFTER;
        false
    }
}
