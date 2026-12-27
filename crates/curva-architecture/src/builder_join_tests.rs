use super::*;
use crate::doors::DOOR_TYPE;
use crate::walls::WallSettings;
use curva_document::Unit;
use curva_document::opo::{Host, OpoObject};

/// A document that builds with this builder, with walls along `paths` (millimetres unless the
/// model's unit says) set as `settings`, and doors in the first wall at these distances.
fn house(
    unit: Unit,
    settings: WallSettings,
    path: Vec<Point>,
    doors: &[Host],
) -> (Document, u64, Vec<u64>) {
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    doc.set_opo_builder(Some(rebuild));
    let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, path);
    wall.values = settings.values();
    let wall = doc.add_opo(wall);
    let doors = doors
        .iter()
        .map(|h| doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host { wall, ..*h })))
        .collect();
    doc.refresh_history();
    (doc, wall, doors)
}

fn shapes(doc: &Document, id: u64) -> Vec<Shape> {
    let instance = doc
        .opo_object(id)
        .expect("object")
        .instance()
        .expect("built");
    doc.instance_shapes(&instance)
        .into_iter()
        .map(|(s, _)| s)
        .collect()
}

fn solids(doc: &Document, id: u64) -> Vec<Shape> {
    shapes(doc, id)
        .into_iter()
        .filter(|s| s.body().is_some())
        .collect()
}

fn bounds(shapes: &[Shape]) -> (Point, Point) {
    shapes
        .iter()
        .filter_map(Shape::bounds)
        .reduce(|(lo, hi), (a, b)| {
            (
                std::array::from_fn(|k| lo[k].min(a[k])),
                std::array::from_fn(|k| hi[k].max(b[k])),
            )
        })
        .expect("bounds")
}

/// The twelve walls of a seeded session, as a document: `far` is the y of one end, and `off`
/// moves the whole chain away from the origin.
fn chain_document(far: f64, off: f64) -> (Document, Vec<u64>) {
    let points: [Point; 16] = [
        [85.0, 86.0, 0.0],
        [-16.0, 60.0, 0.0],
        [-3.0, 4.0, 0.0],
        [32.0, -27.0, 0.0],
        [0.0, -57.0, 0.0],
        [5.0, 0.0, 0.0],
        [36.0, 65.0, 0.0],
        [-59.0, 88.0, 0.0],
        [134.0, 15.0, 0.0],
        [41.0, -37.0, 0.0],
        [82.0, far, 0.0],
        [-60.0, 0.0, 0.0],
        [99.0, 128.0, 0.0],
        [-42.0, 0.0, 0.0],
        [47.0, 114.0, 0.0],
        [-31.0, -22.0, 0.0],
    ];
    let ends = [
        (0, 1),
        (1, 2),
        (3, 4),
        (5, 6),
        (6, 7),
        (7, 8),
        (9, 10),
        (10, 11),
        (11, 12),
        (12, 13),
        (13, 14),
        (14, 15),
    ];
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    let mut ids = Vec::new();
    for (a, b) in ends {
        let path = vec![
            [points[a][0] + off, points[a][1] + off, 0.0],
            [points[b][0] + off, points[b][1] + off, 0.0],
        ];
        let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, path);
        wall.values = WallSettings::default().values();
        ids.push(doc.add_opo(wall));
    }
    doc.refresh_history();
    (doc, ids)
}

#[test]
fn a_chain_of_crossing_walls_is_built_wherever_it_is() {
    for far in [150.0, 1_000_000.0] {
        for off in [0.0, 1_000_000.0, 500_000_000.0] {
            let (doc, ids) = chain_document(far, off);
            if far == 150.0 && off == 0.0 {
                // The crossing walls are built plain, and the user is told which corners.
                let said = curva_document::log_file::take_said();
                assert!(
                    said.iter().any(|(key, _)| *key == NOT_JOINED),
                    "the unjoined corners are said: {said:?}"
                );
            }
            for id in ids {
                assert!(
                    !shapes(&doc, id).is_empty(),
                    "wall {id} is built (far {far}, offset {off})"
                );
            }
        }
    }
}

#[test]
fn a_door_far_from_the_origin_stands_in_its_wall() {
    for off in [0.0, 1_000_000.0, 500_000_000.0] {
        let path = vec![[off, off, 0.0], [off + 5000.0, off, 0.0]];
        let (doc, wall, doors) = house(
            Unit::Millimetres,
            WallSettings::default(),
            path,
            &[Host::new(0, 2500.0)],
        );
        let (lo, hi) = bounds(&solids(&doc, doors[0]));
        assert!(
            ((lo[0] + hi[0]) / 2.0 - (off + 2500.0)).abs() < 1.0,
            "off {off}: {lo:?} {hi:?}"
        );
        let _ = wall;
    }
}

/// Walls that cross in plan, as an X of two and a # of four, are joined as one build, as before.
#[test]
fn crossing_walls_in_an_x_and_a_hash_are_joined_as_one_build() {
    let hash = vec![
        vec![[-1000.0, -500.0, 0.0], [1000.0, -500.0, 0.0]],
        vec![[-1000.0, 500.0, 0.0], [1000.0, 500.0, 0.0]],
        vec![[-500.0, -1000.0, 0.0], [-500.0, 1000.0, 0.0]],
        vec![[500.0, -1000.0, 0.0], [500.0, 1000.0, 0.0]],
    ];
    let x = vec![
        vec![[-1000.0, -1000.0, 0.0], [1000.0, 1000.0, 0.0]],
        vec![[-1000.0, 1000.0, 0.0], [1000.0, -1000.0, 0.0]],
    ];
    for paths in [x, hash] {
        let runs: Vec<crate::walls::Run> = paths
            .into_iter()
            .map(|path| crate::walls::run_of(path, &serde_json::Map::new()))
            .collect();
        let pieces = build_pieces(&runs, &[]).expect("the walls build");
        assert_eq!(
            pieces.len(),
            1,
            "the crossing walls are joined as one build"
        );
    }
}
