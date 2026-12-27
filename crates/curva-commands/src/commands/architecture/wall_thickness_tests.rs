//! A typed `Thickness` makes a wall of one layer of that thickness, for `Wall` and `WallRectangle`.

use crate::commands::run;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;

/// The wall objects in the order they were made.
fn walls_of(doc: &Document) -> Vec<u64> {
    doc.state()
        .objects
        .iter()
        .filter(|o| {
            doc.opo_object(o.id)
                .is_some_and(|w| w.opo_type == WALL_TYPE)
        })
        .map(|o| o.id)
        .collect()
}

/// The thickness of each layer of a wall, in metres, in order.
fn layer_thicknesses(doc: &Document, wall: u64) -> Vec<f64> {
    doc.opo_object(wall)
        .and_then(|w| w.values.get("layers"))
        .and_then(|layers| layers.as_array())
        .map(|layers| {
            layers
                .iter()
                .filter_map(|l| l["thickness"].as_f64())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_typed_thickness_makes_a_wall_of_one_layer_of_that_thickness() {
    let mut doc = Document::default();
    run(&mut doc, &["wall", "Thickness", "300", "0,0", "3000,0", ""]);
    let walls = walls_of(&doc);
    assert_eq!(walls.len(), 1, "one wall");
    assert_eq!(layer_thicknesses(&doc, walls[0]).len(), 1);
    assert!((layer_thicknesses(&doc, walls[0])[0] - 0.3).abs() < 1e-9);
}

#[test]
fn a_typed_thickness_on_a_rectangle_makes_four_walls_of_that_thickness() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["wallrectangle", "Thickness", "300", "8000,6000", "0,0"],
    );
    let walls = walls_of(&doc);
    assert_eq!(walls.len(), 4, "one wall for each side");
    for wall in walls {
        assert!((layer_thicknesses(&doc, wall)[0] - 0.3).abs() < 1e-9);
    }
}

#[test]
fn a_typed_thickness_does_not_replace_the_layers_of_a_chosen_style() {
    use curva_architecture::wall_types::wall_type_values;
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "wall",
            "Type",
            "Concrete 200",
            "Thickness",
            "300",
            "0,0",
            "3000,0",
            "",
        ],
    );
    let wall = walls_of(&doc)[0];
    let styled = wall_type_values("Concrete 200").expect("the style");
    let styled_layers = styled["layers"].as_array().expect("its layers").len();
    assert_eq!(layer_thicknesses(&doc, wall).len(), styled_layers);
}
