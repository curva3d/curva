//! The typed dimensions shared by the objects that show one on screen: a click on a dimension's
//! number opens a field in its place; Enter applies the typed value and Escape leaves the dimension
//! as it was. Each object says what its dimensions are and how a typed value changes it; this
//! module only does the field, its keys and the reading of the number.

use crate::*;

/// What the field did this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Typing {
    /// Still being typed in.
    Pending,
    /// Escape: the dimension stays as it was.
    Cancel,
    /// Enter: the typed value is to be applied.
    Apply,
}

/// The number typed in, if it is a finite positive length; otherwise `None`, and nothing changes.
pub(crate) fn typed_value(text: &str) -> Option<f64> {
    let value = text.trim().parse::<f64>().ok()?;
    (value.is_finite() && value > 0.0).then_some(value)
}

impl crate::Curva {
    /// Says on the command line that a typed length was refused, so the field does not close
    /// with nothing changed and no word why.
    pub(crate) fn refuse_typed_length(&mut self) {
        let line = self.text.render(&Message::new("error.typed_length"));
        self.processor.note(line);
    }
}

/// The field a typed value is entered in, over `field` on screen. `key` names it, so two open
/// fields never share one; Enter asks for the value to be applied and Escape for it to be dropped.
pub(crate) fn typing_field(
    ui: &egui::Ui,
    key: egui::Id,
    text: &mut String,
    field: egui::Rect,
) -> Typing {
    let response = egui::Area::new(key)
        .order(egui::Order::Foreground)
        .fixed_pos(field.min)
        .show(ui.ctx(), |ui| {
            ui.add(egui::TextEdit::singleline(text).desired_width(field.width()))
        })
        .inner;
    crate::ui_kit::keep_keys(&response);
    let (enter, escape) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if escape {
        Typing::Cancel
    } else if enter {
        Typing::Apply
    } else {
        Typing::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_value_is_a_finite_positive_number() {
        assert_eq!(typed_value(" 2400 "), Some(2400.0));
        assert_eq!(typed_value("0"), None);
        assert_eq!(typed_value("-3"), None);
        assert_eq!(typed_value("abc"), None);
        assert_eq!(typed_value("inf"), None);
    }
}
