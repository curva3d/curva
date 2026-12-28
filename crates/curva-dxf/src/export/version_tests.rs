use super::*;
use crate::read;
use curva_document::Document;
use curva_kernel::Curve;

/// A DWG 2000 says that its colours are the nearest AutoCAD colour, and a DWG 2018 does not.
#[test]
fn a_dwg_2000_says_its_colours_are_approximated() {
    let mut doc = Document::default();
    let grey = doc.add_layer("Grey".to_owned());
    doc.set_layer_colour(grey, [0.92, 0.92, 0.95]);
    doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
    let (_, old) = export_as(&doc, None, Format::Dwg, DwgVersion::Acad2000).unwrap();
    assert!(
        old.summary().contains("nearest AutoCAD colour"),
        "{}",
        old.summary()
    );
    let (_, new) = export_as(&doc, None, Format::Dwg, DwgVersion::Acad2018).unwrap();
    assert!(
        !new.summary().contains("nearest AutoCAD colour"),
        "{}",
        new.summary()
    );
}

/// From AutoCAD 2004 on, a DWG holds true colour, and a layer's colour comes back as it was.
#[test]
fn a_layer_colour_is_true_colour_in_a_dwg_2018() {
    let mut doc = Document::default();
    let grey = doc.add_layer("Grey".to_owned());
    doc.set_layer_colour(grey, [0.92, 0.92, 0.95]);
    doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
    let (bytes, _) = export_as(&doc, None, Format::Dwg, DwgVersion::Acad2018).unwrap();
    let cad = read(&bytes, Format::Dwg).unwrap();
    let layer = cad.layers.get("Grey").expect("the layer is written");
    let Color::Rgb { r, g, b } = layer.color else {
        panic!("the colour is true colour: {:?}", layer.color);
    };
    assert_eq!([r, g, b], [235, 235, 242]);
}

/// Every version Curva offers writes a drawing Curva reads back with the same curves.
#[test]
fn every_offered_dwg_version_reads_back_the_same_curves() {
    let mut doc = Document::default();
    doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
    doc.add(Curve::circle([5.0, 5.0, 0.0], 2.0).unwrap());
    for version in DwgVersion::ALL {
        let (bytes, _) = export_as(&doc, None, Format::Dwg, version).unwrap();
        let cad = read(&bytes, Format::Dwg).unwrap();
        let lines = cad
            .entities()
            .filter(|e| matches!(e, EntityType::Line(_)))
            .count();
        let circles = cad
            .entities()
            .filter(|e| matches!(e, EntityType::Circle(_)))
            .count();
        assert_eq!((lines, circles), (1, 1), "{version:?}");
    }
}
