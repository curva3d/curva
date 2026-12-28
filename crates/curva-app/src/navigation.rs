//! Which drag moves a view, and with which keys: a profile's navigation rules (#489, step 2).
//! Curva's own profile is the drags Curva made before profiles: a right drag orbits a perspective
//! view and pans a parallel one, Shift with a right drag pans, Ctrl with a right drag zooms to the
//! cursor, and a middle drag pans. The wheel zooms, as before (`scrolling`). The rules are kept in
//! Settings, so a profile can move these drags to other buttons and keys.

use crate::*;
use eframe::egui;
use serde::{Deserialize, Serialize};

/// A mouse button, as a rule names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Button {
    Primary,
    Secondary,
    Middle,
}

/// What a drag does to a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Move {
    Orbit,
    Pan,
    Zoom,
}

/// The views a rule applies to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Views {
    #[default]
    Any,
    Perspective,
    Parallel,
}

/// One rule: while `button` is held, with Shift held when `shift` is set and Ctrl held when `ctrl`
/// is set, in the views `views` names, a drag makes `what`. Rules are tried in order and the first
/// that fits wins, so a rule for Shift comes before a rule for the same button without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub button: Button,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub views: Views,
    pub what: Move,
}

/// Which mouse buttons are held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pressed {
    pub primary: bool,
    pub secondary: bool,
    pub middle: bool,
}

impl Pressed {
    fn holds(self, button: Button) -> bool {
        match button {
            Button::Primary => self.primary,
            Button::Secondary => self.secondary,
            Button::Middle => self.middle,
        }
    }
}

/// Curva's own profile: the drags Curva made before profiles, in the order they are tried.
pub fn curva_rules() -> Vec<Rule> {
    let rule = |button: Button, shift: bool, ctrl: bool, views: Views, what: Move| Rule {
        button,
        shift,
        ctrl,
        views,
        what,
    };
    vec![
        rule(Button::Secondary, false, true, Views::Any, Move::Zoom),
        rule(Button::Middle, false, false, Views::Any, Move::Pan),
        rule(Button::Secondary, true, false, Views::Any, Move::Pan),
        rule(Button::Secondary, false, false, Views::Parallel, Move::Pan),
        rule(
            Button::Secondary,
            false,
            false,
            Views::Perspective,
            Move::Orbit,
        ),
    ]
}

/// The move a drag makes: the first rule that fits, or `None` when no rule does.
pub fn move_for(
    rules: &[Rule],
    pressed: Pressed,
    shift: bool,
    ctrl: bool,
    parallel: bool,
) -> Option<Move> {
    rules
        .iter()
        .find(|rule| {
            pressed.holds(rule.button)
                && (!rule.shift || shift)
                && (!rule.ctrl || ctrl)
                && match rule.views {
                    Views::Any => true,
                    Views::Perspective => !parallel,
                    Views::Parallel => parallel,
                }
        })
        .map(|rule| rule.what)
}

/// Whether a viewport's camera may change: not while the saved view it shows is locked, so an
/// orbit, pan or zoom leaves a locked view as it is (spec `layouts-and-views-panels.md` §2.2).
pub(crate) fn pane_camera_may_change(locked: bool) -> bool {
    !locked
}

impl Curva {
    /// Whether the saved view a viewport shows is locked.
    pub(crate) fn pane_view_locked(&self, pane: usize) -> bool {
        self.panes[pane]
            .saved_view
            .and_then(|id| self.doc.view_by_id(id))
            .is_some_and(|view| view.locked)
    }

    /// Says on the command line why a locked view did not move: once for each gesture, as
    /// `say_locked_once` does for a detail.
    pub(crate) fn say_view_locked_once(&mut self, ui: &egui::Ui, pane: usize, moved: bool) {
        let key = ui.scope_id().with(("locked view said", pane));
        if !moved {
            ui.data_mut(|data| data.remove::<bool>(key));
            return;
        }
        if ui.data(|data| data.get_temp::<bool>(key)).unwrap_or(false) {
            return;
        }
        ui.data_mut(|data| data.insert_temp(key, true));
        let line = self.text.render(&Message::new("error.view_locked"));
        self.processor.note(line);
    }

    /// Moves the view by the drag rules in Settings. Curva's own rules, by default: Ctrl +
    /// right-drag zooms about where the drag began (dragging up comes closer), a middle drag or
    /// Shift + right-drag pans (a right drag too in a parallel view), and a right drag orbits. The
    /// wheel zooms towards the mouse.
    pub(crate) fn navigate(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) {
        // Not `drag_delta`: egui holds that back for the first 6 points to tell a click from a
        // drag, and only the left button clicks here. The view must move from the first pixel.
        let (delta, shift, ctrl, pressed, press) = ui.input(|input| {
            (
                input.pointer.delta(),
                input.modifiers.shift,
                input.modifiers.command,
                Pressed {
                    primary: input.pointer.primary_down(),
                    secondary: input.pointer.secondary_down(),
                    middle: input.pointer.middle_down(),
                },
                input.pointer.press_origin(),
            )
        });
        let (dx, dy) = (f64::from(delta.x), f64::from(delta.y));
        if response.is_pointer_button_down_on() {
            self.active = pane;
            let plane = self.panes[pane].plane;
            let origin = response.rect.min;
            let about = press.and_then(|at| {
                let offset = at - origin;
                let screen = [f64::from(offset.x), f64::from(offset.y)];
                self.panes[pane].camera.plane_point(screen, size, &plane)
            });
            let parallel = self.panes[pane].camera.is_parallel();
            let movement = move_for(&self.settings.navigation, pressed, shift, ctrl, parallel);
            let locked = self.pane_view_locked(pane);
            self.say_view_locked_once(ui, pane, locked && delta != egui::Vec2::ZERO);
            let movement = movement.filter(|_| pane_camera_may_change(locked));
            let camera = &mut self.panes[pane].camera;
            match movement {
                Some(Move::Zoom) => {
                    if let Some(about) = about {
                        camera.zoom_about((dy * ZOOM_DRAG_SPEED).exp(), about);
                    } else {
                        camera.zoom((dy * ZOOM_DRAG_SPEED).exp());
                    }
                }
                Some(Move::Pan) => camera.pan(dx, dy, size[1]),
                Some(Move::Orbit) => camera.orbit(dx, dy),
                None => {}
            }
        }
        self.scroll_navigate(ui, pane, response, size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locked_view_does_not_change_its_camera_and_an_unlocked_one_does() {
        assert!(pane_camera_may_change(false));
        assert!(!pane_camera_may_change(true));
    }

    /// The drags as the code fixed them before there were profiles (#489): the reference that
    /// Curva's rules must match. Primary is not among them, as navigation never used it.
    fn fixed(middle: bool, right: bool, shift: bool, ctrl: bool, parallel: bool) -> Option<Move> {
        if right && ctrl {
            Some(Move::Zoom)
        } else if middle || (right && (shift || parallel)) {
            Some(Move::Pan)
        } else if right {
            Some(Move::Orbit)
        } else {
            None
        }
    }

    #[test]
    fn curvas_rules_move_a_view_as_the_fixed_code_did() {
        // Every combination of the three buttons and the keys, in both kinds of view.
        for bits in 0..64_u8 {
            let flag = |bit: u8| bits & (1 << bit) != 0;
            let (primary, secondary, middle) = (flag(0), flag(1), flag(2));
            let (shift, ctrl, parallel) = (flag(3), flag(4), flag(5));
            let pressed = Pressed {
                primary,
                secondary,
                middle,
            };
            assert_eq!(
                move_for(&curva_rules(), pressed, shift, ctrl, parallel),
                fixed(middle, secondary, shift, ctrl, parallel),
                "primary {primary}, secondary {secondary}, middle {middle}, \
                 shift {shift}, ctrl {ctrl}, parallel {parallel}"
            );
        }
    }

    #[test]
    fn a_profile_can_put_the_orbit_on_the_middle_button() {
        // A profile that puts the orbit on the middle button: Shift with it orbits, alone it pans.
        let revit = [
            Rule {
                button: Button::Middle,
                shift: true,
                ctrl: false,
                views: Views::Any,
                what: Move::Orbit,
            },
            Rule {
                button: Button::Middle,
                shift: false,
                ctrl: false,
                views: Views::Any,
                what: Move::Pan,
            },
        ];
        let middle = Pressed {
            middle: true,
            ..Pressed::default()
        };
        assert_eq!(
            move_for(&revit, middle, true, false, false),
            Some(Move::Orbit)
        );
        assert_eq!(
            move_for(&revit, middle, false, false, false),
            Some(Move::Pan)
        );
        assert_eq!(move_for(&[], middle, false, false, false), None);
    }

    #[test]
    fn settings_written_before_profiles_keep_curvas_rules() {
        let settings: crate::theme::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.navigation, curva_rules());
    }

    #[test]
    fn rules_survive_saving_and_loading() {
        let rules = curva_rules();
        let text = serde_json::to_string(&rules).unwrap();
        assert_eq!(serde_json::from_str::<Vec<Rule>>(&text).unwrap(), rules);
    }
}
