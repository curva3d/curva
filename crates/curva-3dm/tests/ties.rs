//! Dimensions tied to the objects they measure (`tie`, decision 0035) through `.3dm` files: each
//! tie goes out as its object's uuid in the dimension's user text, and comes back as the same
//! object's new number, so the dimension still follows it.

use curva_document::annotation::{Annotation, Dimension, DimensionKind};
use curva_document::tie::{Place, Tie};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

/// The model written to a `.3dm` file's bytes and opened again.
fn through_a_file(doc: &Document) -> Document {
    let (model, report) = curva_3dm::export::export_document(doc, None);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let bytes = curva_3dm::write::write(&model);
    curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap()).0
}

/// A line from the origin to 5 m along x, and a dimension tied to its start and its end.
fn line_and_tied_dimension() -> (Document, u64, u64) {
    let mut doc = Document::default();
    let line = doc.add_shape(Shape::Curve(Curve::Polyline {
        points: vec![[0.0; 3], [5000.0, 0.0, 0.0]],
        closed: false,
    }));
    let at = |place| {
        doc.tie_point(&Tie {
            object: line,
            part: None,
            place,
            at: [0.0; 3],
        })
        .expect("the place is on the line")
    };
    let (start, end): (Point, Point) = (at(Place::Start), at(Place::End));
    let dimension = doc.add_annotation(Annotation::Dimension(Dimension {
        kind: DimensionKind::Aligned,
        first: start,
        second: end,
        line: [2500.0, 500.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: doc.current_annotation_style(),
        text: None,
    }));
    doc.set_ties(
        dimension,
        vec![
            Some(Tie {
                object: line,
                part: None,
                place: Place::Start,
                at: start,
            }),
            Some(Tie {
                object: line,
                part: None,
                place: Place::End,
                at: end,
            }),
        ],
    );
    (doc, line, dimension)
}

#[test]
fn a_dimension_tied_to_a_line_comes_back_tied_to_the_same_line() {
    let (doc, _, _) = line_and_tied_dimension();
    let mut back = through_a_file(&doc);
    let line = back
        .state()
        .objects
        .iter()
        .find(|o| matches!(o.shape, Shape::Curve(_)))
        .expect("the line")
        .id;
    let dimension = back
        .state()
        .objects
        .iter()
        .find(|o| matches!(o.shape, Shape::Annotation(_)))
        .expect("the dimension")
        .id;
    let ties = back.ties_of(dimension);
    assert_eq!(ties.len(), 2);
    assert!(ties.iter().all(|t| t.is_some_and(|t| t.object == line)));
    assert_eq!(ties[1].map(|t| t.place), Some(Place::End));
    // Moving the line in the file moves the dimension with it.
    back.translate(&[line], [0.0, 300.0, 0.0]);
    back.refresh_history();
    let Shape::Annotation(Annotation::Dimension(d)) =
        &back.state().object(dimension).unwrap().shape
    else {
        panic!("a dimension");
    };
    assert_eq!(d.second, [5000.0, 300.0, 0.0]);
}

#[test]
fn a_tie_to_an_object_the_file_does_not_have_is_dropped() {
    let (doc, _, _) = line_and_tied_dimension();
    let (mut model, _) = curva_3dm::export::export_document(&doc, None);
    // Take the line out of the file: its dimension's ties name nothing that is there.
    model
        .objects
        .retain(|o| !matches!(o.geometry, curva_3dm::model::Geometry::Curve(_)));
    let bytes = curva_3dm::write::write(&model);
    let back = curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap()).0;
    let dimension = back
        .state()
        .objects
        .iter()
        .find(|o| matches!(o.shape, Shape::Annotation(_)))
        .expect("the dimension")
        .id;
    assert!(back.ties_of(dimension).iter().all(Option::is_none));
}
