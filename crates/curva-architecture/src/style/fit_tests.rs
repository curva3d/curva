//! The style store for the kinds main has (walls, slabs, doors and windows): which number an
//! object takes (typed, then its style's size, then the numbers it has), and the names, sizes
//! and layers a style keeps when it is made, renamed, copied and deleted.

use super::*;

/// A wall style with two layers, from the inside outwards.
fn wall_style() -> Styles {
    let mut styles = Styles::new();
    let layer = |id, thickness: f64, function: &str| StyleLayer {
        id,
        layer: WallLayer {
            thickness,
            function: function.into(),
            core: id == 2,
        },
        material: None,
    };
    styles
        .create(
            Kind::Wall,
            "Cavity",
            Content::Layers(vec![layer(1, 0.013, "finish"), layer(2, 0.1, "structure")]),
        )
        .expect("created");
    styles
}

/// A door style with two named sizes.
fn door_style() -> Styles {
    let mut styles = Styles::new();
    styles
        .create(
            Kind::Door,
            "Entrance",
            Content::Sizes(vec![
                Size {
                    name: "Single".into(),
                    width: 1000.0,
                    height: 2200.0,
                },
                Size {
                    name: "Wide".into(),
                    width: 1500.0,
                    height: 2200.0,
                },
            ]),
        )
        .expect("created");
    styles
}

fn choice(style: &str, named: Option<&str>, width: f64, height: f64) -> Choice {
    Choice {
        style: style.into(),
        named: named.map(str::to_owned),
        width,
        height,
    }
}

#[test]
fn a_typed_number_beats_the_style_and_a_named_size_takes_the_style() {
    let styles = door_style();
    // Not named: the object keeps the numbers it has, though its style has sizes.
    assert_eq!(
        styles.resolve(Kind::Door, &choice("Entrance", None, 900.0, 2100.0)),
        (900.0, 2100.0)
    );
    // Named: the style's size gives the numbers.
    assert_eq!(
        styles.resolve(Kind::Door, &choice("Entrance", Some("Wide"), 900.0, 2100.0)),
        (1500.0, 2200.0)
    );
}

#[test]
fn a_named_size_the_style_lacks_keeps_the_numbers_the_object_has() {
    let styles = door_style();
    assert_eq!(
        styles.resolve(Kind::Door, &choice("Entrance", Some("Gone"), 900.0, 2100.0)),
        (900.0, 2100.0)
    );
    assert_eq!(
        styles.resolve(
            Kind::Door,
            &choice("Missing", Some("Single"), 900.0, 2100.0)
        ),
        (900.0, 2100.0)
    );
}

#[test]
fn a_duplicate_keeps_its_sizes_and_takes_a_new_name() {
    let mut styles = door_style();
    styles
        .duplicate(Kind::Door, "Entrance", "Garden")
        .expect("duplicated");
    let copy = styles.get(Kind::Door, "Garden").expect("the copy");
    assert_eq!(
        copy.content,
        styles.get(Kind::Door, "Entrance").unwrap().content
    );
    assert!(matches!(
        styles.duplicate(Kind::Door, "Entrance", "Garden"),
        Err(Error::NameTaken(_))
    ));
}

#[test]
fn a_rename_takes_the_new_name_and_refuses_a_name_in_use() {
    let mut styles = door_style();
    styles
        .rename(Kind::Door, "Entrance", "Front")
        .expect("renamed");
    assert!(styles.get(Kind::Door, "Entrance").is_none());
    assert!(styles.get(Kind::Door, "Front").is_some());
    styles
        .duplicate(Kind::Door, "Front", "Garden")
        .expect("duplicated");
    assert!(matches!(
        styles.rename(Kind::Door, "Front", "Garden"),
        Err(Error::NameTaken(_))
    ));
}

#[test]
fn a_style_still_in_use_is_not_deleted_and_an_unused_one_is() {
    let mut styles = door_style();
    assert!(matches!(
        styles.delete(Kind::Door, "Entrance", 2),
        Err(Error::InUse(_))
    ));
    assert!(styles.get(Kind::Door, "Entrance").is_some(), "still there");
    styles
        .delete(Kind::Door, "Entrance", 0)
        .expect("deleted once unused");
    assert!(styles.get(Kind::Door, "Entrance").is_none());
}

#[test]
fn a_wall_style_keeps_at_least_one_layer() {
    let mut styles = wall_style();
    styles
        .delete_layer(Kind::Wall, "Cavity", 1)
        .expect("one of two goes");
    assert!(matches!(
        styles.delete_layer(Kind::Wall, "Cavity", 2),
        Err(Error::LastLayer)
    ));
    assert_eq!(styles.layers(Kind::Wall, "Cavity").map(<[_]>::len), Some(1));
}

#[test]
fn a_wall_layer_is_not_a_size_and_a_door_size_is_not_a_layer() {
    let mut styles = wall_style();
    assert!(matches!(
        styles.add_size(
            Kind::Wall,
            "Cavity",
            Size {
                name: "X".into(),
                width: 1.0,
                height: 1.0,
            }
        ),
        Err(Error::HoldsLayers(_))
    ));
    let mut doors = door_style();
    assert!(matches!(
        doors.delete_layer(Kind::Door, "Entrance", 1),
        Err(Error::HoldsSizes(_))
    ));
}

#[test]
fn a_wall_style_is_in_metres_and_its_thickness_adds_its_layers() {
    let styles = wall_style();
    let total = styles
        .layers_thickness(Kind::Wall, "Cavity")
        .expect("a layer style has a thickness");
    assert!(
        (total - 0.113).abs() < 1e-9,
        "13 mm finish and 100 mm structure, got {total}"
    );
    assert_eq!(styles.layers_thickness(Kind::Door, "Entrance"), None);
}
