//! The architecture styles a document holds (the styles step of `docs/specs/columns-and-beams.md`):
//! each style's kind, name and what it holds, as plain data. `curva-architecture` turns these into
//! its styles and back, so the document does not depend on the architecture crate.
//!
//! A style holds sizes (columns, beams, openings, doors, windows) or layers (walls, slabs, roofs).
//! Files leave out what a style does not hold, and a file saved before styles were kept has none.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One style: its kind (such as `column` or `wall`), its name, and its sizes or layers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectStyle {
    /// The kind of object it is for, such as `column`.
    pub kind: String,
    /// The name, unique within its kind.
    pub name: String,
    /// The named sizes, for the size kinds; files leave out an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sizes: Vec<ObjectSize>,
    /// The layers, from the inside outwards, for the layer kinds; files leave out an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<ObjectLayer>,
    /// The id the next layer added to this style will get. Ids are never reused after a layer is
    /// deleted, so an object that refers to a layer by id never finds another layer under it.
    #[serde(default)]
    pub next_layer_id: u32,
    /// The values the style holds besides its sizes and layers, keyed as the object's own inputs
    /// (metres and degrees, as OPO has them). Files leave out an empty map, so a style with none
    /// is written as it was before this field existed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, serde_json::Value>,
    /// Fields this version does not know, kept exactly as read. A kind this version does not know
    /// (such as a curtain wall from a newer version) keeps its own fields this way, so opening and
    /// saving the file again does not lose them.
    #[serde(default, flatten, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl ObjectStyle {
    /// True when the two hold the same sizes, and the same layers in the same order with the same
    /// thickness, function, core and material. Names and layer ids are not compared.
    #[must_use]
    pub fn same_values(&self, other: &ObjectStyle) -> bool {
        self.kind == other.kind
            && self.sizes == other.sizes
            && self.layers.len() == other.layers.len()
            && self.layers.iter().zip(&other.layers).all(|(a, b)| {
                a.thickness == b.thickness
                    && a.function == b.function
                    && a.core == b.core
                    && a.material == b.material
            })
    }
}

/// A named size in millimetres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectSize {
    /// The name shown in the size list.
    pub name: String,
    /// The first number, in millimetres.
    pub width: f64,
    /// The second number, in millimetres.
    pub height: f64,
    /// The values this size holds besides its width and height, keyed as the object's own inputs
    /// (metres, as OPO has them): a section's web, flange and wall thicknesses. Files leave out an
    /// empty map, so a size with none is written as before.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, serde_json::Value>,
}

/// One layer of a build-up, as OPO keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectLayer {
    /// The id of the layer within its style. It stays the same when layers are reordered, inserted
    /// or renamed; objects refer to a layer by this id, never by its position.
    #[serde(default)]
    pub id: u32,
    /// The thickness in metres.
    pub thickness: f64,
    /// OPO's function for the layer, such as `structure`.
    pub function: String,
    /// Whether the layer is the core of the build-up.
    pub core: bool,
    /// The material, such as `concrete` or `brick`. Plans pick their hatch by it, and quantities
    /// and IFC use it. Files leave it out when the layer has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::State;

    #[test]
    fn a_file_saved_before_styles_were_kept_still_reads() {
        // The state with no styles leaves the key out, as a file from before styles were kept does.
        let value = serde_json::to_value(State::default()).expect("serialises");
        assert!(value.get("object_styles").is_none());
        let back: State = serde_json::from_value(value).expect("reads");
        assert!(back.object_styles.is_empty());
    }

    #[test]
    fn a_style_round_trips_through_json_with_its_sizes_and_layers() {
        let style = ObjectStyle {
            kind: "column".into(),
            name: "Concrete".into(),
            sizes: vec![ObjectSize {
                name: "300 x 300".into(),
                width: 300.0,
                height: 300.0,
                values: Default::default(),
            }],
            layers: vec![],
            next_layer_id: 0,
            extra: Default::default(),
            values: Default::default(),
        };
        let json = serde_json::to_string(&style).expect("serialises");
        assert!(
            !json.contains("layers"),
            "an empty list is left out: {json}"
        );
        let back: ObjectStyle = serde_json::from_str(&json).expect("reads");
        assert_eq!(back, style);
    }

    fn column(name: &str, width: f64) -> ObjectStyle {
        ObjectStyle {
            kind: "column".into(),
            name: name.into(),
            sizes: vec![ObjectSize {
                name: "300 x 300".into(),
                width,
                height: 300.0,
                values: Default::default(),
            }],
            layers: vec![],
            next_layer_id: 0,
            extra: Default::default(),
            values: Default::default(),
        }
    }

    #[test]
    fn layer_ids_and_the_next_id_survive_save_and_reopen() {
        let folder = std::env::temp_dir().join(format!("curva-layers-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("layers.curva");
        let wall = ObjectStyle {
            kind: "wall".into(),
            name: "Brick".into(),
            sizes: vec![],
            layers: vec![
                ObjectLayer {
                    id: 3,
                    thickness: 0.1,
                    function: "finish".into(),
                    core: false,
                    material: Some("plaster".into()),
                },
                ObjectLayer {
                    id: 1,
                    thickness: 0.2,
                    function: "structure".into(),
                    core: true,
                    material: None,
                },
            ],
            next_layer_id: 4,
            extra: Default::default(),
            values: Default::default(),
        };
        let mut doc = crate::Document::default();
        doc.set_object_styles(vec![wall.clone()]);
        doc.save(&path).unwrap();
        let opened = crate::Document::open(&path).unwrap();
        assert_eq!(opened.object_styles(), [wall]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_pasted_style_is_brought_in_under_a_free_name_when_its_values_differ() {
        let mut doc = crate::Document::default();
        doc.add_object_style(column("Concrete", 300.0));

        // The same name and the same values: used as it is.
        assert_eq!(
            doc.bring_object_style(&column("Concrete", 300.0)),
            "Concrete"
        );
        assert_eq!(doc.object_styles().len(), 1);

        // The same name and other values: kept as well, under the next free name.
        assert_eq!(
            doc.bring_object_style(&column("Concrete", 350.0)),
            "Concrete (2)"
        );
        assert_eq!(doc.object_styles()[1].name, "Concrete (2)");
        assert_eq!(doc.object_styles()[1].sizes[0].width, 350.0);

        // A name that is not here: brought in as it is.
        assert_eq!(doc.bring_object_style(&column("Steel", 250.0)), "Steel");
    }

    #[test]
    fn editing_one_style_leaves_the_others_and_unknown_fields_alone() {
        let curtain: ObjectStyle = serde_json::from_str(
            r#"{"kind": "curtain-wall", "name": "Glass", "member_size": "50 x 150"}"#,
        )
        .expect("reads");
        let mut doc = crate::Document::default();
        assert!(doc.add_object_style(column("Concrete", 300.0)));
        assert!(doc.add_object_style(curtain));
        assert!(
            !doc.add_object_style(column("Concrete", 999.0)),
            "a duplicate is refused"
        );

        let before = doc.state().clone();
        assert!(doc.edit_object_style("column", "Concrete", |s| s.sizes[0].width = 350.0));
        doc.record_change(before);

        assert_eq!(doc.object_styles()[0].sizes[0].width, 350.0);
        let kept = serde_json::to_value(&doc.object_styles()[1]).expect("serialises");
        assert_eq!(
            kept["member_size"], "50 x 150",
            "the unknown field is untouched"
        );
        assert!(!doc.edit_object_style("beam", "Missing", |_| {}));

        assert!(doc.undo());
        assert_eq!(doc.object_styles()[0].sizes[0].width, 300.0);
    }

    #[test]
    fn a_kind_this_version_does_not_know_keeps_its_own_fields_on_save() {
        // A curtain wall from a newer version: its kind and its own fields are not known here.
        let json = r#"{
            "kind": "curtain-wall",
            "name": "Glass",
            "divisions": {"horizontal": {"spacing": 1200.0}},
            "member_size": "50 x 150"
        }"#;
        let folder = std::env::temp_dir().join(format!("curva-unknown-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("unknown.curva");
        let style: ObjectStyle = serde_json::from_str(json).expect("reads");
        assert_eq!(style.kind, "curtain-wall");
        let mut doc = crate::Document::default();
        doc.set_object_styles(vec![style]);
        doc.save(&path).unwrap();
        let opened = crate::Document::open(&path).unwrap();
        let saved = serde_json::to_value(&opened.object_styles()[0]).unwrap();
        assert_eq!(saved["kind"], "curtain-wall");
        assert_eq!(saved["divisions"]["horizontal"]["spacing"], 1200.0);
        assert_eq!(saved["member_size"], "50 x 150");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn styles_survive_save_and_reopen() {
        let folder = std::env::temp_dir().join(format!("curva-styles-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("styles.curva");
        let mut doc = crate::Document::default();
        doc.set_object_styles(vec![column("Concrete", 300.0), column("Steel", 250.0)]);
        doc.save(&path).unwrap();
        let opened = crate::Document::open(&path).unwrap();
        assert_eq!(opened.object_styles(), doc.object_styles());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn undo_and_redo_cover_adding_changing_and_deleting_a_style() {
        let mut doc = crate::Document::default();

        let before = doc.state().clone();
        doc.set_object_styles(vec![column("Concrete", 300.0)]);
        doc.record_change(before);

        let before = doc.state().clone();
        doc.set_object_styles(vec![column("Concrete", 350.0)]);
        doc.record_change(before);

        let before = doc.state().clone();
        doc.set_object_styles(vec![]);
        doc.record_change(before);

        assert!(doc.object_styles().is_empty());
        assert!(doc.undo());
        assert_eq!(doc.object_styles(), [column("Concrete", 350.0)]);
        assert!(doc.undo());
        assert_eq!(doc.object_styles(), [column("Concrete", 300.0)]);
        assert!(doc.undo());
        assert!(doc.object_styles().is_empty());

        assert!(doc.redo());
        assert_eq!(doc.object_styles(), [column("Concrete", 300.0)]);
        assert!(doc.redo());
        assert_eq!(doc.object_styles(), [column("Concrete", 350.0)]);
        assert!(doc.redo());
        assert!(doc.object_styles().is_empty());
    }
}
