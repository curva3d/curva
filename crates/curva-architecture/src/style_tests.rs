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
fn a_wall_layer_style_changes_its_layers_for_every_user() {
    let mut styles = wall_with(vec![layer(0.2, true)]);
    styles
        .set_layer(Kind::Wall, "Wall", 1, layer(0.1, true))
        .expect("changed");
    styles
        .add_layer(Kind::Wall, "Wall", 1, layer(0.05, false))
        .expect("added");
    assert!((styles.layers_thickness(Kind::Wall, "Wall").expect("layers") - 0.15).abs() < 1e-12);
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
            values: Default::default(),
        }],
        layers: vec![],
        next_layer_id: 0,
        extra: Default::default(),
        values: Default::default(),
    }
}

fn column_on(doc: &mut curva_document::Document, style: &str, size: Option<&str>) -> u64 {
    let mut object = curva_document::opo::OpoObject::new(crate::members::COLUMN_TYPE);
    object.values.insert("width".into(), serde_json::json!(0.3));
    object.style = Some(curva_document::opo::StyleRef {
        from_style: Vec::new(),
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
            values: Default::default(),
        }],
        layers: vec![],
        next_layer_id: 0,
        extra: Default::default(),
        values: Default::default(),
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

#[test]
fn a_style_rename_to_a_taken_name_is_refused() {
    let mut doc = curva_document::Document::default();
    assert!(doc.add_object_style(column_record("Concrete", "Small", 300.0)));
    assert!(doc.add_object_style(column_record("Steel", "Small", 200.0)));
    let column = column_on(&mut doc, "Concrete", Some("Small"));
    assert_eq!(rename_style(&mut doc, "column", "Concrete", "Steel"), None);
    assert_eq!(
        doc.opo_object(column)
            .expect("there")
            .style
            .as_ref()
            .expect("linked")
            .name,
        "Concrete"
    );
}

fn layered_record(kind: &str, name: &str, thickness: f64) -> curva_document::ObjectStyle {
    curva_document::ObjectStyle {
        kind: kind.into(),
        name: name.into(),
        sizes: vec![],
        layers: vec![curva_document::ObjectLayer {
            id: 1,
            thickness,
            function: "structure".into(),
            core: true,
            material: Some("brick".into()),
        }],
        next_layer_id: 2,
        extra: Default::default(),
        values: Default::default(),
    }
}

fn layered_member(doc: &mut curva_document::Document, opo_type: &str, style: &str, layers: serde_json::Value) -> u64 {
    let mut object = curva_document::opo::OpoObject::new(opo_type);
    object.values.insert("layers".into(), layers);
    object.style = Some(curva_document::opo::StyleRef {
        from_style: Vec::new(),
        name: style.into(),
        size: None,
    });
    doc.add_opo(object)
}

#[test]
fn a_wall_follows_its_style_layers_and_one_undo_takes_the_change_back() {
    let mut doc = curva_document::Document::default();
    assert!(doc.add_object_style(layered_record("wall", "Brick", 0.2)));
    let id = layered_member(
        &mut doc,
        crate::walls::WALL_TYPE,
        "Brick",
        serde_json::json!([{ "material": "brick", "thickness": 0.2, "function": "structure" }]),
    );
    doc.edit_opo_by_style(id, |o| {
        if let Some(style) = o.style.as_mut() {
            style.from_style = vec!["layers".to_owned()];
        }
    });
    let thickness = |doc: &curva_document::Document| {
        doc.opo_object(id).expect("there").values["layers"][0]["thickness"].as_f64()
    };
    let changed = change_style(&mut doc, "Brick", |doc| {
        doc.edit_object_style("wall", "Brick", |s| s.layers[0].thickness = 0.3);
    });
    assert_eq!(changed, 1);
    assert_eq!(thickness(&doc), Some(0.3));
    assert!(doc.undo());
    assert_eq!(thickness(&doc), Some(0.2), "one undo takes the change back");
}

#[test]
fn a_slab_keeps_its_own_thickness_when_its_style_changes() {
    let mut doc = curva_document::Document::default();
    assert!(doc.add_object_style(layered_record("slab", "Floor", 0.2)));
    let mut object = curva_document::opo::OpoObject::new(crate::slabs::SLAB_TYPE);
    object
        .values
        .insert(crate::slabs::OWN_KEY.into(), serde_json::json!({ "1": 0.25 }));
    object.style = Some(curva_document::opo::StyleRef {
        from_style: Vec::new(),
        name: "Floor".into(),
        size: None,
    });
    let id = doc.add_opo(object);
    change_style(&mut doc, "Floor", |doc| {
        doc.edit_object_style("slab", "Floor", |s| s.layers[0].thickness = 0.3);
    });
    let layers = &doc.opo_object(id).expect("there").values["layers"];
    assert_eq!(
        layers[0]["thickness"].as_f64(),
        Some(0.25),
        "the slab's own thickness stays when the style's layer changes"
    );
}

#[test]
fn a_door_follows_its_named_size_and_one_undo_takes_it_back() {
    let mut doc = curva_document::Document::default();
    assert!(doc.add_object_style(curva_document::ObjectStyle {
        kind: "door".into(),
        name: "Single".into(),
        sizes: vec![curva_document::ObjectSize {
            name: "Single".into(),
            width: 900.0,
            height: 2100.0,
            values: Default::default(),
        }],
        layers: vec![],
        next_layer_id: 0,
        extra: Default::default(),
        values: Default::default(),
    }));
    let mut object = curva_document::opo::OpoObject::new(crate::doors::DOOR_TYPE);
    object.style = Some(curva_document::opo::StyleRef {
        from_style: Vec::new(),
        name: "Single".into(),
        size: Some("Single".into()),
    });
    let id = doc.add_opo(object);
    let width = |doc: &curva_document::Document| {
        doc.opo_object(id).expect("there").values.get("nominal_width").and_then(|v| v.as_f64())
    };
    let changed = change_style(&mut doc, "Single", |doc| {
        doc.edit_object_style("door", "Single", |s| s.sizes[0].width = 1000.0);
    });
    assert_eq!(changed, 1);
    assert_eq!(width(&doc), Some(1.0));
    assert!(doc.undo());
    assert_eq!(width(&doc), None, "one undo takes the door's width back");
}

#[test]
fn a_style_value_follows_the_style_unless_the_object_typed_its_own() {
    let mut doc = curva_document::Document::default();
    assert!(doc.add_object_style(curva_document::ObjectStyle {
        kind: "door".into(),
        name: "Single".into(),
        sizes: vec![curva_document::ObjectSize {
            name: "Single".into(),
            width: 900.0,
            height: 2100.0,
            values: Default::default(),
        }],
        layers: vec![],
        next_layer_id: 0,
        extra: Default::default(),
        values: [("frame_width".to_owned(), serde_json::json!(0.1))]
            .into_iter()
            .collect(),
    }));
    let door = |doc: &mut curva_document::Document, typed: Option<f64>| {
        let mut object = curva_document::opo::OpoObject::new(crate::doors::DOOR_TYPE);
        if let Some(t) = typed {
            object.values.insert("frame_width".into(), serde_json::json!(t));
        }
        object.style = Some(curva_document::opo::StyleRef {
            name: "Single".into(),
            size: Some("Single".into()),
            from_style: vec![],
        });
        doc.add_opo(object)
    };
    let plain = door(&mut doc, None);
    let typed = door(&mut doc, Some(0.05));
    let frame = |doc: &curva_document::Document, id: u64| {
        doc.opo_object(id).expect("there").values.get("frame_width").and_then(|v| v.as_f64())
    };
    assert_eq!(frame(&doc, plain), None);
    let changed = change_style(&mut doc, "Single", |doc| {
        doc.edit_object_style("door", "Single", |s| {
            s.values.insert("frame_width".into(), serde_json::json!(0.12));
        });
    });
    assert_eq!(changed, 2);
    assert_eq!(frame(&doc, plain), Some(0.12), "a value the style sets reaches the object");
    assert_eq!(frame(&doc, typed), Some(0.05), "the object's own typed value stays");
    assert!(doc.undo());
    assert_eq!(frame(&doc, plain), None, "one undo takes the style value back");
}

#[test]
fn renaming_a_style_renames_it_on_its_members_in_one_undo_step() {
    let mut doc = curva_document::Document::default();
    assert!(doc.add_object_style(layered_record("wall", "Brick", 0.2)));
    let id = layered_member(&mut doc, crate::walls::WALL_TYPE, "Brick", serde_json::json!([]));
    let name = |doc: &curva_document::Document| {
        doc.opo_object(id).expect("there").style.as_ref().map(|s| s.name.clone())
    };
    let before = doc.state().clone();
    assert_eq!(rename_style(&mut doc, "wall", "Brick", "Masonry"), Some(1));
    doc.record_change(before);
    assert_eq!(name(&doc).as_deref(), Some("Masonry"));
    assert!(doc.undo());
    assert_eq!(name(&doc).as_deref(), Some("Brick"), "one undo takes the rename back");
}

#[test]
fn a_typed_value_survives_a_style_change_and_undo_brings_the_style_back() {
    let mut doc = curva_document::Document::default();
    assert!(doc.add_object_style(layered_record("wall", "Brick", 0.2)));
    let id = layered_member(
        &mut doc,
        crate::walls::WALL_TYPE,
        "Brick",
        serde_json::json!([{ "material": "brick", "thickness": 0.2, "function": "structure" }]),
    );
    doc.edit_opo_by_style(id, |o| {
        if let Some(style) = o.style.as_mut() {
            style.from_style = vec!["layers".to_owned()];
        }
    });
    let thickness = |doc: &curva_document::Document| {
        doc.opo_object(id).expect("there").values["layers"][0]["thickness"].as_f64()
    };
    doc.edit_opo(id, |o| {
        o.values.insert(
            "layers".into(),
            serde_json::json!([{ "material": "brick", "thickness": 0.35, "function": "structure" }]),
        );
    });
    assert_eq!(thickness(&doc), Some(0.35));
    let changed = change_style(&mut doc, "Brick", |doc| {
        doc.edit_object_style("wall", "Brick", |s| s.layers[0].thickness = 0.3);
    });
    assert_eq!(changed, 0, "a typed layer is not refreshed");
    assert_eq!(thickness(&doc), Some(0.35), "the typed thickness stays");
    assert!(doc.undo());
    assert!(doc.undo());
    assert_eq!(thickness(&doc), Some(0.2), "undoing the typing brings the style's value back");
}

#[test]
fn a_new_member_keeps_its_typed_value_through_a_style_change_in_mm_and_metres() {
    let mut doc = curva_document::Document::default();
    let style = curva_document::ObjectStyle {
        kind: "door".into(),
        name: "Single".into(),
        sizes: vec![],
        layers: vec![],
        next_layer_id: 0,
        extra: Default::default(),
        values: [
            ("frame_width".to_owned(), serde_json::json!(0.1)),
            ("panel_width".to_owned(), serde_json::json!(0.3)),
        ]
        .into_iter()
        .collect(),
    };
    assert!(doc.add_object_style(style.clone()));
    // Drawn with the style and a typed frame width of 50 mm, which is 0.05 in metres.
    let mut object = curva_document::opo::OpoObject::new(crate::doors::DOOR_TYPE);
    object.values.insert("frame_width".into(), serde_json::json!(0.05));
    take_style(&mut object, &style, None, &["frame_width"]);
    assert_eq!(object.values["frame_width"], serde_json::json!(0.05), "the typed value wins");
    assert_eq!(object.values["panel_width"], serde_json::json!(0.3), "the style's value comes");
    let id = doc.add_opo(object);
    let value = |doc: &curva_document::Document, key: &str| {
        doc.opo_object(id).expect("there").values.get(key).and_then(|v| v.as_f64())
    };
    let changed = change_style(&mut doc, "Single", |doc| {
        doc.edit_object_style("door", "Single", |s| {
            s.values.insert("frame_width".into(), serde_json::json!(0.12));
            s.values.insert("panel_width".into(), serde_json::json!(0.35));
        });
    });
    assert_eq!(changed, 1);
    assert_eq!(value(&doc, "frame_width"), Some(0.05), "the typed frame width stays");
    assert_eq!(value(&doc, "panel_width"), Some(0.35), "the style's panel width follows");
    assert!(doc.undo());
    assert_eq!(value(&doc, "panel_width"), Some(0.3), "one undo takes the style change back");
}

#[test]
fn an_empty_or_blank_name_is_refused_with_a_reason_and_nothing_changes() {
    let mut styles = column_styles();
    assert_eq!(
        styles.rename(Kind::Column, "Concrete", "   "),
        Err(Error::NameEmpty)
    );
    assert_eq!(styles.rename(Kind::Column, "Concrete", ""), Err(Error::NameEmpty));
    assert!(styles.get(Kind::Column, "Concrete").is_some());
    assert_eq!(Error::NameEmpty.to_string(), "a style needs a name");
}
