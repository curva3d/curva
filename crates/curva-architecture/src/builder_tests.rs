#[path = "builder_tests/part_one.rs"]
mod part_one;

#[path = "builder_tests/part_two.rs"]
mod part_two;

use super::*;
use crate::doors::{DOOR_TYPE, DoorSize};
use crate::walls::Alignment;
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

fn volume(shapes: &[Shape]) -> f64 {
    shapes
        .iter()
        .filter_map(Shape::body)
        .map(|b| b.volume().expect("volume"))
        .sum()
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

const ALONG_X: [Point; 2] = [[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];

/// The door's leaf: part 1 of the door's solids.
fn leaf_of(shapes: &[Shape]) -> &curva_kernel::Body {
    shapes
        .iter()
        .filter_map(Shape::body)
        .nth(1)
        .expect("the leaf is part 1")
}

/// Volume and lowest z of the part of `leaf` below the floor (z = 0), cut by a sheet on the floor.
/// A leaf that does not reach below the floor gives zero volume.
fn below_floor(leaf: &curva_kernel::Body) -> (f64, f64) {
    let sheet = curva_kernel::Body::extruded(
        &[curva_kernel::Curve::line([-1e4, -1000.0, 0.0], [1e4, -1000.0, 0.0]).unwrap()],
        [0.0, 1.0, 0.0],
        2000.0,
        false,
    )
    .unwrap();
    let below_piece = |part: &curva_kernel::Body| {
        let (lo, hi) = part.bounds().unwrap();
        (hi[2] <= 1e-6 && lo[2] < -1e-6).then(|| (part.volume().unwrap(), lo[2]))
    };
    match leaf.split_by(&sheet).unwrap() {
        Some((a, b)) => below_piece(&a)
            .or_else(|| below_piece(&b))
            .unwrap_or((0.0, 0.0)),
        None => (0.0, 0.0),
    }
}

/// The plan data a built object's copy carries (#987).
fn plan_of(doc: &Document, id: u64) -> curva_document::plan::PlanData {
    let built = doc.opo_object(id).expect("object").built.expect("built");
    doc.definitions()
        .iter()
        .find(|d| d.id == built)
        .and_then(|d| d.plan.clone())
        .expect("a built copy with plan data")
}

/// The builder as it was before plan data: the same copies, without their plan.
fn without_plan(doc: &Document, stale: &[u64]) -> Vec<Rebuilt> {
    rebuild(doc, stale)
        .into_iter()
        .map(|made| Rebuilt { plan: None, ..made })
        .collect()
}

/// A file saved by 0.1.8 (its wall, nothing else), as a fixture.
const SAVED_BY_0_1_8: &[u8] = include_bytes!("../tests/fixtures/wall-0.1.8.curva");

/// A wall's default value for one OPO parameter.
fn wall_default(name: &str) -> serde_json::Value {
    crate::settings::parameters(WALL_TYPE)
        .into_iter()
        .find(|p| p.name == name)
        .expect("a wall parameter")
        .default
}

/// The lowest and highest point of a wall's solids, in the document's unit (millimetres here).
fn wall_extent(doc: &Document, wall: u64) -> (Point, Point) {
    bounds(&solids(doc, wall))
}

/// The extent of shapes along each axis: their overall size.
fn extent(shapes: &[Shape]) -> [f64; 3] {
    let (lo, hi) = bounds(shapes);
    [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]
}

/// A wall that cannot be rebuilt (height 0) is said once, however many refreshes follow while it
/// stays so, as a drag's frames do; a rebuild that builds again ends it, and a new failure is said.

/// A second wall that cannot be rebuilt is said while the first one still fails: the first is not
/// the only failure the user must hear about.

/// After the failing wall is deleted, a new failure is said again: deleting it must not quieten
/// the walls that come after.

/// The log names the groups that are new; a group already failing is not logged again.

/// The hand-computed volume of a wall of `length` mm, 230 mm thick and 3000 mm high, with a
/// door of 900 x 2100 mm in it (mm^3).
fn hand_volume_with_door(length: f64) -> f64 {
    length * 230.0 * 3000.0 - 900.0 * 2100.0 * 230.0
}

/// Two walls of one type: one raised, the other stays on the ground.

/// A raised wall and a ground wall meeting at a corner: both are closed solids, each the volume
/// of its own wall. Known limit: OPO joins walls in plan only (mitre), so under the raised wall's
/// half of the corner, below its base, and above the ground wall's top, the corner is empty.

/// A door's plan symbol stays where the opening is when its wall is raised: the lift is in z only.

/// A window in the first wall, at `distance` in the model's unit: its middle is that distance.
fn window_middle_along_wall(unit: Unit, path: Vec<Point>, distance: f64) -> f64 {
    use crate::windows::WINDOW_TYPE;
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    doc.set_opo_builder(Some(rebuild));
    let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, path);
    wall.values = WallSettings::default().values();
    let wall = doc.add_opo(wall);
    let window = doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, distance)));
    doc.refresh_history();
    let (lo, hi) = bounds(&solids(&doc, window));
    (lo[0] + hi[0]) / 2.0
}

