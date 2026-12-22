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

impl Kind {
    /// The name this kind has in a stored style.
    #[must_use]
    pub fn stored_name(self) -> &'static str {
        match self {
            Kind::Wall => "wall",
            Kind::Slab => "slab",
            Kind::Roof => "roof",
            Kind::Column => "column",
            Kind::Beam => "beam",
            Kind::Opening => "opening",
            Kind::Door => "door",
            Kind::Window => "window",
        }
    }

    /// The kind a stored name stands for, or `None` for a name this version does not know.
    #[must_use]
    pub fn from_stored_name(name: &str) -> Option<Self> {
        Some(match name {
            "wall" => Kind::Wall,
            "slab" => Kind::Slab,
            "roof" => Kind::Roof,
            "column" => Kind::Column,
            "beam" => Kind::Beam,
            "opening" => Kind::Opening,
            "door" => Kind::Door,
            "window" => Kind::Window,
            _ => return None,
        })
    }
}

impl Styles {
    /// Caution: this builds new records for the rules' styles only. Do not write its output over the
    /// document's styles, which may hold kinds or fields this version does not know; use
    /// `Document::edit_object_style` and `Document::add_object_style` for a change to one style.
    ///
    /// The styles as the document stores them, every kind in the order they were made. Layers keep
    /// their ids, and each style keeps the id its next layer gets.
    #[must_use]
    pub fn to_records(&self) -> Vec<curva_document::ObjectStyle> {
        self.styles
            .iter()
            .map(|style| {
                let (sizes, layers) = match &style.content {
                    Content::Sizes(sizes) => (
                        sizes
                            .iter()
                            .map(|s| curva_document::ObjectSize {
                                name: s.name.clone(),
                                width: s.width,
                                height: s.height,
                            })
                            .collect(),
                        Vec::new(),
                    ),
                    Content::Layers(layers) => (
                        Vec::new(),
                        layers
                            .iter()
                            .map(|l| curva_document::ObjectLayer {
                                id: l.id,
                                thickness: l.layer.thickness,
                                function: l.layer.function.clone(),
                                core: l.layer.core,
                                material: l.material.clone(),
                            })
                            .collect(),
                    ),
                };
                curva_document::ObjectStyle {
                    kind: style.kind.stored_name().to_owned(),
                    name: style.name.clone(),
                    sizes,
                    layers,
                    next_layer_id: style.next_layer_id,
                    extra: Default::default(),
                }
            })
            .collect()
    }

    /// The styles a document stores, read back.
    ///
    /// Caution: this refuses a kind it does not know, and it does not keep fields it does not know.
    /// A caller that reads a file must keep the document's own records beside these rules. Never
    /// replace the document's styles with the output of [`Styles::to_records`]: change one style
    /// with `Document::edit_object_style` or add one with `Document::add_object_style`, so records
    /// from a newer version survive the save.
    ///
    /// # Errors
    ///
    /// When a stored style names a kind this version does not know, its layer ids are not unique,
    /// or its content does not match its kind.
    pub fn from_records(records: &[curva_document::ObjectStyle]) -> Result<Self, Error> {
        let mut styles = Self::new();
        for record in records {
            let kind = Kind::from_stored_name(&record.kind)
                .ok_or_else(|| Error::UnknownKind(record.kind.clone()))?;
            let content = if kind.holds_layers() {
                // A file saved before layers had ids gives them in layer order, so every machine
                // reads the same ids. Files with ids keep them.
                let without_ids = record.layers.iter().all(|l| l.id == 0);
                Content::Layers(
                    record
                        .layers
                        .iter()
                        .enumerate()
                        .map(|(i, stored)| StyleLayer {
                            id: if without_ids { i as u32 + 1 } else { stored.id },
                            layer: WallLayer {
                                thickness: stored.thickness,
                                function: stored.function.clone(),
                                core: stored.core,
                            },
                            material: stored.material.clone(),
                        })
                        .collect(),
                )
            } else {
                Content::Sizes(
                    record
                        .sizes
                        .iter()
                        .map(|s| Size {
                            name: s.name.clone(),
                            width: s.width,
                            height: s.height,
                        })
                        .collect(),
                )
            };
            styles.create(kind, &record.name, content)?;
            if let Some(style) = styles.styles.last_mut() {
                style.next_layer_id = style.next_layer_id.max(record.next_layer_id);
            }
        }
        Ok(styles)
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

/// The kind a column or beam's style is for, from its OPO type; `None` for any other object.
fn member_kind(opo_type: &str) -> Option<&'static str> {
    match opo_type {
        crate::members::COLUMN_TYPE => Some("column"),
        crate::members::BEAM_TYPE => Some("beam"),
        _ => None,
    }
}

/// The styles that the copied shapes take, so a paste into any document can bring them. Shapes that
/// take no style bring none.
#[must_use]
pub fn copied_styles(
    doc: &curva_document::Document,
    shapes: &[(curva_document::Shape, Option<u64>)],
) -> Vec<curva_document::ObjectStyle> {
    let mut styles: Vec<curva_document::ObjectStyle> = Vec::new();
    for (shape, _) in shapes {
        let curva_document::Shape::Opo(object) = shape else {
            continue;
        };
        let (Some(kind), Some(member)) = (member_kind(&object.opo_type), object.style.as_ref())
        else {
            continue;
        };
        let already = styles
            .iter()
            .any(|s| s.kind == kind && s.name == member.name);
        if already {
            continue;
        }
        if let Some(record) = doc
            .object_styles()
            .iter()
            .find(|s| s.kind == kind && s.name == member.name)
        {
            styles.push(record.clone());
        }
    }
    styles
}

/// The style a pasted column or beam takes in `doc`. Its style is brought into `doc` (under a new
/// name when the name is taken by other values, see `Document::bring_object_style`), and it keeps
/// its named size. When the copied styles do not hold its style, it takes none: its own numbers
/// stay, as an object on `Other` does.
pub fn paste_style(
    doc: &mut curva_document::Document,
    source: &[curva_document::ObjectStyle],
    object: &curva_document::opo::OpoObject,
) -> Option<curva_document::opo::StyleRef> {
    let member = object.style.as_ref()?;
    let kind = member_kind(&object.opo_type)?;
    let record = source
        .iter()
        .find(|s| s.kind == kind && s.name == member.name)?;
    let name = doc.bring_object_style(record);
    Some(curva_document::opo::StyleRef {
        name,
        size: member.size.clone(),
    })
}

/// Brings every column and beam that takes a named size of style `style` up to the style's numbers.
///
/// The caller records the change once, so one undo takes them all back. A member whose named size
/// the style no longer has turns to `Other`, with the numbers it had. A member on `Other` from the
/// start keeps its own numbers. Returns how many members were changed.
pub fn refresh_members(doc: &mut curva_document::Document, style: &str) -> usize {
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut changed = 0;
    for id in ids {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        let kind = match object.opo_type.as_str() {
            crate::members::COLUMN_TYPE => "column",
            crate::members::BEAM_TYPE => "beam",
            _ => continue,
        };
        let Some(member) = object.style.clone() else {
            continue;
        };
        let Some(size_name) = member.size.clone() else {
            continue;
        };
        if member.name != style {
            continue;
        }
        let size = doc
            .object_styles()
            .iter()
            .find(|s| s.kind == kind && s.name == style)
            .and_then(|s| s.sizes.iter().find(|z| z.name == size_name))
            .cloned();
        doc.edit_opo(id, |object| match size {
            Some(size) => {
                object.values.insert(
                    "width".into(),
                    serde_json::json!(size.width / crate::convert::MM),
                );
                object.values.insert(
                    "depth".into(),
                    serde_json::json!(size.height / crate::convert::MM),
                );
            }
            None => {
                object.style = Some(curva_document::opo::StyleRef {
                    name: member.name.clone(),
                    size: None,
                });
            }
        });
        changed += 1;
    }
    changed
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

    fn wall_with(layers: Vec<WallLayer>) -> Styles {
        let mut styles = Styles::new();
        styles
            .create(Kind::Wall, "Wall", Content::numbered_layers(layers))
            .expect("created");
        styles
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

    fn ids_of(styles: &Styles, kind: Kind, name: &str) -> Vec<u32> {
        styles
            .layers(kind, name)
            .expect("layers")
            .iter()
            .map(|l| l.id)
            .collect()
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
        let mut styles = wall_with(vec![layer(0.2, true)]);
        assert_eq!(
            styles.add_size(Kind::Wall, "Wall", size("A", 1.0, 1.0)),
            Err(Error::HoldsLayers("Wall".into()))
        );
        assert_eq!(styles.layers_thickness(Kind::Wall, "Wall"), Some(0.2));
    }

    #[test]
    fn a_column_style_holds_sizes_and_not_layers() {
        let mut styles = column_styles();
        assert_eq!(
            styles.add_layer(Kind::Column, "Concrete", 0, layer(0.2, true)),
            Err(Error::HoldsSizes("Concrete".into()))
        );
        assert_eq!(
            styles.create(
                Kind::Column,
                "Layered",
                Content::numbered_layers(vec![layer(0.2, true)])
            ),
            Err(Error::HoldsSizes("Layered".into()))
        );
    }

    #[test]
    fn a_layer_style_changes_its_layers_for_every_user() {
        let mut styles = wall_with(vec![layer(0.2, true)]);
        styles
            .set_layer(Kind::Wall, "Wall", 1, layer(0.1, true))
            .expect("changed");
        styles
            .add_layer(Kind::Wall, "Wall", 1, layer(0.05, false))
            .expect("added");
        assert!(
            (styles.layers_thickness(Kind::Wall, "Wall").expect("layers") - 0.15).abs() < 1e-12
        );
    }

    #[test]
    fn layer_ids_stay_put_when_layers_are_reordered_inserted_and_renamed() {
        let mut styles = wall_with(vec![layer(0.1, true), layer(0.2, false)]);
        assert_eq!(ids_of(&styles, Kind::Wall, "Wall"), vec![1, 2]);

        // Insert at the inside: the new layer gets id 3, the others keep 1 and 2.
        let added = styles
            .add_layer(Kind::Wall, "Wall", 0, layer(0.02, false))
            .expect("added");
        assert_eq!(added, 3);
        assert_eq!(ids_of(&styles, Kind::Wall, "Wall"), vec![3, 1, 2]);

        // Move layer 1 to the outside: its id moves with it, and nothing is renumbered.
        styles.move_layer(Kind::Wall, "Wall", 1, 2).expect("moved");
        assert_eq!(ids_of(&styles, Kind::Wall, "Wall"), vec![3, 2, 1]);

        // Rename the style: the layer ids are the style's own, so they stay too.
        styles.rename(Kind::Wall, "Wall", "Brick").expect("renamed");
        assert_eq!(ids_of(&styles, Kind::Wall, "Brick"), vec![3, 2, 1]);

        // Change layer 2 by its id: the thickness changes, the id and its place do not.
        styles
            .set_layer(Kind::Wall, "Brick", 2, layer(0.25, false))
            .expect("changed");
        let changed = &styles.layers(Kind::Wall, "Brick").expect("layers")[1];
        assert_eq!((changed.id, changed.layer.thickness), (2, 0.25));
    }

    #[test]
    fn a_deleted_layer_id_is_never_given_to_a_later_layer() {
        let mut styles = wall_with(vec![layer(0.1, true), layer(0.2, false)]);
        styles.delete_layer(Kind::Wall, "Wall", 2).expect("deleted");
        let next = styles
            .add_layer(Kind::Wall, "Wall", 1, layer(0.2, false))
            .expect("added");
        assert_eq!(next, 3, "id 2 was deleted and is not reused");
    }

    #[test]
    fn the_last_layer_of_a_style_cannot_be_deleted() {
        let mut styles = wall_with(vec![layer(0.1, true)]);
        assert_eq!(
            styles.delete_layer(Kind::Wall, "Wall", 1),
            Err(Error::LastLayer)
        );
        assert_eq!(
            styles.delete_layer(Kind::Wall, "Wall", 9),
            Err(Error::NoSuchLayer(9))
        );
    }

    #[test]
    fn layer_ids_must_be_unique_and_above_zero() {
        let mut styles = Styles::new();
        let twice = Content::Layers(vec![
            StyleLayer {
                id: 1,
                layer: layer(0.1, true),
                material: None,
            },
            StyleLayer {
                id: 1,
                layer: layer(0.2, false),
                material: None,
            },
        ]);
        assert_eq!(
            styles.create(Kind::Wall, "Twice", twice),
            Err(Error::BadLayerIds("Twice".into()))
        );
        let zero = Content::Layers(vec![StyleLayer {
            id: 0,
            layer: layer(0.1, true),
            material: None,
        }]);
        assert_eq!(
            styles.create(Kind::Wall, "Zero", zero),
            Err(Error::BadLayerIds("Zero".into()))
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
            styles.create(
                Kind::Roof,
                "Zero",
                Content::numbered_layers(vec![layer(0.0, true)])
            ),
            Err(Error::NotPositive)
        );
    }

    #[test]
    fn scaling_the_styles_scales_layer_thicknesses_too() {
        let mut styles = wall_with(vec![layer(0.2, true)]);
        styles.rescale(2.0, true);
        assert!((styles.layers_thickness(Kind::Wall, "Wall").expect("layers") - 0.4).abs() < 1e-12);
    }

    #[test]
    fn the_common_rules_hold_for_a_layer_style_too() {
        let mut styles = wall_with(vec![layer(0.2, true)]);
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

    #[test]
    fn importing_a_style_with_a_taken_name_and_other_layers_keeps_both() {
        let mut here = wall_with(vec![layer(0.2, true)]);
        let incoming = wall_with(vec![layer(0.3, true)]);
        let renamed = here.import(&incoming);
        assert_eq!(
            renamed,
            vec![Renamed {
                kind: Kind::Wall,
                from: "Wall".into(),
                to: "Wall (2)".into(),
            }]
        );
        assert_eq!(here.layers_thickness(Kind::Wall, "Wall"), Some(0.2));
        assert_eq!(here.layers_thickness(Kind::Wall, "Wall (2)"), Some(0.3));
    }

    #[test]
    fn importing_the_same_style_again_uses_the_one_already_here() {
        let mut here = wall_with(vec![layer(0.2, true)]);
        let incoming = wall_with(vec![layer(0.2, true)]);
        assert!(here.import(&incoming).is_empty());
        assert_eq!(here.of_kind(Kind::Wall).count(), 1);
    }

    fn column_record(name: &str, size: &str, width: f64) -> curva_document::ObjectStyle {
        curva_document::ObjectStyle {
            kind: "column".into(),
            name: name.into(),
            sizes: vec![curva_document::ObjectSize {
                name: size.into(),
                width,
                height: width,
            }],
            layers: vec![],
            next_layer_id: 0,
            extra: Default::default(),
        }
    }

    fn column_on(doc: &mut curva_document::Document, style: &str, size: Option<&str>) -> u64 {
        let mut object = curva_document::opo::OpoObject::new(crate::members::COLUMN_TYPE);
        object.values.insert("width".into(), serde_json::json!(0.3));
        object.style = Some(curva_document::opo::StyleRef {
            name: style.into(),
            size: size.map(str::to_owned),
        });
        doc.add_opo(object)
    }

    #[test]
    fn editing_a_style_changes_every_member_on_a_named_size_in_one_undo_step() {
        let mut doc = curva_document::Document::default();
        assert!(doc.add_object_style(column_record("Concrete", "Small", 300.0)));
        let on_size = column_on(&mut doc, "Concrete", Some("Small"));
        let other = column_on(&mut doc, "Concrete", None);

        let before = doc.state().clone();
        doc.edit_object_style("column", "Concrete", |s| s.sizes[0].width = 500.0);
        assert_eq!(refresh_members(&mut doc, "Concrete"), 1);
        doc.record_change(before);

        let on_width = |doc: &curva_document::Document| {
            doc.opo_object(on_size).expect("there").values["width"].as_f64()
        };
        assert_eq!(on_width(&doc), Some(0.5));
        assert_eq!(
            doc.opo_object(other).expect("there").values["width"].as_f64(),
            Some(0.3),
            "a member on Other keeps its own numbers"
        );

        assert!(doc.undo());
        assert_eq!(on_width(&doc), Some(0.3), "one undo takes the change back");
    }

    #[test]
    fn a_member_whose_named_size_is_gone_turns_to_other_with_its_numbers() {
        let mut doc = curva_document::Document::default();
        assert!(doc.add_object_style(column_record("Concrete", "Small", 300.0)));
        let id = column_on(&mut doc, "Concrete", Some("Small"));
        doc.edit_object_style("column", "Concrete", |s| s.sizes.clear());
        assert_eq!(refresh_members(&mut doc, "Concrete"), 1);
        let object = doc.opo_object(id).expect("there");
        assert_eq!(object.values["width"].as_f64(), Some(0.3));
        assert_eq!(object.style.as_ref().expect("linked").size, None);
    }

    #[test]
    fn a_layer_keeps_its_material_through_the_document_records() {
        let mut styles = Styles::new();
        styles
            .create(
                Kind::Wall,
                "Brick",
                Content::Layers(vec![
                    StyleLayer {
                        id: 1,
                        layer: layer(0.1, false),
                        material: Some("brick".into()),
                    },
                    StyleLayer {
                        id: 2,
                        layer: layer(0.2, true),
                        material: None,
                    },
                ]),
            )
            .expect("created");
        let records = styles.to_records();
        assert_eq!(records[0].layers[0].material.as_deref(), Some("brick"));
        assert_eq!(records[0].layers[1].material, None);
        assert_eq!(Styles::from_records(&records).expect("reads back"), styles);
    }

    #[test]
    fn styles_round_trip_through_the_document_records() {
        let mut styles = column_styles();
        styles
            .add_size(Kind::Column, "Concrete", size("400 x 400", 400.0, 400.0))
            .expect("added");
        styles
            .create(
                Kind::Wall,
                "Wall",
                Content::numbered_layers(vec![layer(0.2, true)]),
            )
            .expect("created");
        styles
            .add_layer(Kind::Wall, "Wall", 1, layer(0.02, false))
            .expect("added");
        styles.delete_layer(Kind::Wall, "Wall", 1).expect("deleted");
        let records = styles.to_records();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].kind, "column");
        assert!(records[0].layers.is_empty());
        assert_eq!(records[1].kind, "wall");
        assert!(records[1].sizes.is_empty());
        assert_eq!(records[1].next_layer_id, 3, "id 1 is gone, 2 was given");
        assert_eq!(Styles::from_records(&records).expect("reads back"), styles);

        // A layer added after a reopen gets the next id, not one from before.
        let mut reopened = Styles::from_records(&records).expect("reads back");
        let next = reopened
            .add_layer(Kind::Wall, "Wall", 1, layer(0.1, false))
            .expect("added");
        assert_eq!(next, 3);

        let unknown = curva_document::ObjectStyle {
            kind: "staircase".into(),
            name: "Stairs".into(),
            sizes: vec![curva_document::ObjectSize {
                name: "a".into(),
                width: 1.0,
                height: 1.0,
            }],
            layers: vec![],
            next_layer_id: 0,
            extra: Default::default(),
        };
        assert_eq!(
            Styles::from_records(&[unknown]),
            Err(Error::UnknownKind("staircase".into()))
        );

        for kind in [
            Kind::Wall,
            Kind::Slab,
            Kind::Roof,
            Kind::Column,
            Kind::Beam,
            Kind::Opening,
            Kind::Door,
            Kind::Window,
        ] {
            assert_eq!(Kind::from_stored_name(kind.stored_name()), Some(kind));
        }
    }
}
