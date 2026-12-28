//! The follow pass, through the document's own functions: a chain of followers is rebuilt once
//! each, a slab's hole and outline follow its walls, a file opens without following, undo takes a
//! move and its followers back in one step, and a move among 500 walls rebuilds only that wall.
//! Written for what should happen; the rebuild counts come from `builder::take_rebuilt`.

use crate::builder::{rebuild, take_rebuilt};
use crate::slab_walls::{Edge, FOLLOWS, record_value};
use crate::slabs::{self, BOUNDARY, SLAB_TYPE};
use crate::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::follows_walls::FollowsWalls;
use curva_document::opo::{OpoObject, PATH};

const ALONG_X: [[f64; 3]; 2] = [[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
const MOVED: [[f64; 3]; 2] = [[0.0, 1000.0, 0.0], [5000.0, 1000.0, 0.0]];

fn rectangle() -> Vec<[f64; 3]> {
    vec![
        [0.0, 0.0, 0.0],
        [5000.0, 0.0, 0.0],
        [5000.0, 3000.0, 0.0],
        [0.0, 3000.0, 0.0],
    ]
}

/// A wall, a slab that follows it, a column that stands on the slab, and a beam that hangs from it.
fn scene() -> (Document, u64, u64, u64, u64) {
    curva_document::set_follower_hook(crate::followers::update);
    let mut doc = Document::default();
    doc.set_opo_builder(Some(rebuild));
    let wall = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, ALONG_X.to_vec()));
    let mut slab = OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, rectangle());
    slab.values.insert(
        FOLLOWS.to_owned(),
        record_value(&FollowsWalls {
            walls: vec![wall],
            measure: Edge::OuterFace.measure(),
            offset: 0.0,
        }),
    );
    let slab = doc.add_opo(slab);
    let mut column =
        OpoObject::new(crate::members::COLUMN_TYPE).with_input(PATH, vec![[2000.0, 1500.0, 0.0]]);
    column.follows = Some(slab);
    let column = doc.add_opo(column);
    let mut beam = OpoObject::new(crate::members::BEAM_TYPE)
        .with_input(PATH, vec![[0.0, 1500.0, 0.0], [5000.0, 1500.0, 0.0]]);
    beam.follows = Some(slab);
    let beam = doc.add_opo(beam);
    // The first refresh records the state, as on open; the setup's builds are not counted.
    doc.refresh_history();
    take_rebuilt();
    (doc, wall, slab, column, beam)
}

fn move_wall(doc: &mut Document, wall: u64) {
    doc.edit_opo(wall, |w| {
        w.inputs.insert(PATH.to_owned(), MOVED.to_vec());
    });
}

#[test]
fn a_chain_of_followers_is_rebuilt_once_each_when_a_wall_moves() {
    let (mut doc, wall, slab, column, beam) = scene();
    move_wall(&mut doc, wall);
    let rebuilt = take_rebuilt();
    for id in [wall, slab, column, beam] {
        assert_eq!(
            rebuilt.iter().filter(|&&r| r == id).count(),
            1,
            "object {id} is rebuilt once: {rebuilt:?}"
        );
    }
}

#[test]
fn a_slab_that_follows_walls_moves_its_outline_and_keeps_its_hole() {
    let (mut doc, wall, slab, _, _) = scene();
    let hole = vec![
        [1000.0, 1000.0, 0.0],
        [2000.0, 1000.0, 0.0],
        [2000.0, 2000.0, 0.0],
    ];
    doc.edit_opo(slab, |s| {
        s.inputs.insert(slabs::hole(0), hole.clone());
    });
    let before = doc.opo_object(slab).unwrap().inputs[BOUNDARY].clone();
    move_wall(&mut doc, wall);
    let after = doc.opo_object(slab).unwrap().inputs[BOUNDARY].clone();
    assert_ne!(before, after, "the outline moved with its wall");
    assert_eq!(doc.opo_object(slab).unwrap().inputs[&slabs::hole(0)], hole);
}

#[test]
fn opening_a_file_changes_nothing_by_itself() {
    let (mut doc, _, slab, _, _) = scene();
    // An outline in the file that its wall does not give: opening must leave it as it was saved.
    let stale = vec![
        [9000.0, 9000.0, 0.0],
        [9100.0, 9000.0, 0.0],
        [9100.0, 9100.0, 0.0],
    ];
    doc.edit_opo(slab, |s| {
        s.inputs.insert(BOUNDARY.to_owned(), stale.clone());
    });
    let path = std::env::temp_dir().join("curva-follow-pass-open.curva");
    doc.save(&path).expect("saved");
    let opened = Document::open(&path).expect("opened");
    assert_eq!(opened.opo_object(slab).unwrap().inputs[BOUNDARY], stale);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn undo_takes_a_move_and_its_followers_back_in_one_step() {
    let (mut doc, wall, slab, _, _) = scene();
    let wall_before = doc.opo_object(wall).unwrap().inputs[PATH].clone();
    let slab_before = doc.opo_object(slab).unwrap().inputs[BOUNDARY].clone();
    move_wall(&mut doc, wall);
    assert_ne!(doc.opo_object(slab).unwrap().inputs[BOUNDARY], slab_before);
    assert!(doc.undo(), "the move is one undo step");
    assert_eq!(doc.opo_object(wall).unwrap().inputs[PATH], wall_before);
    assert_eq!(doc.opo_object(slab).unwrap().inputs[BOUNDARY], slab_before);
    assert!(
        take_rebuilt().is_empty(),
        "undo restores without following or rebuilding"
    );
}

#[test]
fn moving_one_wall_among_500_rebuilds_only_that_wall() {
    curva_document::set_follower_hook(crate::followers::update);
    let mut doc = Document::default();
    doc.set_opo_builder(Some(rebuild));
    let walls: Vec<u64> = (0..500)
        .map(|i| {
            let y = f64::from(i) * 1000.0;
            doc.add_opo(
                OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, y, 0.0], [5000.0, y, 0.0]]),
            )
        })
        .collect();
    doc.refresh_history();
    take_rebuilt();
    let moved = walls[250];
    doc.edit_opo(moved, |w| {
        w.inputs.insert(
            PATH.to_owned(),
            vec![[0.0, 250_500.0, 0.0], [5000.0, 250_500.0, 0.0]],
        );
    });
    assert_eq!(take_rebuilt(), vec![moved]);
}

#[test]
fn a_column_covered_by_a_roof_stops_under_it() {
    curva_document::set_follower_hook(crate::followers::update);
    let mut doc = Document::default();
    doc.set_opo_builder(Some(rebuild));
    let roof =
        doc.add_opo(OpoObject::new(crate::roofs::ROOF_TYPE).with_input(BOUNDARY, rectangle()));
    doc.refresh_history();
    let mut column = OpoObject::new(crate::members::COLUMN_TYPE)
        .with_input(PATH, vec![[2500.0, 1500.0, 0.0], [2500.0, 1500.0, 3000.0]]);
    column.cover = Some(curva_document::opo::Cover {
        object: roof,
        extension: 0.0,
    });
    let column = doc.add_opo(column);
    doc.refresh_history();
    let under = doc
        .cover_underside(roof, 2500.0, 1500.0)
        .expect("the roof is built over the column");
    let top = doc.opo_object(column).unwrap().inputs[PATH][1][2];
    assert!(
        (top - under).abs() < 1e-6,
        "the column's top is the roof's underside: {top} against {under}"
    );
}
