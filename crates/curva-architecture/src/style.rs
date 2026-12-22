//! Shared styles (spec `docs/specs/columns-and-beams.md`, the styles step): a named style for one
//! kind of object, changed once for every object that uses it. Behaviour follows VisualARQ 3.2 as
//! the test notes in `docs/commands/visualarq-tests/` record it (`behaviour/29-door-and-opening-styles.md`,
//! `parity/08-common.md`).
//!
//! What a style holds depends on its kind:
//! - Sizes, for columns, beams, openings, doors and windows: a list of named sizes.
//! - Layers, for walls, slabs and roofs: the build-up, from the inside outwards. The layer type is
//!   `wall_types::WallLayer`, shared with the wall types, so layers are not defined twice.
//!
//! The rules common to every kind, all checked by the tests below:
//! - Names are unique within a kind of object, and a style can be deleted only when no object uses it.
//! - A style can be duplicated and renamed.
//! - Units: scaling the model scales a style's numbers (sizes and layer thicknesses) only when asked.
//!
//! The rules for sizes, all checked by the tests below:
//! - A style has a list of named sizes. A size can be added, renamed, changed and deleted, but the
//!   last one cannot be deleted.
//! - An object takes one of the style's sizes by name, or `Other`, with numbers of its own.
//! - An object keeps the numbers it had. When its named size is deleted or the style is gone, it
//!   turns to `Other` with those same numbers, without a question.
//!
//! This module holds the rules only. Storage in the `.curva` document, the commands and the Insert
//! dialog come in the following commits of the styles PR.

use crate::wall_types::{WallLayer, total_thickness};
use std::fmt;

/// The kinds of object a style can belong to. Each kind has its own styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A wall. Holds layers.
    Wall,
    /// A slab. Holds layers.
    Slab,
    /// A roof. Holds layers.
    Roof,
    /// A column. Holds sizes.
    Column,
    /// A beam. Holds sizes.
    Beam,
    /// An opening (a hole with an optional frame). Holds sizes.
    Opening,
    /// A door. Holds sizes.
    Door,
    /// A window. Holds sizes.
    Window,
}

impl Kind {
    /// True when a style of this kind holds layers, and false when it holds named sizes.
    #[must_use]
    pub fn holds_layers(self) -> bool {
        matches!(self, Kind::Wall | Kind::Slab | Kind::Roof)
    }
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

/// What a style holds. It matches its kind: sizes for the size kinds, layers for the layer kinds.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    /// Named sizes, in the order the list shows them. Never empty.
    Sizes(Vec<Size>),
    /// The build-up, from the inside outwards. Never empty.
    Layers(Vec<WallLayer>),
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

/// One style: its kind, name and what it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// Which kind of object it is for.
    pub kind: Kind,
    /// The name, unique within its kind.
    pub name: String,
    /// The sizes or layers it holds, matching its kind.
    pub content: Content,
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
    /// A size's numbers, or a layer's thickness, must be above zero.
    NotPositive,
    /// The style is for a kind that holds layers, so it has no sizes.
    HoldsLayers(String),
    /// The style is for a kind that holds sizes, so it has no layers.
    HoldsSizes(String),
    /// A style holding sizes or layers needs at least one of them.
    Empty,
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
            Error::NotPositive => write!(f, "a size or a layer must be larger than zero"),
            Error::HoldsLayers(name) => write!(f, "{name} holds layers, not sizes"),
            Error::HoldsSizes(name) => write!(f, "{name} holds sizes, not layers"),
            Error::Empty => write!(f, "a style needs at least one size or layer"),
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
        self.styles
            .iter()
            .find(|s| s.kind == kind && s.name == name)
    }

    fn index(&self, kind: Kind, name: &str) -> Result<usize, Error> {
        self.styles
            .iter()
            .position(|s| s.kind == kind && s.name == name)
            .ok_or_else(|| Error::NoSuchStyle(name.to_owned()))
    }

    /// Makes a style of `kind` named `name`, holding `content`. The content must match the kind:
    /// sizes for the size kinds, layers for the layer kinds.
    ///
    /// # Errors
    ///
    /// When the name is taken for this kind, the content is for the other kind of style, the
    /// content is empty, or a number is not above zero.
    pub fn create(&mut self, kind: Kind, name: &str, content: Content) -> Result<(), Error> {
        if self.get(kind, name).is_some() {
            return Err(Error::NameTaken(name.to_owned()));
        }
        check_content(kind, name, &content)?;
        self.styles.push(Style {
            kind,
            name: name.to_owned(),
            content,
        });
        Ok(())
    }

    /// Makes a copy of style `from` named `to`, with the same content.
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

    /// Renames a style. Objects that use it keep the style's name as a reference the caller
    /// updates with the same name.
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

    /// Replaces the layers of style `name`. Every wall, slab or roof that uses it follows.
    ///
    /// # Errors
    ///
    /// When the style does not exist, it holds sizes, or the layers are empty or not positive.
    pub fn set_layers(
        &mut self,
        kind: Kind,
        name: &str,
        layers: Vec<WallLayer>,
    ) -> Result<(), Error> {
        let at = self.index(kind, name)?;
        if !kind.holds_layers() {
            return Err(Error::HoldsSizes(name.to_owned()));
        }
        check_layers(&layers)?;
        self.styles[at].content = Content::Layers(layers);
        Ok(())
    }

    /// The sizes of style `name`, mutable. Refused for a style that holds layers.
    fn sizes_mut(&mut self, kind: Kind, name: &str) -> Result<&mut Vec<Size>, Error> {
        let at = self.index(kind, name)?;
        match &mut self.styles[at].content {
            Content::Sizes(sizes) => Ok(sizes),
            Content::Layers(_) => Err(Error::HoldsLayers(name.to_owned())),
        }
    }

    /// Adds a size to style `name`.
    ///
    /// # Errors
    ///
    /// When the style does not exist or holds layers, the size name is taken in it, or the
    /// numbers are not above zero.
    pub fn add_size(&mut self, kind: Kind, name: &str, size: Size) -> Result<(), Error> {
        check_size(&size)?;
        let sizes = self.sizes_mut(kind, name)?;
        if sizes.iter().any(|s| s.name == size.name) {
            return Err(Error::SizeNameTaken(size.name));
        }
        sizes.push(size);
        Ok(())
    }

    /// Renames a size in style `name`. Objects that take it follow, as they reference it by name.
    ///
    /// # Errors
    ///
    /// When the style or the size does not exist, the style holds layers, or `to` is taken.
    pub fn rename_size(
        &mut self,
        kind: Kind,
        name: &str,
        from: &str,
        to: &str,
    ) -> Result<(), Error> {
        let sizes = self.sizes_mut(kind, name)?;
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
    /// When the style or the size does not exist, the style holds layers, or the numbers are not
    /// above zero.
    pub fn set_size_numbers(
        &mut self,
        kind: Kind,
        name: &str,
        size_name: &str,
        width: f64,
        height: f64,
    ) -> Result<(), Error> {
        check_numbers(width, height)?;
        let sizes = self.sizes_mut(kind, name)?;
        let size = sizes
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
    /// When the style or the size does not exist, the style holds layers, or it is the last size.
    pub fn delete_size(&mut self, kind: Kind, name: &str, size_name: &str) -> Result<(), Error> {
        let sizes = self.sizes_mut(kind, name)?;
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
        let found = self
            .get(kind, &choice.style)
            .and_then(|style| match &style.content {
                Content::Sizes(sizes) => sizes.iter().find(|s| &s.name == size_name),
                Content::Layers(_) => None,
            });
        found.map_or((choice.width, choice.height), |s| (s.width, s.height))
    }

    /// The total thickness of a layer style, in metres, or `None` when `name` is not a layer style.
    #[must_use]
    pub fn layers_thickness(&self, kind: Kind, name: &str) -> Option<f64> {
        match &self.get(kind, name)?.content {
            Content::Layers(layers) => Some(total_thickness(layers)),
            Content::Sizes(_) => None,
        }
    }

    /// Multiplies every number of every style by `factor`, for a change of unit when the styles
    /// are scaled with it: sizes, and layer thicknesses. With `scale_styles` false the numbers
    /// stay as they are, as VisualARQ does when asked not to scale them.
    pub fn rescale(&mut self, factor: f64, scale_styles: bool) {
        if !scale_styles {
            return;
        }
        for style in &mut self.styles {
            match &mut style.content {
                Content::Sizes(sizes) => {
                    for size in sizes {
                        size.width *= factor;
                        size.height *= factor;
                    }
                }
                Content::Layers(layers) => {
                    for layer in layers {
                        layer.thickness *= factor;
                    }
                }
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

fn check_layers(layers: &[WallLayer]) -> Result<(), Error> {
    if layers.is_empty() {
        return Err(Error::Empty);
    }
    if layers.iter().all(|l| l.thickness > 0.0) {
        Ok(())
    } else {
        Err(Error::NotPositive)
    }
}

/// Checks that `content` is the kind of content `kind` holds, and that it is valid.
fn check_content(kind: Kind, name: &str, content: &Content) -> Result<(), Error> {
    match (kind.holds_layers(), content) {
        (true, Content::Layers(layers)) => check_layers(layers),
        (true, Content::Sizes(_)) => Err(Error::HoldsLayers(name.to_owned())),
        (false, Content::Sizes(sizes)) => {
            if sizes.is_empty() {
                return Err(Error::Empty);
            }
            sizes.iter().try_for_each(check_size)
        }
        (false, Content::Layers(_)) => Err(Error::HoldsSizes(name.to_owned())),
    }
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

    fn sizes(first: Size) -> Content {
        Content::Sizes(vec![first])
    }

    fn layer(thickness: f64, core: bool) -> WallLayer {
        WallLayer {
            thickness,
            function: "structure".to_owned(),
            core,
        }
    }

    fn column_styles() -> Styles {
        let mut styles = Styles::new();
        styles
            .create(
                Kind::Column,
                "Concrete",
                sizes(size("300 x 300", 300.0, 300.0)),
            )
            .expect("created");
        styles
    }

    fn sizes_of(styles: &Styles, kind: Kind, name: &str) -> Vec<Size> {
        match &styles.get(kind, name).expect("there").content {
            Content::Sizes(sizes) => sizes.clone(),
            Content::Layers(_) => panic!("expected sizes"),
        }
    }

    #[test]
    fn a_style_starts_with_its_first_size() {
        let styles = column_styles();
        assert_eq!(
            sizes_of(&styles, Kind::Column, "Concrete"),
            vec![size("300 x 300", 300.0, 300.0)]
        );
    }

    #[test]
    fn a_style_can_have_several_sizes() {
        let mut styles = column_styles();
        styles
            .add_size(Kind::Column, "Concrete", size("400 x 400", 400.0, 400.0))
            .expect("added");
        let names: Vec<_> = sizes_of(&styles, Kind::Column, "Concrete")
            .into_iter()
            .map(|s| s.name)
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
            styles.create(Kind::Column, "Concrete", sizes(size("A", 1.0, 1.0))),
            Err(Error::NameTaken("Concrete".into()))
        );
        assert!(
            styles
                .create(Kind::Beam, "Concrete", sizes(size("B", 1.0, 1.0)))
                .is_ok()
        );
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
        let only = &sizes_of(&styles, Kind::Column, "Concrete")[0];
        assert_eq!(
            (only.name.as_str(), only.width, only.height),
            ("Small", 320.0, 320.0)
        );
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
        assert_eq!(sizes_of(&styles, Kind::Column, "Concrete")[0].width, 300.0);
        styles.rescale(1000.0, true);
        assert_eq!(
            sizes_of(&styles, Kind::Column, "Concrete")[0].width,
            300_000.0
        );
    }

    #[test]
    fn a_size_must_be_larger_than_zero() {
        let mut styles = Styles::new();
        assert_eq!(
            styles.create(Kind::Column, "Bad", sizes(size("0", 0.0, 100.0))),
            Err(Error::NotPositive)
        );
    }

    #[test]
    fn a_wall_style_holds_layers_and_not_sizes() {
        let mut styles = Styles::new();
        styles
            .create(
                Kind::Wall,
                "Concrete 200",
                Content::Layers(vec![layer(0.2, true)]),
            )
            .expect("created");
        assert_eq!(
            styles.add_size(Kind::Wall, "Concrete 200", size("A", 1.0, 1.0)),
            Err(Error::HoldsLayers("Concrete 200".into()))
        );
        assert_eq!(
            styles.layers_thickness(Kind::Wall, "Concrete 200"),
            Some(0.2)
        );
    }

    #[test]
    fn a_column_style_holds_sizes_and_not_layers() {
        let mut styles = column_styles();
        assert_eq!(
            styles.set_layers(Kind::Column, "Concrete", vec![layer(0.2, true)]),
            Err(Error::HoldsSizes("Concrete".into()))
        );
        assert_eq!(
            styles.create(
                Kind::Column,
                "Layered",
                Content::Layers(vec![layer(0.2, true)])
            ),
            Err(Error::HoldsSizes("Layered".into()))
        );
    }

    #[test]
    fn a_wall_layer_style_changes_its_layers_for_every_user() {
        let mut styles = Styles::new();
        styles
            .create(
                Kind::Slab,
                "Slab 200",
                Content::Layers(vec![layer(0.2, true)]),
            )
            .expect("created");
        styles
            .set_layers(
                Kind::Slab,
                "Slab 200",
                vec![layer(0.1, true), layer(0.05, false)],
            )
            .expect("changed");
        assert!(
            (styles
                .layers_thickness(Kind::Slab, "Slab 200")
                .expect("layers")
                - 0.15)
                .abs()
                < 1e-12
        );
    }

    #[test]
    fn a_layer_style_must_have_layers_and_positive_thicknesses() {
        let mut styles = Styles::new();
        assert_eq!(
            styles.create(Kind::Roof, "Empty", Content::Layers(vec![])),
            Err(Error::Empty)
        );
        assert_eq!(
            styles.create(Kind::Roof, "Zero", Content::Layers(vec![layer(0.0, true)])),
            Err(Error::NotPositive)
        );
    }

    #[test]
    fn scaling_the_styles_scales_layer_thicknesses_too() {
        let mut styles = Styles::new();
        styles
            .create(Kind::Wall, "Wall", Content::Layers(vec![layer(0.2, true)]))
            .expect("created");
        styles.rescale(2.0, true);
        assert!((styles.layers_thickness(Kind::Wall, "Wall").expect("layers") - 0.4).abs() < 1e-12);
    }

    #[test]
    fn the_common_rules_hold_for_a_layer_style_too() {
        let mut styles = Styles::new();
        styles
            .create(Kind::Wall, "Wall", Content::Layers(vec![layer(0.2, true)]))
            .expect("created");
        styles
            .duplicate(Kind::Wall, "Wall", "Wall copy")
            .expect("duplicated");
        assert_eq!(
            styles.delete(Kind::Wall, "Wall", 1),
            Err(Error::InUse("Wall".into()))
        );
        styles
            .rename(Kind::Wall, "Wall copy", "Brick")
            .expect("renamed");
        assert!(styles.get(Kind::Wall, "Brick").is_some());
    }
}
