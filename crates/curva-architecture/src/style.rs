//! Shared styles (spec `docs/specs/columns-and-beams.md`, the styles step): a named style for one
//! kind of object holds the sizes its objects can take, and changing a style changes every object
//! that uses it. Behaviour follows VisualARQ 3.2 as the test notes in `docs/commands/visualarq-tests/`
//! record it (`behaviour/29-door-and-opening-styles.md`, `parity/08-common.md`).
//!
//! The rules, all checked by the tests below:
//! - A style has a list of named sizes. A size can be added, renamed, changed and deleted, but the
//!   last one cannot be deleted.
//! - An object takes one of the style's sizes by name, or `Other`, with numbers of its own.
//! - An object keeps the numbers it had. When its named size is deleted or the style is gone, it
//!   turns to `Other` with those same numbers, without a question.
//! - A style can be deleted only when no object uses it.
//! - Names are unique within a kind of object.
//!
//! This module holds the rules only. Storage in the `.curva` document, the commands and the Insert
//! dialog come in the following commits of the styles PR.

use std::fmt;

/// The kinds of object a style can belong to. Each kind has its own styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A wall.
    Wall,
    /// An opening (a hole with an optional frame).
    Opening,
    /// A slab.
    Slab,
    /// A column.
    Column,
    /// A beam.
    Beam,
}

/// A named size in millimetres: a column's width and depth, a door's width and height.
#[derive(Clone, Debug, PartialEq)]
pub struct Size {
    /// The name shown in the size list, such as `300 x 300`.
    pub name: String,
    /// The first number, in millimetres.
    pub width: f64,
    /// The second number, in millimetres.
    pub height: f64,
}

/// The size an object takes: a named size of its style, or `Other`, with numbers of its own.
///
/// The numbers are always kept on the object. A named size reads its numbers from the style while
/// the style has it; once it does not, the object is `Other` with the numbers it had.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// The style this object uses, by name. Empty for an object with no style.
    pub style: String,
    /// The name of the style's size this object takes, or `None` for `Other`.
    pub named: Option<String>,
    /// The numbers the object has, in millimetres.
    pub width: f64,
    /// The second number the object has, in millimetres.
    pub height: f64,
}

/// One style: its kind, name, sizes and the values its objects share (OPO parameters, as wall
/// types keep them).
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// Which kind of object it is for.
    pub kind: Kind,
    /// The name, unique within its kind.
    pub name: String,
    /// The named sizes, in the order the list shows them. Never empty.
    pub sizes: Vec<Size>,
}

/// Why a style change was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A style of this kind already has this name.
    NameTaken(String),
    /// No style of this kind has this name.
    NoSuchStyle(String),
    /// The style still has objects using it, so it cannot be deleted.
    InUse(String),
    /// The style has no size of this name.
    NoSuchSize(String),
    /// A size of this name is already in the style.
    SizeNameTaken(String),
    /// The last size of a style cannot be deleted.
    LastSize,
    /// A size's numbers must be above zero.
    NotPositive,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NameTaken(name) => write!(f, "a style named {name} already exists"),
            Error::NoSuchStyle(name) => write!(f, "there is no style named {name}"),
            Error::InUse(name) => write!(f, "{name} is used by objects and cannot be deleted"),
            Error::NoSuchSize(name) => write!(f, "there is no size named {name}"),
            Error::SizeNameTaken(name) => write!(f, "a size named {name} already exists"),
            Error::LastSize => write!(f, "a style keeps at least one size"),
            Error::NotPositive => write!(f, "a size must be larger than zero"),
        }
    }
}

impl std::error::Error for Error {}

/// Every style of a document, across the kinds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Styles {
    styles: Vec<Style>,
}

impl Styles {
    /// An empty set of styles.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The styles of `kind`, in the order they were made.
    pub fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &Style> {
        self.styles.iter().filter(move |s| s.kind == kind)
    }

    /// The style of `kind` with `name`, if there is one.
    #[must_use]
    pub fn get(&self, kind: Kind, name: &str) -> Option<&Style> {
        self.styles.iter().find(|s| s.kind == kind && s.name == name)
    }

    fn index(&self, kind: Kind, name: &str) -> Result<usize, Error> {
        self.styles
            .iter()
            .position(|s| s.kind == kind && s.name == name)
            .ok_or_else(|| Error::NoSuchStyle(name.to_owned()))
    }

    /// Makes a style of `kind` named `name`, with one size of its own: `first`.
    ///
    /// # Errors
    ///
    /// When the name is taken for this kind, or the size's numbers are not above zero.
    pub fn create(&mut self, kind: Kind, name: &str, first: Size) -> Result<(), Error> {
        if self.get(kind, name).is_some() {
            return Err(Error::NameTaken(name.to_owned()));
        }
        check_size(&first)?;
        self.styles.push(Style {
            kind,
            name: name.to_owned(),
            sizes: vec![first],
        });
        Ok(())
    }

    /// Makes a copy of style `from` named `to`, with the same sizes.
    ///
    /// # Errors
    ///
    /// When `from` does not exist or `to` is taken for its kind.
    pub fn duplicate(&mut self, kind: Kind, from: &str, to: &str) -> Result<(), Error> {
        let copy = self.styles[self.index(kind, from)?].clone();
        if self.get(kind, to).is_some() {
            return Err(Error::NameTaken(to.to_owned()));
        }
        self.styles.push(Style {
            name: to.to_owned(),
            ..copy
        });
        Ok(())
    }

    /// Renames a style. Objects that use it follow, since they keep the style's name only as a
    /// reference the caller updates with the same name.
    ///
    /// # Errors
    ///
    /// When `from` does not exist or `to` is taken for its kind.
    pub fn rename(&mut self, kind: Kind, from: &str, to: &str) -> Result<(), Error> {
        let at = self.index(kind, from)?;
        if from != to && self.get(kind, to).is_some() {
            return Err(Error::NameTaken(to.to_owned()));
        }
        self.styles[at].name = to.to_owned();
        Ok(())
    }

    /// Deletes a style that no object uses. `users` is the number of objects that use it.
    ///
    /// # Errors
    ///
    /// When the style does not exist, or `users` is not zero.
    pub fn delete(&mut self, kind: Kind, name: &str, users: usize) -> Result<(), Error> {
        let at = self.index(kind, name)?;
        if users > 0 {
            return Err(Error::InUse(name.to_owned()));
        }
        self.styles.remove(at);
        Ok(())
    }

    /// Adds a size to style `name`.
    ///
    /// # Errors
    ///
    /// When the style does not exist, the size name is taken in it, or the numbers are not above
    /// zero.
    pub fn add_size(&mut self, kind: Kind, name: &str, size: Size) -> Result<(), Error> {
        let at = self.index(kind, name)?;
        check_size(&size)?;
        if self.styles[at].sizes.iter().any(|s| s.name == size.name) {
            return Err(Error::SizeNameTaken(size.name));
        }
        self.styles[at].sizes.push(size);
        Ok(())
    }

    /// Renames a size in style `name`. Objects that take it follow, as they reference it by name.
    ///
    /// # Errors
    ///
    /// When the style or the size does not exist, or `to` is taken in the style.
    pub fn rename_size(&mut self, kind: Kind, name: &str, from: &str, to: &str) -> Result<(), Error> {
        let at = self.index(kind, name)?;
        let sizes = &mut self.styles[at].sizes;
        if from != to && sizes.iter().any(|s| s.name == to) {
            return Err(Error::SizeNameTaken(to.to_owned()));
        }
        let size = sizes
            .iter_mut()
            .find(|s| s.name == from)
            .ok_or_else(|| Error::NoSuchSize(from.to_owned()))?;
        size.name = to.to_owned();
        Ok(())
    }

    /// Changes a size's numbers in style `name`. Every object that takes it changes with it.
    ///
    /// # Errors
    ///
    /// When the style or the size does not exist, or the numbers are not above zero.
    pub fn set_size_numbers(
        &mut self,
        kind: Kind,
        name: &str,
        size_name: &str,
        width: f64,
        height: f64,
    ) -> Result<(), Error> {
        check_numbers(width, height)?;
        let at = self.index(kind, name)?;
        let size = self.styles[at]
            .sizes
            .iter_mut()
            .find(|s| s.name == size_name)
            .ok_or_else(|| Error::NoSuchSize(size_name.to_owned()))?;
        size.width = width;
        size.height = height;
        Ok(())
    }

    /// Deletes a size from style `name`. The last size of a style cannot go. Objects that took it
    /// turn to `Other` with the numbers they had (see [`Styles::resolve`]).
    ///
    /// # Errors
    ///
    /// When the style or the size does not exist, or it is the last size.
    pub fn delete_size(&mut self, kind: Kind, name: &str, size_name: &str) -> Result<(), Error> {
        let at = self.index(kind, name)?;
        let sizes = &mut self.styles[at].sizes;
        if sizes.len() == 1 {
            return Err(Error::LastSize);
        }
        let before = sizes.len();
        sizes.retain(|s| s.name != size_name);
        if sizes.len() == before {
            return Err(Error::NoSuchSize(size_name.to_owned()));
        }
        Ok(())
    }

    /// The numbers an object with `choice` has now. A named size reads the style's numbers while
    /// the style still has that size; otherwise the object keeps the numbers it had.
    #[must_use]
    pub fn resolve(&self, kind: Kind, choice: &Choice) -> (f64, f64) {
        let Some(size_name) = &choice.named else {
            return (choice.width, choice.height);
        };
        self.get(kind, &choice.style)
            .and_then(|style| style.sizes.iter().find(|s| &s.name == size_name))
            .map_or((choice.width, choice.height), |s| (s.width, s.height))
    }

    /// Multiplies every size of every style by `factor`, for a change of unit when the styles are
    /// scaled with it. With `scale_styles` false the numbers stay as they are, as VisualARQ does
    /// when asked not to scale them.
    pub fn rescale(&mut self, factor: f64, scale_styles: bool) {
        if !scale_styles {
            return;
        }
        for style in &mut self.styles {
            for size in &mut style.sizes {
                size.width *= factor;
                size.height *= factor;
            }
        }
    }
}

fn check_numbers(width: f64, height: f64) -> Result<(), Error> {
    if width > 0.0 && height > 0.0 {
        Ok(())
    } else {
        Err(Error::NotPositive)
    }
}

fn check_size(size: &Size) -> Result<(), Error> {
    check_numbers(size.width, size.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(name: &str, width: f64, height: f64) -> Size {
        Size {
            name: name.to_owned(),
            width,
            height,
        }
    }

    fn column_styles() -> Styles {
        let mut styles = Styles::new();
        styles
            .create(Kind::Column, "Concrete", size("300 x 300", 300.0, 300.0))
            .expect("created");
        styles
    }

    #[test]
    fn a_style_starts_with_its_first_size() {
        let styles = column_styles();
        let style = styles.get(Kind::Column, "Concrete").expect("there");
        assert_eq!(style.sizes, vec![size("300 x 300", 300.0, 300.0)]);
    }

    #[test]
    fn a_style_can_have_several_sizes() {
        let mut styles = column_styles();
        styles
            .add_size(Kind::Column, "Concrete", size("400 x 400", 400.0, 400.0))
            .expect("added");
        let names: Vec<_> = styles
            .get(Kind::Column, "Concrete")
            .expect("there")
            .sizes
            .iter()
            .map(|s| s.name.clone())
            .collect();
        assert_eq!(names, vec!["300 x 300", "400 x 400"]);
    }

    #[test]
    fn a_size_name_is_unique_within_its_style() {
        let mut styles = column_styles();
        assert_eq!(
            styles.add_size(Kind::Column, "Concrete", size("300 x 300", 350.0, 350.0)),
            Err(Error::SizeNameTaken("300 x 300".into()))
        );
    }

    #[test]
    fn a_style_name_is_unique_within_its_kind_but_not_across_kinds() {
        let mut styles = column_styles();
        assert_eq!(
            styles.create(Kind::Column, "Concrete", size("A", 1.0, 1.0)),
            Err(Error::NameTaken("Concrete".into()))
        );
        assert!(styles.create(Kind::Beam, "Concrete", size("B", 1.0, 1.0)).is_ok());
    }

    #[test]
    fn the_last_size_of_a_style_cannot_be_deleted() {
        let mut styles = column_styles();
        assert_eq!(
            styles.delete_size(Kind::Column, "Concrete", "300 x 300"),
            Err(Error::LastSize)
        );
    }

    #[test]
    fn a_size_can_be_renamed_and_its_numbers_changed() {
        let mut styles = column_styles();
        styles
            .rename_size(Kind::Column, "Concrete", "300 x 300", "Small")
            .expect("renamed");
        styles
            .set_size_numbers(Kind::Column, "Concrete", "Small", 320.0, 320.0)
            .expect("changed");
        let only = &styles.get(Kind::Column, "Concrete").expect("there").sizes[0];
        assert_eq!((only.name.as_str(), only.width, only.height), ("Small", 320.0, 320.0));
    }

    #[test]
    fn an_object_on_a_named_size_follows_the_style() {
        let mut styles = column_styles();
        styles
            .set_size_numbers(Kind::Column, "Concrete", "300 x 300", 350.0, 350.0)
            .expect("changed");
        let choice = Choice {
            style: "Concrete".into(),
            named: Some("300 x 300".into()),
            width: 300.0,
            height: 300.0,
        };
        assert_eq!(styles.resolve(Kind::Column, &choice), (350.0, 350.0));
    }

    #[test]
    fn deleting_a_size_turns_its_objects_to_other_with_the_same_numbers() {
        let mut styles = column_styles();
        styles
            .add_size(Kind::Column, "Concrete", size("400 x 400", 400.0, 400.0))
            .expect("added");
        styles
            .delete_size(Kind::Column, "Concrete", "400 x 400")
            .expect("deleted");
        let choice = Choice {
            style: "Concrete".into(),
            named: Some("400 x 400".into()),
            width: 400.0,
            height: 400.0,
        };
        assert_eq!(styles.resolve(Kind::Column, &choice), (400.0, 400.0));
    }

    #[test]
    fn an_other_size_keeps_its_own_numbers() {
        let styles = column_styles();
        let choice = Choice {
            style: "Concrete".into(),
            named: None,
            width: 510.0,
            height: 260.0,
        };
        assert_eq!(styles.resolve(Kind::Column, &choice), (510.0, 260.0));
    }

    #[test]
    fn a_style_in_use_cannot_be_deleted_and_an_unused_one_can() {
        let mut styles = column_styles();
        assert_eq!(
            styles.delete(Kind::Column, "Concrete", 2),
            Err(Error::InUse("Concrete".into()))
        );
        styles.delete(Kind::Column, "Concrete", 0).expect("deleted");
        assert!(styles.get(Kind::Column, "Concrete").is_none());
    }

    #[test]
    fn a_style_can_be_duplicated_and_renamed() {
        let mut styles = column_styles();
        styles
            .duplicate(Kind::Column, "Concrete", "Concrete copy")
            .expect("duplicated");
        styles
            .rename(Kind::Column, "Concrete copy", "Steel")
            .expect("renamed");
        assert!(styles.get(Kind::Column, "Steel").is_some());
        assert!(styles.get(Kind::Column, "Concrete").is_some());
    }

    #[test]
    fn a_rename_to_a_taken_name_is_refused() {
        let mut styles = column_styles();
        styles
            .duplicate(Kind::Column, "Concrete", "Steel")
            .expect("duplicated");
        assert_eq!(
            styles.rename(Kind::Column, "Steel", "Concrete"),
            Err(Error::NameTaken("Concrete".into()))
        );
    }

    #[test]
    fn scaling_the_styles_scales_every_size_and_keeping_them_leaves_them() {
        let mut styles = column_styles();
        styles.rescale(1000.0, false);
        assert_eq!(styles.get(Kind::Column, "Concrete").expect("there").sizes[0].width, 300.0);
        styles.rescale(1000.0, true);
        assert_eq!(
            styles.get(Kind::Column, "Concrete").expect("there").sizes[0].width,
            300_000.0
        );
    }

    #[test]
    fn a_size_must_be_larger_than_zero() {
        let mut styles = Styles::new();
        assert_eq!(
            styles.create(Kind::Wall, "Bad", size("0", 0.0, 100.0)),
            Err(Error::NotPositive)
        );
    }
}
