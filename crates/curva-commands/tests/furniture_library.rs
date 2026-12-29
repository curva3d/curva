//! Each of the seven library furniture pieces is placed by the Furniture command, typed as a user
//! types it, and is built at once: the run goes on after a piece, so nothing refreshes the model
//! until Enter ends it.

use curva_commands::Processor;
use curva_document::{Document, Shape};

const PIECES: [&str; 7] = [
    "bed", "chair", "desk", "shelving", "sofa", "storage", "table",
];

/// Types the Furniture command, its library piece and two clicks, as a user does.
fn place(doc: &mut Document, piece: &str) {
    let mut processor = Processor::default();
    for step in ["Furniture", "Library", piece, "0,0,0", "1000,0,0"] {
        processor.submit(doc, step);
    }
}

#[test]
fn every_library_piece_is_placed_and_built_at_once() {
    for piece in PIECES {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(curva_architecture::builder::rebuild));
        place(&mut doc, piece);
        let built = doc
            .state()
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, Shape::Opo(x) if x.built.is_some()))
            .count();
        assert_eq!(doc.state().objects.len(), 1, "{piece} was not placed");
        assert_eq!(built, 1, "{piece} was placed but not built");
    }
}

#[test]
fn every_library_piece_builds_solids() {
    for piece in PIECES {
        let key = curva_architecture::furniture::key_named(piece).expect("a library piece");
        let solids = curva_architecture::furniture::solids_of(key, &serde_json::Map::new(), 1.0);
        assert!(
            solids.is_ok_and(|bodies| !bodies.is_empty()),
            "{piece} builds no solids"
        );
    }
}
