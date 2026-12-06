//! Walls drawn in Curva, built by OPO (spec `docs/specs/opo-walls-and-doors.md` §3).
//!
//! This is the thin boundary the Wall command uses: it hands over the wall's corners and settings
//! and gets back Curva solids and layer hatches. Until walls are objects of their own in the model
//! (#988) the command adds these as plain shapes; once they are, the same build is what an OPO
//! object shows.

use crate::convert::{self, MM, Report};
use curva_kernel::{Body, Curve, Point};
use opo_engine::{Body as OpoBody, Library, Object, Placement, build_scene};
use opo_model::Lod;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;

/// The library wall (class template `IfcWall`), built in (see `assets/README.md`).
const WALL_TEMPLATE: &[u8] = include_bytes!("../assets/IfcWall/object.ifcx");

/// Which line of the wall's build-up sits on the drawn line (OPO's `location_line`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Alignment {
    /// The middle of the whole wall.
    #[default]
    Centre,
    /// The middle of the core (the structural layer).
    CoreCentre,
    /// The finished face on the left of the drawing direction.
    LeftFace,
    /// The finished face on the right.
    RightFace,
    /// The core's face on the left.
    LeftCore,
    /// The core's face on the right.
    RightCore,
}

impl Alignment {
    /// Every alignment, in the order offered.
    pub const ALL: [Alignment; 6] = [
        Alignment::Centre,
        Alignment::CoreCentre,
        Alignment::LeftFace,
        Alignment::RightFace,
        Alignment::LeftCore,
        Alignment::RightCore,
    ];

    /// Its name as typed and shown in the command's options.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Alignment::Centre => "Centre",
            Alignment::CoreCentre => "CoreCentre",
            Alignment::LeftFace => "LeftFace",
            Alignment::RightFace => "RightFace",
            Alignment::LeftCore => "LeftCore",
            Alignment::RightCore => "RightCore",
        }
    }

    /// The alignment a name means, whatever its capitals.
    #[must_use]
    pub fn named(name: &str) -> Option<Alignment> {
        Self::ALL
            .into_iter()
            .find(|a| a.name().eq_ignore_ascii_case(name))
    }

    const fn opo(self) -> &'static str {
        match self {
            Alignment::Centre => "wall_centre",
            Alignment::CoreCentre => "core_centre",
            Alignment::LeftFace => "finish_left",
            Alignment::RightFace => "finish_right",
            Alignment::LeftCore => "core_left",
            Alignment::RightCore => "core_right",
        }
    }
}

/// How much of an object is built (OPO's levels of detail).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Detail {
    /// Outlines only.
    Low,
    /// What plans and most views show.
    #[default]
    Medium,
    /// Everything.
    High,
}

impl Detail {
    fn lod(self) -> Lod {
        match self {
            Detail::Low => Lod::Low,
            Detail::Medium => Lod::Medium,
            Detail::High => Lod::High,
        }
    }
}

/// A wall's settings while it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallSettings {
    /// Height in millimetres above its base.
    pub height: f64,
    /// Which line of the build-up follows the drawn line.
    pub alignment: Alignment,
    /// Lays the build-up the other way across the drawn line.
    pub flip: bool,
}

impl Default for WallSettings {
    fn default() -> Self {
        Self {
            height: 2700.0,
            alignment: Alignment::Centre,
            flip: false,
        }
    }
}

/// One wall layer where the plan cuts it, for hatching.
#[derive(Clone, Debug)]
pub struct LayerHatch {
    /// Closed outlines, outer edges and holes alike (filled even-odd).
    pub loops: Vec<Curve>,
    /// Which layer, counted from the wall's left face.
    pub layer: usize,
    /// The layer's material key in OPO, if it has one.
    pub material: Option<String>,
}

/// What a set of walls became.
#[derive(Clone, Debug, Default)]
pub struct Built {
    /// One closed solid for each wall, joined at the corners (OPO decisions 0026 and 0028).
    pub solids: Vec<Body>,
    /// Each wall's layers in plan.
    pub hatches: Vec<LayerHatch>,
    /// The doors' solids (frame, leaf, handles…).
    pub doors: Vec<Body>,
    /// The doors' plan symbols (swing, open leaf), lying at each wall's base height.
    pub symbols: Vec<Curve>,
    /// What the kernel did, and any cut it could not make.
    pub report: Report,
}

/// Why walls could not be built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WallError(pub String);

impl std::fmt::Display for WallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WallError {}

fn failed(e: impl std::fmt::Display) -> WallError {
    WallError(e.to_string())
}

/// The built-in single swing door (see `assets/README.md`).
const DOOR_OBJECT: &[u8] = include_bytes!("../assets/door-single-swing/object.ifcx");

/// A built-in OPO object, loaded from its own library. The OPO engine reads objects only from a
/// folder (OPO point: load from bytes), so it is written to a cache folder first.
fn built_in(name: &str, bytes: &[u8]) -> Result<(Library, Object), WallError> {
    let root: PathBuf = std::env::temp_dir()
        .join(format!("curva-opo-{}", env!("CARGO_PKG_VERSION")))
        .join(format!("{:016x}", fingerprint(bytes)));
    let folder = root.join(name);
    let file = folder.join("object.ifcx");
    if std::fs::read(&file).ok().as_deref() != Some(bytes) {
        std::fs::create_dir_all(&folder).map_err(failed)?;
        std::fs::write(&file, bytes).map_err(failed)?;
    }
    let library = Library::new(&root);
    let object = library.load(&folder).map_err(failed)?;
    Ok((library, object))
}

/// The built-in wall type, loaded once.
fn wall_type() -> Result<&'static (Library, Object), WallError> {
    static WALL: OnceLock<Result<(Library, Object), WallError>> = OnceLock::new();
    WALL.get_or_init(|| built_in("IfcWall", WALL_TEMPLATE))
        .as_ref()
        .map_err(Clone::clone)
}

/// The built-in door type, loaded once.
fn door_type() -> Result<&'static (Library, Object), WallError> {
    static DOOR: OnceLock<Result<(Library, Object), WallError>> = OnceLock::new();
    DOOR.get_or_init(|| built_in("door-single-swing", DOOR_OBJECT))
        .as_ref()
        .map_err(Clone::clone)
}

/// A door in one of the walls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DoorPlacement {
    /// Which wall: the straight pieces of all runs counted in order, from 0.
    pub wall: usize,
    /// How far the middle of the door is from the start of its piece, as drawn, in millimetres.
    pub at: f64,
    /// Hinges on the other jamb.
    pub hinge_flipped: bool,
    /// Opens to the other side of the wall.
    pub swing_flipped: bool,
}

/// Every control point of a solid.
fn body_points(b: &OpoBody, out: &mut Vec<[f64; 3]>) {
    match b {
        OpoBody::Extrusion { outer, holes, .. } => {
            for l in std::iter::once(outer).chain(holes) {
                for c in &l.0 {
                    out.extend(&c.points);
                }
            }
        }
        OpoBody::Union { of } => of.iter().for_each(|p| body_points(p, out)),
        OpoBody::Difference { from, minus } => {
            body_points(from, out);
            minus.iter().for_each(|p| body_points(p, out));
        }
    }
}

/// A solid reflected by `f`, its loops turned back so they keep their sense (OPO's own `mapped`
/// does not).
fn reflected(b: &OpoBody, f: &impl Fn([f64; 3]) -> [f64; 3]) -> OpoBody {
    match b {
        OpoBody::Extrusion {
            outer,
            holes,
            direction,
        } => {
            let (o, d) = (f([0.0; 3]), f(*direction));
            OpoBody::Extrusion {
                outer: outer.mapped(f).reversed(),
                holes: holes.iter().map(|h| h.mapped(f).reversed()).collect(),
                direction: [d[0] - o[0], d[1] - o[1], d[2] - o[2]],
            }
        }
        OpoBody::Union { of } => OpoBody::Union {
            of: of.iter().map(|p| reflected(p, f)).collect(),
        },
        OpoBody::Difference { from, minus } => OpoBody::Difference {
            from: Box::new(reflected(from, f)),
            minus: minus.iter().map(|p| reflected(p, f)).collect(),
        },
    }
}

/// The reflection in the upright plane through `c` (metres) facing `u` (unit, in plan).
fn reflection(c: [f64; 2], u: [f64; 2]) -> impl Fn([f64; 3]) -> [f64; 3] {
    move |p: [f64; 3]| {
        let s = 2.0 * ((p[0] - c[0]) * u[0] + (p[1] - c[1]) * u[1]);
        [p[0] - s * u[0], p[1] - s * u[1], p[2]]
    }
}

/// Where along `u` the points' middle is, measured from `o`.
fn middle(points: &[[f64; 3]], o: [f64; 2], u: [f64; 2]) -> f64 {
    let (lo, hi) = points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            let t = (p[0] - o[0]) * u[0] + (p[1] - o[1]) * u[1];
            (lo.min(t), hi.max(t))
        });
    if lo.is_finite() { (lo + hi) / 2.0 } else { 0.0 }
}

/// A short fingerprint of the built-in file, so a changed file goes to a fresh folder.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Walls along runs of corners, one wall for each straight piece, joined where they meet. Corners
/// are in millimetres; walls stand on the height of each run's first corner. Pieces shorter than
/// a millimetre are skipped.
pub fn build_walls(
    runs: &[Vec<Point>],
    settings: &WallSettings,
    detail: Detail,
) -> Result<Built, WallError> {
    build(runs, &[], settings, detail)
}

/// Walls as [`build_walls`] makes them, with doors in them: each door's opening is cut from its
/// wall by OPO, and its solids and plan symbols are placed. Curva mirrors a door for its hinge and
/// swing sides until OPO does (spec decision 4, opo-format/opo#48).
pub fn build(
    runs: &[Vec<Point>],
    doors: &[DoorPlacement],
    settings: &WallSettings,
    detail: Detail,
) -> Result<Built, WallError> {
    if !(settings.height > 0.0 && settings.height.is_finite()) {
        return Err(WallError(format!("height {} mm", settings.height)));
    }
    let (library, wall) = wall_type()?;
    let mut values = Map::new();
    values.insert("top_mode".into(), json!("unconnected"));
    values.insert("unconnected_height".into(), json!(settings.height / MM));
    values.insert("location_line".into(), json!(settings.alignment.opo()));

    let mut pieces = Vec::new();
    let mut bases = Vec::new();
    // For each piece as counted by doors: its wall in the scene, and its ends as drawn (metres).
    type Drawn = (usize, [f64; 2], [f64; 2]);
    let mut counted: Vec<Option<Drawn>> = Vec::new();
    for run in runs {
        let Some(first) = run.first() else { continue };
        for pair in run.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if (b[0] - a[0]).hypot(b[1] - a[1]) < 1.0 {
                counted.push(None);
                continue;
            }
            let (a, b) = ([a[0] / MM, a[1] / MM], [b[0] / MM, b[1] / MM]);
            counted.push(Some((pieces.len(), a, b)));
            let (s, e) = if settings.flip { (b, a) } else { (a, b) };
            pieces.push(json!([s, e]));
            bases.push(first[2]);
        }
    }
    let evaluated = pieces
        .iter()
        .map(|path| {
            let mut inputs = Map::new();
            inputs.insert("path".into(), Value::clone(path));
            wall.evaluate(library, &values, &inputs, None)
                .map_err(failed)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let refs: Vec<_> = evaluated.iter().collect();

    // Doors: evaluated against their wall, placed so their middle is at `at` along the drawn line.
    struct Placed {
        wall: usize,
        insertion: f64,
        centre: [f64; 2],
        along: [f64; 2],
    }
    let mut door_objects = Vec::new();
    let mut placed = Vec::new();
    for door in doors {
        let Some(Some((wall_index, a, b))) = counted.get(door.wall).copied() else {
            return Err(WallError(format!(
                "a door names wall {}, which is not drawn",
                door.wall
            )));
        };
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let along = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        let at = door.at / MM;
        let centre = [a[0] + along[0] * at, a[1] + along[1] * at];
        let (library, object) = door_type()?;
        let host = evaluated[wall_index].provides().map_err(failed)?;
        let d = object
            .evaluate(library, &Map::new(), &Map::new(), Some(&host))
            .map_err(failed)?;
        // The door's own middle across its width, from its opening.
        let mut local = Vec::new();
        if let Some(void) = d.void().map_err(failed)? {
            body_points(&void, &mut local);
        }
        let mid = middle(&local, [0.0, 0.0], [1.0, 0.0]);
        let from_start = if settings.flip { length - at } else { at };
        placed.push(Placed {
            wall: wall_index,
            insertion: from_start - mid,
            centre,
            along,
        });
        door_objects.push(d);
    }
    let placements: Vec<Placement<'_, '_>> = placed
        .iter()
        .zip(&door_objects)
        .map(|(p, object)| Placement {
            object,
            wall: p.wall,
            at: p.insertion,
        })
        .collect();
    let scene = build_scene(&refs, &placements, detail.lod()).map_err(failed)?;

    let mut built = Built::default();
    for (w, base) in scene.walls.iter().zip(&bases) {
        let lift = [0.0, 0.0, *base];
        if let Some(body) = convert::body(&w.body, &mut built.report).map_err(failed)? {
            built.solids.push(body.translated(lift));
        }
        for (layer, (area, material)) in w.layers.iter().enumerate() {
            let loops: Vec<Curve> = convert::hatch_loops(area)
                .into_iter()
                .map(|c| c.translated(lift))
                .collect();
            if !loops.is_empty() {
                built.hatches.push(LayerHatch {
                    loops,
                    layer,
                    material: material.clone(),
                });
            }
        }
    }
    for ((object, p), door) in scene.objects.iter().zip(&placed).zip(doors) {
        let lift = [0.0, 0.0, bases[p.wall]];
        // Mirror planes: across the width through the door's middle (hinge), and along the wall
        // through the middle of the door's depth (swing).
        let mut world = Vec::new();
        for part in &object.parts {
            body_points(&part.body, &mut world);
        }
        let across = [-p.along[1], p.along[0]];
        let depth = middle(&world, p.centre, across);
        let swing_centre = [
            p.centre[0] + across[0] * depth,
            p.centre[1] + across[1] * depth,
        ];
        let hinge = reflection(p.centre, p.along);
        let swing = reflection(swing_centre, across);
        let mirror = |q: [f64; 3]| {
            let q = if door.hinge_flipped { hinge(q) } else { q };
            if door.swing_flipped { swing(q) } else { q }
        };
        let mirrored = door.hinge_flipped != door.swing_flipped;
        for part in &object.parts {
            let body = if mirrored {
                reflected(&part.body, &mirror)
            } else if door.hinge_flipped {
                part.body.mapped(&mirror)
            } else {
                part.body.clone()
            };
            if let Some(b) = convert::body(&body, &mut built.report).map_err(failed)? {
                built.doors.push(b.translated(lift));
            }
        }
        for symbol in &object.symbols {
            for c in &symbol.curves {
                let c = convert::curve(&c.mapped(&mirror)).map_err(failed)?;
                built.symbols.push(c.translated(lift));
            }
        }
    }
    Ok(built)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall_volume(built: &Built) -> f64 {
        built
            .solids
            .iter()
            .map(|b| b.volume().expect("volume"))
            .sum()
    }

    #[test]
    fn one_straight_wall() {
        let built = build_walls(
            &[vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]],
            &WallSettings::default(),
            Detail::Medium,
        )
        .expect("builds");
        assert_eq!(built.solids.len(), 1);
        assert!(built.report.failed.is_empty());
        // The library's default build-up (plaster, block, plaster) is 230 mm thick.
        let v = wall_volume(&built);
        assert!((v - 5000.0 * 230.0 * 2700.0).abs() < 5e5, "{v}");
        assert!(built.hatches.len() >= 3, "{}", built.hatches.len());
    }

    #[test]
    fn a_corner_joins_two_walls() {
        let built = build_walls(
            &[vec![
                [0.0, 0.0, 0.0],
                [5000.0, 0.0, 0.0],
                [5000.0, 4000.0, 0.0],
            ]],
            &WallSettings::default(),
            Detail::Medium,
        )
        .expect("builds");
        assert_eq!(built.solids.len(), 2);
        // Mitred at the corner: the two walls fill the corner square once, no overlap or gap.
        let v = wall_volume(&built);
        assert!((v - 9000.0 * 230.0 * 2700.0).abs() < 1e6, "{v}");
    }

    #[test]
    fn walls_stand_on_their_first_corner_and_take_the_height() {
        let settings = WallSettings {
            height: 3000.0,
            ..WallSettings::default()
        };
        let built = build_walls(
            &[vec![[0.0, 0.0, 1000.0], [2000.0, 0.0, 1000.0]]],
            &settings,
            Detail::Low,
        )
        .expect("builds");
        let v = wall_volume(&built);
        assert!((v - 2000.0 * 230.0 * 3000.0).abs() < 5e5, "{v}");
        let z: Vec<f64> = built.hatches[0].loops[0]
            .sample()
            .expect("points")
            .iter()
            .map(|p| p[2])
            .collect();
        assert!(z.iter().all(|z| (z - 1000.0).abs() < 1e-9));
    }

    #[test]
    fn a_face_alignment_puts_the_wall_on_one_side() {
        let side = |alignment| {
            let built = build_walls(
                &[vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]],
                &WallSettings {
                    alignment,
                    ..WallSettings::default()
                },
                Detail::Low,
            )
            .expect("builds");
            let ys: Vec<f64> = built
                .hatches
                .iter()
                .flat_map(|h| &h.loops)
                .flat_map(|c| c.sample().expect("points"))
                .map(|p| p[1])
                .collect();
            (
                ys.iter().copied().fold(f64::INFINITY, f64::min),
                ys.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            )
        };
        let (lo, hi) = side(Alignment::LeftFace);
        let (lo2, hi2) = side(Alignment::RightFace);
        // One alignment keeps the wall on one side of the line, the other on the other side.
        assert!(lo.abs() < 1e-3 || hi.abs() < 1e-3, "{lo} {hi}");
        assert!((lo - lo2).abs() > 100.0 && (hi - hi2).abs() > 100.0);
    }

    #[test]
    fn short_pieces_and_bad_heights() {
        let built = build_walls(
            &[vec![[0.0, 0.0, 0.0], [0.5, 0.0, 0.0]]],
            &WallSettings::default(),
            Detail::Low,
        )
        .expect("builds");
        assert!(built.solids.is_empty());
        let bad = WallSettings {
            height: 0.0,
            ..WallSettings::default()
        };
        assert!(build_walls(&[], &bad, Detail::Low).is_err());
    }

    #[test]
    fn flip_lays_the_build_up_the_other_way() {
        let first_layer_y = |flip| {
            let built = build_walls(
                &[vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]],
                &WallSettings {
                    flip,
                    ..WallSettings::default()
                },
                Detail::Low,
            )
            .expect("builds");
            let pts = built.hatches[0].loops[0].sample().expect("points");
            pts.iter().map(|p| p[1]).sum::<f64>() / pts.len() as f64
        };
        let (a, b) = (first_layer_y(false), first_layer_y(true));
        assert!(a * b < 0.0, "{a} {b}");
    }

    fn one_wall_with(door: DoorPlacement) -> Built {
        build(
            &[vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]],
            &[door],
            &WallSettings::default(),
            Detail::Medium,
        )
        .expect("builds")
    }

    fn symbol_points(built: &Built) -> Vec<Point> {
        built
            .symbols
            .iter()
            .flat_map(|c| c.sample().expect("points"))
            .collect()
    }

    fn mean(points: &[Point], i: usize) -> f64 {
        points.iter().map(|p| p[i]).sum::<f64>() / points.len() as f64
    }

    #[test]
    fn a_door_cuts_its_wall_and_sits_where_asked() {
        let plain = build_walls(
            &[vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]],
            &WallSettings::default(),
            Detail::Medium,
        )
        .expect("builds");
        let built = one_wall_with(DoorPlacement {
            at: 2000.0,
            ..DoorPlacement::default()
        });
        assert!(built.report.failed.is_empty(), "{:?}", built.report.failed);
        assert!(!built.doors.is_empty());
        assert!(!built.symbols.is_empty());
        // The opening takes wall away.
        assert!(wall_volume(&built) < wall_volume(&plain) - 1e8);
        // The door's middle is at 2 m along the wall: its solids' points centre there.
        let mut xs = Vec::new();
        for b in &built.doors {
            let (lo, hi) = b.bounds().expect("box");
            xs.push(lo[0]);
            xs.push(hi[0]);
        }
        let lo = xs.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(((lo + hi) / 2.0 - 2000.0).abs() < 1.0, "{lo} {hi}");
    }

    #[test]
    fn hinge_and_swing_mirror_the_door() {
        let base = symbol_points(&one_wall_with(DoorPlacement {
            at: 2500.0,
            ..DoorPlacement::default()
        }));
        let hinge = symbol_points(&one_wall_with(DoorPlacement {
            at: 2500.0,
            hinge_flipped: true,
            ..DoorPlacement::default()
        }));
        let swing = symbol_points(&one_wall_with(DoorPlacement {
            at: 2500.0,
            swing_flipped: true,
            ..DoorPlacement::default()
        }));
        // The swing lies to one side of the door's middle and one side of the wall; flipping the
        // hinge moves it along the wall, flipping the swing moves it across.
        let (bx, by) = (mean(&base, 0) - 2500.0, mean(&base, 1));
        let (hx, hy) = (mean(&hinge, 0) - 2500.0, mean(&hinge, 1));
        let (sx, sy) = (mean(&swing, 0) - 2500.0, mean(&swing, 1));
        assert!(bx.abs() > 50.0 && (bx + hx).abs() < 1.0, "{bx} {hx}");
        assert!((by - hy).abs() < 1.0, "{by} {hy}");
        assert!((bx - sx).abs() < 1.0, "{bx} {sx}");
        assert!((by - sy).abs() > 100.0, "{by} {sy}");
        // Mirrored solids are still whole solids.
        let flipped = one_wall_with(DoorPlacement {
            at: 2500.0,
            swing_flipped: true,
            ..DoorPlacement::default()
        });
        for b in &flipped.doors {
            assert!(b.volume().expect("volume") > 0.0);
        }
    }

    #[test]
    fn a_door_in_a_missing_wall_is_refused() {
        let r = build(
            &[vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]],
            &[DoorPlacement {
                wall: 3,
                ..DoorPlacement::default()
            }],
            &WallSettings::default(),
            Detail::Low,
        );
        assert!(r.is_err());
    }

    #[test]
    fn alignment_names() {
        assert_eq!(Alignment::named("leftface"), Some(Alignment::LeftFace));
        assert_eq!(Alignment::named("nowhere"), None);
    }
}
