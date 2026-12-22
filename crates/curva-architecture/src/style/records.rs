//! The records a document keeps styles in: [`Styles::to_records`] and [`Styles::from_records`],
//! and the stored name of each kind.

use super::*;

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
            Kind::CurtainWall => "curtain_wall",
            Kind::Railing => "railing",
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
            "curtain_wall" => Kind::CurtainWall,
            "railing" => Kind::Railing,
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
                    values: style.values.clone(),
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
                style.values = record.values.clone();
            }
        }
        Ok(styles)
    }
}
