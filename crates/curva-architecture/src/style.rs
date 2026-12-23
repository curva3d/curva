//! Shared styles (spec `docs/specs/columns-and-beams.md`, the styles step): a named style for one
//! kind of object, changed once for every object that uses it. Behaviour follows VisualARQ 3.2 as
//! the test notes in `docs/commands/visualarq-tests/` record it (`behaviour/29-door-and-opening-styles.md`,
//! `parity/08-common.md`).
//!
//! What a style holds depends on its kind:
//! - Sizes, for columns, beams, openings, doors and windows: a list of named sizes.
//! - Layers, for walls, slabs and roofs: the build-up, from the inside outwards. The layer itself is
//!   `wall_types::WallLayer`, shared with the wall types. Each layer in a style also has an id
//!   ([`StyleLayer::id`]) that stays the same when layers are reordered, inserted or renamed. An
//!   object that sets its own thickness for a layer refers to that id, never to its position.
//!
//! The rules common to every kind, all checked by the tests below:
//! - Names are unique within a kind of object, and a style can be deleted only when no object uses it.
//! - A style can be duplicated and renamed.
//! - Units: scaling the model scales a style's numbers (sizes and layer thicknesses) only when asked.
//! - Bringing in another file's styles ([`Styles::import`]): the same name with the same values is
//!   used as it is; the same name with other values is kept too, under a new name `Name (2)`.
//!
//! The rules for sizes, all checked by the tests below:
//! - A style has a list of named sizes. A size can be added, renamed, changed and deleted, but the
//!   last one cannot be deleted.
//! - An object takes one of the style's sizes by name, or `Other`, with numbers of its own.
//! - An object keeps the numbers it had. When its named size is deleted or the style is gone, it
//!   turns to `Other` with those same numbers, without a question.
//!
//! The rules for layers, all checked by the tests below:
//! - A layer id is given once, when the layer is added, and is never given to another layer of the
//!   same style, even after the layer is deleted.
//! - A style keeps at least one layer.
//!
//! This module holds the rules and the conversion to and from the document's records
//! ([`Styles::to_records`], [`Styles::from_records`]). Commands and the Insert dialog come later.

use crate::wall_types::{WallLayer, total_thickness};
use std::collections::BTreeMap;
use std::fmt;

mod members;
mod records;
pub use members::{change_style, copied_styles, paste_style, refresh_members, rename_style};
#[cfg(test)]
mod values_tests;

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

/// One layer of a style's build-up, with the id it keeps while it is in the style.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleLayer {
    /// The id within the style. Given once and never reused in that style.
    pub id: u32,
    /// The layer itself: thickness, function and whether it is the core.
    pub layer: WallLayer,
    /// The material, such as `concrete` or `brick`, or `None` when the layer has none yet. Kept
    /// here, not on `WallLayer`, which the wall types share and which has no material.
    pub material: Option<String>,
}

/// What a style holds. It matches its kind: sizes for the size kinds, layers for the layer kinds.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    /// Named sizes, in the order the list shows them. Never empty.
    Sizes(Vec<Size>),
    /// The build-up, from the inside outwards, with ids. Never empty.
    Layers(Vec<StyleLayer>),
}

impl Content {
    /// Layers from the inside outwards, with the ids 1, 2, 3 in that order.
    #[must_use]
    pub fn numbered_layers(layers: Vec<WallLayer>) -> Self {
        Content::Layers(
            layers
                .into_iter()
                .enumerate()
                .map(|(i, layer)| StyleLayer {
                    id: i as u32 + 1,
                    layer,
                    material: None,
                })
                .collect(),
        )
    }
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
    /// The id the next layer added to this style gets. It only goes up, so ids are not reused.
    next_layer_id: u32,
    /// Values the style holds besides its sizes and layers, keyed as the object's own inputs
    /// (metres and degrees). Only an object of the same kind takes them, and only the ones it
    /// asks for: the object's own values (its height, side, mount) are never taken from a style.
    pub values: BTreeMap<String, serde_json::Value>,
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
    /// The style has no layer with this id.
    NoSuchLayer(u32),
    /// The last layer of a style cannot be deleted.
    LastLayer,
    /// A size's numbers, or a layer's thickness, must be above zero.
    NotPositive,
    /// The style is for a kind that holds layers, so it has no sizes.
    HoldsLayers(String),
    /// The style is for a kind that holds sizes, so it has no layers.
    HoldsSizes(String),
    /// A style holding sizes or layers needs at least one of them.
    Empty,
    /// The layer ids of a style are not unique, or one of them is zero.
    BadLayerIds(String),
    /// A stored style names a kind this version does not know.
    UnknownKind(String),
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
            Error::NoSuchLayer(id) => write!(f, "there is no layer with id {id}"),
            Error::LastLayer => write!(f, "a style keeps at least one layer"),
            Error::NotPositive => write!(f, "a size or a layer must be larger than zero"),
            Error::HoldsLayers(name) => write!(f, "{name} holds layers, not sizes"),
            Error::HoldsSizes(name) => write!(f, "{name} holds sizes, not layers"),
            Error::Empty => write!(f, "a style needs at least one size or layer"),
            Error::BadLayerIds(name) => write!(f, "the layer ids of {name} are not unique"),
            Error::UnknownKind(kind) => write!(f, "this version does not know the kind {kind}"),
        }
    }
}

impl std::error::Error for Error {}

/// A style brought in under a new name, because its name was taken by other values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renamed {
    /// The kind of the style.
    pub kind: Kind,
    /// The name it had in the file it came from.
    pub from: String,
    /// The name it has now.
    pub to: String,
}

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
    /// sizes for the size kinds, layers for the layer kinds. Layer ids are kept as given, and must
    /// be unique and above zero; [`Content::numbered_layers`] gives them.
    ///
    /// # Errors
    ///
    /// When the name is taken for this kind, the content is for the other kind of style, the
    /// content is empty, a number is not above zero, or the layer ids are not unique.
    pub fn create(&mut self, kind: Kind, name: &str, content: Content) -> Result<(), Error> {
        if self.get(kind, name).is_some() {
            return Err(Error::NameTaken(name.to_owned()));
        }
        check_content(kind, name, &content)?;
        let next_layer_id = match &content {
            Content::Layers(layers) => layers.iter().map(|l| l.id).max().unwrap_or(0) + 1,
            Content::Sizes(_) => 0,
        };
        self.styles.push(Style {
            kind,
            name: name.to_owned(),
            content,
            next_layer_id,
            values: BTreeMap::new(),
        });
        Ok(())
    }

    /// Makes a copy of style `from` named `to`, with the same content and the same layer ids.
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

    /// Renames a style. Objects that use it refer to it by the name the caller updates with the
    /// same change.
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

    /// Sets the values a style holds besides its sizes and layers, replacing any it held. An empty
    /// map leaves none, and a file then leaves the field out.
    ///
    /// # Errors
    ///
    /// When no style of `kind` has `name`.
    pub fn set_values(
        &mut self,
        kind: Kind,
        name: &str,
        values: BTreeMap<String, serde_json::Value>,
    ) -> Result<(), Error> {
        let at = self.index(kind, name)?;
        self.styles[at].values = values;
        Ok(())
    }

    /// The sizes of style `name`, or `None` when it does not exist or holds layers.
    #[must_use]
    pub fn sizes(&self, kind: Kind, name: &str) -> Option<&[Size]> {
        match &self.get(kind, name)?.content {
            Content::Sizes(sizes) => Some(sizes),
            Content::Layers(_) => None,
        }
    }

    /// The sizes of style `name`, mutable. Refused for a style that holds layers.
    fn sizes_mut(&mut self, kind: Kind, name: &str) -> Result<&mut Vec<Size>, Error> {
        let at = self.index(kind, name)?;
        match &mut self.styles[at].content {
            Content::Sizes(sizes) => Ok(sizes),
            Content::Layers(_) => Err(Error::HoldsLayers(name.to_owned())),
        }
    }

    /// The layers of style `name`, and its next id. Refused for a style that holds sizes.
    fn layers_mut(
        &mut self,
        kind: Kind,
        name: &str,
    ) -> Result<(&mut Vec<StyleLayer>, &mut u32), Error> {
        let at = self.index(kind, name)?;
        let style = &mut self.styles[at];
        match &mut style.content {
            Content::Layers(layers) => Ok((layers, &mut style.next_layer_id)),
            Content::Sizes(_) => Err(Error::HoldsSizes(name.to_owned())),
        }
    }

    /// The layers of style `name`, from the inside outwards, with their ids. `None` when the style
    /// is not there or holds sizes.
    #[must_use]
    pub fn layers(&self, kind: Kind, name: &str) -> Option<&[StyleLayer]> {
        match &self.get(kind, name)?.content {
            Content::Layers(layers) => Some(layers),
            Content::Sizes(_) => None,
        }
    }

    /// Adds a layer to style `name` at position `at` (counted from the inside, and clamped to the
    /// end). The layer gets a new id, which no layer of the style has had before.
    ///
    /// # Errors
    ///
    /// When the style does not exist or holds sizes, or the thickness is not above zero.
    pub fn add_layer(
        &mut self,
        kind: Kind,
        name: &str,
        at: usize,
        layer: WallLayer,
    ) -> Result<u32, Error> {
        check_layer(&layer)?;
        let (layers, next) = self.layers_mut(kind, name)?;
        let id = *next;
        *next += 1;
        let at = at.min(layers.len());
        layers.insert(
            at,
            StyleLayer {
                id,
                layer,
                material: None,
            },
        );
        Ok(id)
    }

    /// Changes the layer with `id` in style `name`. Every wall, slab or roof that uses the style
    /// follows, and the layer keeps its id and its place.
    ///
    /// # Errors
    ///
    /// When the style or the layer does not exist, it holds sizes, or the thickness is not above zero.
    pub fn set_layer(
        &mut self,
        kind: Kind,
        name: &str,
        id: u32,
        layer: WallLayer,
    ) -> Result<(), Error> {
        check_layer(&layer)?;
        let (layers, _) = self.layers_mut(kind, name)?;
        let at = position_of(layers, id)?;
        layers[at].layer = layer;
        Ok(())
    }

    /// Sets or clears the material of the layer with `id` in style `name`. The id does not change.
    ///
    /// # Errors
    ///
    /// When the style or the layer does not exist, or it holds sizes.
    pub fn set_material(
        &mut self,
        kind: Kind,
        name: &str,
        id: u32,
        material: Option<String>,
    ) -> Result<(), Error> {
        let (layers, _) = self.layers_mut(kind, name)?;
        let at = position_of(layers, id)?;
        layers[at].material = material;
        Ok(())
    }

    /// Moves the layer with `id` in style `name` to position `to` (from the inside, clamped).
    /// Its id does not change.
    ///
    /// # Errors
    ///
    /// When the style or the layer does not exist, or it holds sizes.
    pub fn move_layer(&mut self, kind: Kind, name: &str, id: u32, to: usize) -> Result<(), Error> {
        let (layers, _) = self.layers_mut(kind, name)?;
        let at = position_of(layers, id)?;
        let moved = layers.remove(at);
        let to = to.min(layers.len());
        layers.insert(to, moved);
        Ok(())
    }

    /// Deletes the layer with `id` from style `name`. Its id is not given to a later layer.
    ///
    /// # Errors
    ///
    /// When the style or the layer does not exist, it holds sizes, or it is the last layer.
    pub fn delete_layer(&mut self, kind: Kind, name: &str, id: u32) -> Result<(), Error> {
        let (layers, _) = self.layers_mut(kind, name)?;
        let at = position_of(layers, id)?;
        if layers.len() == 1 {
            return Err(Error::LastLayer);
        }
        layers.remove(at);
        Ok(())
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
        let layers = self.layers(kind, name)?;
        let plain: Vec<WallLayer> = layers.iter().map(|l| l.layer.clone()).collect();
        Some(total_thickness(&plain))
    }

    /// Brings in the styles of another set, such as those of a file being inserted or pasted.
    ///
    /// A style with the same name and the same values as one already here is used as it is. A
    /// style with the same name and other values is kept too, under the first free name of
    /// `Name (2)`, `Name (3)`, and so on. Returns the styles brought in under a new name.
    pub fn import(&mut self, incoming: &Styles) -> Vec<Renamed> {
        let mut renamed = Vec::new();
        for style in &incoming.styles {
            let same_here = self
                .get(style.kind, &style.name)
                .is_some_and(|existing| same_values(&existing.content, &style.content));
            if same_here {
                continue;
            }
            let to = self.free_name(style.kind, &style.name);
            if to != style.name {
                renamed.push(Renamed {
                    kind: style.kind,
                    from: style.name.clone(),
                    to: to.clone(),
                });
            }
            self.styles.push(Style {
                name: to,
                ..style.clone()
            });
        }
        renamed
    }

    /// `name` if no style of `kind` has it, else the first of `name (2)`, `name (3)`, … that is free.
    fn free_name(&self, kind: Kind, name: &str) -> String {
        if self.get(kind, name).is_none() {
            return name.to_owned();
        }
        let mut n = 2;
        loop {
            let candidate = format!("{name} ({n})");
            if self.get(kind, &candidate).is_none() {
                return candidate;
            }
            n += 1;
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
                        layer.layer.thickness *= factor;
                    }
                }
            }
        }
    }
}

/// True when two contents hold the same sizes, or the same layers in the same order. Ids are not
/// compared: the same build-up from another file is the same style.
fn same_values(a: &Content, b: &Content) -> bool {
    match (a, b) {
        (Content::Sizes(x), Content::Sizes(y)) => x == y,
        (Content::Layers(x), Content::Layers(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p.layer == q.layer)
        }
        _ => false,
    }
}

fn position_of(layers: &[StyleLayer], id: u32) -> Result<usize, Error> {
    layers
        .iter()
        .position(|l| l.id == id)
        .ok_or(Error::NoSuchLayer(id))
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

fn check_layer(layer: &WallLayer) -> Result<(), Error> {
    if layer.thickness > 0.0 {
        Ok(())
    } else {
        Err(Error::NotPositive)
    }
}

fn check_layers(name: &str, layers: &[StyleLayer]) -> Result<(), Error> {
    if layers.is_empty() {
        return Err(Error::Empty);
    }
    let mut ids: Vec<u32> = layers.iter().map(|l| l.id).collect();
    ids.sort_unstable();
    if ids.first() == Some(&0) || ids.windows(2).any(|w| w[0] == w[1]) {
        return Err(Error::BadLayerIds(name.to_owned()));
    }
    layers.iter().try_for_each(|l| check_layer(&l.layer))
}

/// Checks that `content` is the kind of content `kind` holds, and that it is valid.
fn check_content(kind: Kind, name: &str, content: &Content) -> Result<(), Error> {
    match (kind.holds_layers(), content) {
        (true, Content::Layers(layers)) => check_layers(name, layers),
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
#[path = "style_tests.rs"]
mod tests;
