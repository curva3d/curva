//! Files in another unit than the model's come in at their real size. A block's parts are scaled
//! once, as they come in, and each of its instances only where it sits (#1012).

use curva_3dm::model::Model;
use curva_document::blocks::PLACED_AS_IS;
use curva_document::{Document, Object, Shape};
use curva_kernel::{Curve, Point};

/// A file in `unit` (as openNURBS numbers them) with a block holding a line 1 long along x,
/// placed 2 along x.
fn block_file(unit: u32) -> Model {
    let mut doc = Document::default();
    let layer = doc.state().layers[0].id;
    let line = Shape::Curve(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
    let post = doc.add_definition("post".to_owned(), vec![Object::plain(1, line, layer)], None);
    let mut placement = PLACED_AS_IS;
    placement[3][0] = 2.0;
    doc.insert_block(post, placement);
    let (mut model, _) = curva_3dm::export::export_document(&doc, None);
    model.unit = unit;
    model
}

/// The ends of the lines the model's block instances draw.
fn drawn(doc: &Document) -> Vec<Point> {
    (doc.state().objects.iter())
        .filter_map(|o| match &o.shape {
            Shape::Instance(instance) => Some(doc.instance_shapes(instance)),
            _ => None,
        })
        .flatten()
        .filter_map(|(shape, _)| match shape {
            Shape::Curve(curve) => curve.divided(1).ok(),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn a_block_from_a_file_in_metres_comes_into_a_model_in_millimetres_at_its_size() {
    let mut doc = Document::default();
    let report = curva_3dm::import::import(&block_file(4), &mut doc);
    assert_eq!(drawn(&doc), vec![[2000.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]);
    assert!(
        (report.notes.iter()).any(|note| note == "converted from metres to mm"),
        "{:?}",
        report.notes
    );
}

#[test]
fn a_block_from_a_file_in_centimetres_opens_at_its_size() {
    // Curva has no centimetres, so the file opens in millimetres.
    let (doc, _) = curva_3dm::import::open(&block_file(3));
    assert_eq!(drawn(&doc), vec![[20.0, 0.0, 0.0], [30.0, 0.0, 0.0]]);
}
