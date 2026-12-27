//! `StyleFromObject`: makes a style from the selected object. The command takes the selected
//! objects, asks for a name (a free `Style N` by default, or the name typed last time), makes a style
//! of the first object's kind from that object's values, and links every selected object of that
//! kind whose own values are the same. The whole command is one undo step.
//!
//! The values are split as a style holds them: the size keys become the style's one named size, a
//! wall's or slab's `layers` become its layers, and the place keys (where the object stands) are not
//! copied. Everything else the object holds goes into the style's values as it is.

use crate::Message;
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Request, Step};
use curva_architecture::convert::MM;
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::library_versions::VERSION_KEY;
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::walls::WALL_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::opo::{OpoObject, StyleRef};
use curva_document::{Document, ObjectLayer, ObjectSize, ObjectStyle};
use std::collections::BTreeMap;

/// Where the typed name is remembered for the next run.
const NAME_KEY: &str = "stylefromobject.name";

/// The values an object keeps for where it stands. A style never holds them.
const PLACE_KEYS: [&str; 13] = [
    "length",
    "unconnected_height",
    "sill_height",
    "base_offset",
    "location_line",
    "flip",
    "mirror",
    "roll",
    "rotation",
    "to_level_above",
    "covered",
    "extension",
    "elevation",
];

/// The values an object keeps for the document's own bookkeeping, which are never copied.
const INTERNAL_KEYS: [&str; 2] = ["own_thicknesses", "load_bearing"];

/// One kind of object a style can be made from: its OPO type, the style kind's name, the two values
/// its size is kept in (width, then height or depth; `None` for a kind with no size), and whether
/// its style holds layers. A new kind is one line here.
struct StyleKind {
    opo_type: &'static str,
    kind: &'static str,
    sizes: Option<[&'static str; 2]>,
    layers: bool,
}

/// The kinds of object a style can be made from, read once from the curva-architecture table, so
/// a new kind is one line there.
fn kinds() -> &'static [StyleKind] {
    static TABLE: std::sync::OnceLock<Vec<StyleKind>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        curva_architecture::style::KINDS
            .iter()
            .map(|&(opo_type, kind, takes)| StyleKind {
                opo_type,
                kind,
                sizes: match takes {
                    curva_architecture::style::Takes::Size => Some(["width", "depth"]),
                    curva_architecture::style::Takes::Opening(keys) => Some([keys[0], keys[1]]),
                    curva_architecture::style::Takes::Layers => None,
                },
                layers: matches!(takes, curva_architecture::style::Takes::Layers),
            })
            .collect()
    })
}

/// The kind an OPO type makes a style of, from the table.
fn style_kind(opo_type: &str) -> Option<&'static StyleKind> {
    kinds().iter().find(|style| style.opo_type == opo_type)
}

/// The kind of the object `id`, when it is one a style can be made from.
fn kind_of(doc: &Document, id: u64) -> Option<&'static StyleKind> {
    doc.opo_object(id)
        .and_then(|object| style_kind(&object.opo_type))
}

/// Whether a style of `kind` named `name` is in the document.
fn taken(doc: &Document, kind: &str, name: &str) -> bool {
    doc.object_styles()
        .iter()
        .any(|style| style.kind == kind && style.name == name)
}

/// The default name: the name typed last time when it is free for `kind`, else the first free
/// `Style N`.
fn default_name(doc: &Document, kind: &str) -> String {
    if let Some(remembered) = doc.remembered_text(NAME_KEY)
        && !taken(doc, kind, remembered)
    {
        return remembered.to_owned();
    }
    (1..)
        .map(|n| format!("Style {n}"))
        .find(|name| !taken(doc, kind, name))
        .unwrap_or_default()
}

/// Whether a value of an object is kept as the style's own values.
fn is_style_value(style: &StyleKind, key: &str) -> bool {
    let size_key = style.sizes.is_some_and(|keys| keys.contains(&key));
    let layers_key = style.layers && key == "layers";
    let internal = key.starts_with(VERSION_KEY) || INTERNAL_KEYS.contains(&key);
    !PLACE_KEYS.contains(&key) && !size_key && !layers_key && !internal
}

/// The layers an object holds as a style's layers: ids 1, 2, ... from the inside outwards, with the
/// thickness in metres as the object has it.
fn layers_of(object: &OpoObject) -> Vec<ObjectLayer> {
    let Some(layers) = object.values.get("layers").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    layers
        .iter()
        .enumerate()
        .filter_map(|(index, layer)| {
            let layer = layer.as_object()?;
            Some(ObjectLayer {
                id: index as u32 + 1,
                thickness: layer.get("thickness")?.as_f64()?,
                function: layer
                    .get("function")
                    .and_then(|v| v.as_str())
                    .unwrap_or("structure")
                    .to_owned(),
                core: layer.get("core").and_then(|v| v.as_bool()).unwrap_or(false),
                material: layer
                    .get("material")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned),
            })
        })
        .collect()
}

/// The style an object gives when made a style called `name`: its kind, its size (the size keys,
/// in millimetres), its layers, and the values left over.
fn record_of(style: &StyleKind, name: &str, object: &OpoObject) -> ObjectStyle {
    let mut sizes = Vec::new();
    if let Some([first, second]) = style.sizes
        && let (Some(width), Some(height)) = (
            object.values.get(first).and_then(|v| v.as_f64()),
            object.values.get(second).and_then(|v| v.as_f64()),
        )
    {
        sizes.push(ObjectSize {
            name: name.to_owned(),
            width: width * MM,
            height: height * MM,
            values: BTreeMap::new(),
        });
    }
    let layers = if style.layers {
        layers_of(object)
    } else {
        Vec::new()
    };
    let mut values = BTreeMap::new();
    for (key, value) in &object.values {
        if is_style_value(style, key) {
            values.insert(key.clone(), value.clone());
        }
    }
    ObjectStyle {
        kind: style.kind.to_owned(),
        name: name.to_owned(),
        sizes,
        next_layer_id: layers.len() as u32 + 1,
        layers,
        extra: BTreeMap::new(),
        values,
    }
}

/// Whether two styles hold the same sizes, layers and values (names aside).
fn same_values(a: &ObjectStyle, b: &ObjectStyle) -> bool {
    a.sizes == b.sizes && a.layers == b.layers && a.values == b.values
}

/// The keys a style holds, which an object linked to it takes from it.
fn held_keys(record: &ObjectStyle) -> Vec<String> {
    let mut keys: Vec<String> = record.values.keys().cloned().collect();
    if !record.layers.is_empty() {
        keys.push("layers".to_owned());
    }
    keys
}

/// The command. Its work is one undo step, made by squashing every change it makes.
#[derive(Default)]
pub struct StyleFromObject {
    objects: Vec<u64>,
    style: Option<&'static StyleKind>,
}

impl StyleFromObject {
    /// Makes the style named `typed` (or the default when it is empty) and links the objects.
    fn make(&self, doc: &mut Document, typed: &str) -> Step {
        let Some(style) = self.style else {
            return unexpected();
        };
        let typed = typed.trim();
        let name = if typed.is_empty() {
            default_name(doc, style.kind)
        } else {
            typed.to_owned()
        };
        if taken(doc, style.kind, &name) {
            return Step::Failed(Message::with(
                "error.stylefromobject.taken",
                vec![name, style.kind.to_owned()],
            ));
        }
        // The first object of the kind gives the values; the others must match them to be linked.
        let Some(first) = self
            .objects
            .iter()
            .copied()
            .find(|id| kind_of(doc, *id).is_some_and(|k| k.opo_type == style.opo_type))
        else {
            return unexpected();
        };
        let Some(first_object) = doc.opo_object(first) else {
            return unexpected();
        };
        let record = record_of(style, &name, first_object);
        let mut linked = Vec::new();
        for id in &self.objects {
            if !kind_of(doc, *id).is_some_and(|k| k.opo_type == style.opo_type) {
                continue;
            }
            let matches = *id == first
                || doc
                    .opo_object(*id)
                    .is_some_and(|object| same_values(&record_of(style, &name, object), &record));
            if matches {
                linked.push(*id);
            }
        }
        let not_linked = self.objects.len() - linked.len();

        let mark = doc.undo_mark();
        let before = doc.state().clone();
        if !doc.add_object_style(record.clone()) {
            return Step::Failed(Message::with(
                "error.stylefromobject.taken",
                vec![name, style.kind.to_owned()],
            ));
        }
        let size = (!record.sizes.is_empty()).then(|| name.clone());
        let from_style = held_keys(&record);
        for id in &linked {
            let style_ref = StyleRef {
                name: name.clone(),
                size: size.clone(),
                from_style: from_style.clone(),
            };
            doc.edit_opo_by_style(*id, |object| object.style = Some(style_ref));
        }
        doc.squash_undo(mark, before);
        doc.remember_text(NAME_KEY, &name);

        let key = if linked.len() == 1 {
            "done.stylefromobject.one"
        } else {
            "done.stylefromobject.many"
        };
        Step::Done(Some(Message::with(
            key,
            vec![name, linked.len().to_string(), not_linked.to_string()],
        )))
    }
}

impl Command for StyleFromObject {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new(
                "prompt.stylefromobject.objects",
                Kind::Objects,
            )),
            Some(Answer::Objects(ids)) if self.style.is_none() => {
                let mut objects: Vec<u64> = Vec::new();
                for id in ids {
                    if !objects.contains(&id) {
                        objects.push(id);
                    }
                }
                let Some(style) = objects.iter().find_map(|id| kind_of(doc, *id)) else {
                    return Step::Failed(Message::new("error.stylefromobject.none"));
                };
                let name = default_name(doc, style.kind);
                self.objects = objects;
                self.style = Some(style);
                Step::Ask(Request {
                    prompt: Message::with("prompt.stylefromobject.name", vec![name]),
                    allow_empty: true,
                    ..Request::new("prompt.stylefromobject.name", Kind::Path)
                })
            }
            Some(Answer::Path(words)) => self.make(doc, &words),
            Some(Answer::Empty) => self.make(doc, ""),
            Some(_) => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, ObjectStyle};

    /// Selects `ids` and runs the command with the default for the objects, then `name`.
    fn style_from(doc: &mut Document, ids: &[u64], name: &str) {
        doc.select(ids);
        run(doc, &["stylefromobject", "", name]);
    }

    /// The style of `kind` named `name`.
    fn style_named<'a>(doc: &'a Document, kind: &str, name: &str) -> &'a ObjectStyle {
        doc.object_styles()
            .iter()
            .find(|style| style.kind == kind && style.name == name)
            .expect("the style is made")
    }

    fn ids(doc: &Document) -> Vec<u64> {
        doc.state().objects.iter().map(|o| o.id).collect()
    }

    #[test]
    fn a_column_in_millimetres_becomes_a_style_with_its_size_and_is_linked_to_it() {
        let mut doc = Document::default();
        run(&mut doc, &["column", "width", "300", "0,0"]);
        let column = ids(&doc)[0];
        style_from(&mut doc, &[column], "Standard");
        let style = style_named(&doc, "column", "Standard");
        assert_eq!(style.sizes.len(), 1);
        assert!(
            (style.sizes[0].width - 300.0).abs() < 1e-9,
            "{:?}",
            style.sizes
        );
        let member = doc
            .opo_object(column)
            .unwrap()
            .style
            .clone()
            .expect("linked");
        assert_eq!(member.name, "Standard");
        assert_eq!(member.size.as_deref(), Some("Standard"));
    }

    #[test]
    fn a_door_keeps_its_frame_width_in_the_style_and_is_linked_with_it() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        run(&mut doc, &["door", "width", "1200", "2000,300"]);
        let door = *ids(&doc).last().unwrap();
        doc.edit_opo(door, |object| {
            object.values.insert("frame_width".into(), 0.05.into());
        });
        style_from(&mut doc, &[door], "Frame");
        let style = style_named(&doc, "door", "Frame");
        assert_eq!(style.values["frame_width"], 0.05);
        assert!((style.sizes[0].width - 1200.0).abs() < 1e-9);
        let member = doc.opo_object(door).unwrap().style.clone().expect("linked");
        assert!(member.from_style.contains(&"frame_width".to_owned()));
    }

    #[test]
    fn a_wall_layer_in_metres_becomes_one_layer_of_the_style() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        let wall = ids(&doc)[0];
        let mut layers = doc.opo_object(wall).unwrap().values["layers"].clone();
        let list = layers.as_array_mut().expect("layers");
        list.truncate(1);
        list[0]["thickness"] = 0.2.into();
        doc.edit_opo(wall, |object| {
            object.values.insert("layers".into(), layers);
        });
        style_from(&mut doc, &[wall], "Wall A");
        let style = style_named(&doc, "wall", "Wall A");
        assert_eq!(style.layers.len(), 1);
        assert!((style.layers[0].thickness - 0.2).abs() < 1e-12);
        assert_eq!(style.layers[0].id, 1);
        assert_eq!(style.next_layer_id, 2);
    }

    #[test]
    fn a_wall_layer_typed_in_millimetres_is_stored_as_metres_and_the_style_keeps_metres() {
        // The wall stores its layers in metres: a layer typed as 200 mm is 0.2 stored, and the style
        // takes that stored value, not 200.
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        let wall = ids(&doc)[0];
        let mut layers = doc.opo_object(wall).unwrap().values["layers"].clone();
        let list = layers.as_array_mut().expect("layers");
        list.truncate(1);
        list[0]["thickness"] = 0.2.into();
        doc.edit_opo(wall, |object| {
            object.values.insert("layers".into(), layers);
        });
        style_from(&mut doc, &[wall], "Millimetres");
        let style = style_named(&doc, "wall", "Millimetres");
        assert!((style.layers[0].thickness - 0.2).abs() < 1e-12);
    }

    #[test]
    fn only_the_matching_column_is_linked_and_one_undo_takes_back_the_style_and_both_links() {
        let mut doc = Document::default();
        run(&mut doc, &["column", "width", "300", "0,0"]);
        run(&mut doc, &["column", "width", "300", "3000,0"]);
        run(&mut doc, &["column", "width", "400", "6000,0"]);
        let [first, second, third]: [u64; 3] = ids(&doc).try_into().expect("three columns");
        doc.select(&[first, third]);
        run(&mut doc, &["stylefromobject", "", "Standard"]);
        assert_eq!(
            doc.object_styles()
                .iter()
                .filter(|s| s.kind == "column" && s.name == "Standard")
                .count(),
            1
        );
        assert!(doc.opo_object(first).unwrap().style.is_some());
        assert!(
            doc.opo_object(third).unwrap().style.is_none(),
            "the 400 mm column is not linked"
        );
        assert!(doc.opo_object(second).unwrap().style.is_none());
        assert!(doc.undo());
        assert!(doc.object_styles().is_empty());
        assert!(doc.opo_object(first).unwrap().style.is_none());
        assert!(doc.opo_object(third).unwrap().style.is_none());
    }
}
