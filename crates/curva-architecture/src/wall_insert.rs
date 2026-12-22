//! The model of the wall insert dialog, with no drawing: the wall style picked, and the value of
//! each setting. The dialog draws it. The values stay in the dialog while the file is open, so the
//! next wall starts with the last values used, as VisualARQ's do.

use crate::settings::{Setting, setting_list};
use crate::style::{Kind, Styles};
use crate::wall_style_picker::{pick, style_names};
use crate::walls::WALL_TYPE;
use serde_json::Value;
use std::collections::BTreeMap;

/// Why a change to the insert dialog was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsertError {
    /// There is no wall style with this name.
    NoSuchStyle(String),
    /// The wall has no setting with this name.
    NoSuchSetting(String),
}

/// The wall insert dialog's state.
#[derive(Clone, Debug, PartialEq)]
pub struct WallInsert {
    style: Option<String>,
    settings: Vec<Setting>,
    values: BTreeMap<String, Value>,
}

impl WallInsert {
    /// Starts the dialog with the first wall style, if there is one, and every setting at its
    /// default.
    #[must_use]
    pub fn new(styles: &Styles) -> Self {
        let settings = setting_list(WALL_TYPE);
        let values = settings
            .iter()
            .map(|s| (s.name.clone(), s.default.clone()))
            .collect();
        let style = style_names(styles).into_iter().next();
        Self {
            style,
            settings,
            values,
        }
    }

    /// The wall style picked, by name, or `None` when there is no wall style at all.
    #[must_use]
    pub fn style(&self) -> Option<&str> {
        self.style.as_deref()
    }

    /// Picks the wall style with this name. A name that is not a wall style is refused.
    ///
    /// # Errors
    /// [`InsertError::NoSuchStyle`] when no wall style has this name.
    pub fn set_style(&mut self, styles: &Styles, name: &str) -> Result<(), InsertError> {
        if pick(styles, name).is_none() {
            return Err(InsertError::NoSuchStyle(name.to_owned()));
        }
        self.style = Some(name.to_owned());
        Ok(())
    }

    /// The wall styles the picker offers.
    #[must_use]
    pub fn style_names(&self, styles: &Styles) -> Vec<String> {
        style_names(styles)
    }

    /// Every setting of the wall, in OPO's order.
    #[must_use]
    pub fn settings(&self) -> &[Setting] {
        &self.settings
    }

    /// The value of a setting now.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&Value> {
        self.values.get(name)
    }

    /// Sets a setting's value.
    ///
    /// # Errors
    /// [`InsertError::NoSuchSetting`] when the wall has no setting with this name.
    pub fn set_value(&mut self, name: &str, value: Value) -> Result<(), InsertError> {
        match self.values.get_mut(name) {
            Some(slot) => {
                *slot = value;
                Ok(())
            }
            None => Err(InsertError::NoSuchSetting(name.to_owned())),
        }
    }

    /// The settings grouped as OPO groups them, in the order each group first appears.
    #[must_use]
    pub fn groups(&self) -> Vec<(String, Vec<&Setting>)> {
        let mut groups: Vec<(String, Vec<&Setting>)> = Vec::new();
        for setting in &self.settings {
            match groups.iter_mut().find(|(g, _)| *g == setting.group) {
                Some((_, members)) => members.push(setting),
                None => groups.push((setting.group.clone(), vec![setting])),
            }
        }
        groups
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Content, Size};
    use crate::wall_types::WallLayer;

    fn styles() -> Styles {
        let mut styles = Styles::new();
        let layer = WallLayer {
            thickness: 0.2,
            function: "structure".to_owned(),
            core: true,
        };
        styles
            .create(Kind::Wall, "Basic", Content::Layers(vec![layer.clone()]))
            .expect("a wall style");
        styles
            .create(Kind::Wall, "Thin", Content::Layers(vec![layer]))
            .expect("a second wall style");
        styles
            .create(
                Kind::Column,
                "300 x 300",
                Content::Sizes(vec![Size {
                    name: "300 x 300".to_owned(),
                    width: 300.0,
                    height: 300.0,
                }]),
            )
            .expect("a column style");
        styles
    }

    #[test]
    fn it_starts_with_the_first_wall_style_and_every_default() {
        let dialog = WallInsert::new(&styles());
        assert!(dialog.style().is_some_and(|s| s == "Basic" || s == "Thin"));
        for s in dialog.settings() {
            assert_eq!(dialog.value(&s.name), Some(&s.default), "{}", s.name);
        }
    }

    #[test]
    fn a_style_is_picked_by_name_and_a_column_style_is_refused() {
        let styles = styles();
        let mut dialog = WallInsert::new(&styles);
        assert_eq!(dialog.set_style(&styles, "Thin"), Ok(()));
        assert_eq!(dialog.style(), Some("Thin"));
        assert_eq!(
            dialog.set_style(&styles, "300 x 300"),
            Err(InsertError::NoSuchStyle("300 x 300".to_owned()))
        );
        assert_eq!(dialog.style(), Some("Thin"), "a refused pick changes nothing");
    }

    #[test]
    fn a_value_set_stays_for_the_next_wall_and_an_unknown_setting_is_refused() {
        let styles = styles();
        let mut dialog = WallInsert::new(&styles);
        let name = dialog.settings()[0].name.clone();
        assert_eq!(dialog.set_value(&name, Value::from(1234.0)), Ok(()));
        assert_eq!(dialog.value(&name), Some(&Value::from(1234.0)));
        assert_eq!(
            dialog.set_value("no such setting", Value::from(1.0)),
            Err(InsertError::NoSuchSetting("no such setting".to_owned()))
        );
    }

    #[test]
    fn the_groups_hold_every_setting_once_in_order() {
        let dialog = WallInsert::new(&styles());
        let grouped: usize = dialog.groups().iter().map(|(_, m)| m.len()).sum();
        assert_eq!(grouped, dialog.settings().len());
        let groups = dialog.groups();
        let mut seen = std::collections::HashSet::new();
        assert!(groups.iter().all(|(g, _)| seen.insert(g.as_str())), "{groups:?}");
    }

    #[test]
    fn with_no_wall_style_there_is_no_style_to_pick() {
        assert_eq!(WallInsert::new(&Styles::new()).style(), None);
    }
}