//! Walls drawn in Curva, built by OPO (spec `docs/specs/opo-walls-and-doors.md` Â§3).
//!
//! This is the thin boundary the Wall command uses: it hands over the wall's corners and settings
//! and gets back Curva solids and layer hatches. Until walls are objects of their own in the model
//! (#988) the command adds these as plain shapes; once they are, the same build is what an OPO
//! object shows.

use crate::convert::{self, MM, Report};
use crate::corner_heights;
pub use crate::doors::DoorPlacement;
use crate::doors::{self, Counted, PlacedDoor};
use curva_kernel::{Body, Curve, Point};
use opo_engine::{Library, Object, Placement, Scene, build_scene};
use opo_model::Lod;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;

/// The library wall (class template `IfcWall`), built in (see `assets/README.md`).
const WALL_TEMPLATE: &[u8] = include_bytes!("../assets/IfcWall/object.ifcx");

/// The key the built-in wall type goes by in a document.
pub const WALL_TYPE: &str = "IfcWall";

/// The built-in wall type's name as an architect sees it in a type list. The asset is titled
/// "Wall (class template)"; the suffix is the library's, not the type's.
pub const WALL_TYPE_NAME: &str = "Wall";

/// The built-in wall type's file, as a document keeps it.
#[must_use]
pub fn wall_type_file() -> &'static [u8] {
    WALL_TEMPLATE
}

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

    /// The alignment OPO's `location_line` names.
    #[must_use]
    pub fn from_opo(name: &str) -> Option<Alignment> {
        Self::ALL.into_iter().find(|a| a.opo() == name)
    }

    /// Its name as OPO's `location_line`.
    #[must_use]
    pub const fn opo(self) -> &'static str {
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
    pub(crate) fn lod(self) -> Lod {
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
            height: 3000.0,
            alignment: Alignment::Centre,
            flip: false,
        }
    }
}

impl WallSettings {
    /// The wall type's values for these settings, in OPO's units (metres), as a wall object keeps
    /// them. `flip` is not among them: an object keeps its path the way the build-up lies.
    #[must_use]
    pub fn values(&self) -> Map<String, Value> {
        let mut values = Map::new();
        values.insert("top_mode".into(), json!("unconnected"));
        values.insert("unconnected_height".into(), json!(self.height / MM));
        values.insert("location_line".into(), json!(self.alignment.opo()));
        // The build-up is kept with the wall, so a saved wall never depends on the library default.
        values.insert("layers".into(), crate::wall_types::default_build_up());
        values
    }

    /// These settings laid over `base`, a wall type's values: the settings' own, except that
    /// the base's layers are kept where it has them, so a type's build-up is not replaced by the
    /// library default.
    #[must_use]
    pub fn over(&self, mut base: Map<String, Value>) -> Map<String, Value> {
        let layers = base.get("layers").cloned();
        base.extend(self.values());
        if let Some(layers) = layers {
            base.insert("layers".into(), layers);
        }
        base
    }

    /// The settings a wall object's values give, the defaults for any it lacks.
    #[must_use]
    pub fn from_values(values: &Map<String, Value>) -> Self {
        let mut settings = Self::default();
        if let Some(h) = values.get("unconnected_height").and_then(Value::as_f64) {
            settings.height = h * MM;
        }
        if let Some(a) = values
            .get("location_line")
            .and_then(Value::as_str)
            .and_then(Alignment::from_opo)
        {
            settings.alignment = a;
        }
        settings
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
    /// The straight piece of the run it belongs to, counted as `solid_walls` counts them.
    pub wall: usize,
}

/// What a set of walls became.
#[derive(Clone, Debug, Default)]
pub struct Built {
    /// One closed solid for each wall, joined at the corners (OPO decisions 0026 and 0028).
    pub solids: Vec<Body>,
    /// Each wall's layers in plan.
    pub hatches: Vec<LayerHatch>,
    /// The doors' solids (frame, leaf, handlesâ€¦).
    pub doors: Vec<Body>,
    /// The doors' plan symbols (swing, open leaf), lying at each wall's base height.
    pub symbols: Vec<Curve>,
    /// What the kernel did, and any cut it could not make.
    pub report: Report,
    /// Each door built in its own frame, in the order given, for objects that place their own
    /// copies.
    pub(crate) placed: Vec<PlacedDoor>,
    /// For each of `solids`, which wall it is: the pieces of all runs counted in order, those
    /// under a millimetre left out.
    pub(crate) solid_walls: Vec<usize>,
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

pub(crate) fn failed(e: impl std::fmt::Display) -> WallError {
    WallError(e.to_string())
}

/// A built-in OPO object, loaded from its own library. The OPO engine reads objects only from a
/// folder (OPO point: load from bytes), so it is written to a cache folder first.
pub(crate) fn built_in(name: &str, bytes: &[u8]) -> Result<(Library, Object), WallError> {
    built_in_under(&std::env::temp_dir(), name, bytes)
}

/// [`built_in`] with its cache folder under `base`. Several processes or threads may write the
/// same file at once, so each writes its own file and renames it into place; a rename that fails
/// (Windows, when another process holds the file) is fine when the file already has the bytes.
/// Within this process the write and the load run under one lock, and a load that fails while
/// another process renames over the file is tried again a few times.
pub(crate) fn built_in_under(
    base: &std::path::Path,
    name: &str,
    bytes: &[u8],
) -> Result<(Library, Object), WallError> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root: PathBuf = base
        .join(format!("curva-opo-{}", env!("CARGO_PKG_VERSION")))
        .join(format!("{:016x}", fingerprint(bytes)));
    let folder = root.join(name);
    let file = folder.join("object.ifcx");
    if std::fs::read(&file).ok().as_deref() != Some(bytes) {
        std::fs::create_dir_all(&folder).map_err(failed)?;
        put_in_place(&folder, &file, bytes)?;
    }
    let library = Library::new(&root);
    let mut attempt = 0;
    loop {
        match library.load(&folder) {
            Ok(object) => return Ok((library, object)),
            Err(error) if attempt < 4 => {
                attempt += 1;
                let _ = error;
                std::thread::sleep(std::time::Duration::from_millis(20 * attempt));
            }
            Err(error) => return Err(failed(error)),
        }
    }
}

/// Writes `bytes` to `file` through a file of its own in `folder`, then renames it over `file`.
/// A file that already has the bytes is left as it is.
fn put_in_place(
    folder: &std::path::Path,
    file: &std::path::Path,
    bytes: &[u8],
) -> Result<(), WallError> {
    if std::fs::read(file).ok().as_deref() == Some(bytes) {
        return Ok(());
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = folder.join(format!("object.{}.{n}.tmp", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(failed)?;
    if std::fs::rename(&tmp, file).is_err() {
        let _ = std::fs::remove_file(&tmp);
        if std::fs::read(file).ok().as_deref() != Some(bytes) {
            return Err(WallError(format!("could not write {}", file.display())));
        }
    }
    Ok(())
}

/// The built-in wall type, loaded once. A failed load is not kept: the next call tries again.
pub(crate) fn wall_type() -> Result<&'static (Library, Object), WallError> {
    static WALL: OnceLock<(Library, Object)> = OnceLock::new();
    cached(&WALL, || built_in("IfcWall", WALL_TEMPLATE))
}

/// The value in `cell`, loading it with `load` when it is not there yet. An error is returned
/// and not kept.
pub(crate) fn cached<T: Send + Sync>(
    cell: &OnceLock<T>,
    load: impl FnOnce() -> Result<T, WallError>,
) -> Result<&T, WallError> {
    if let Some(value) = cell.get() {
        return Ok(value);
    }
    let value = load()?;
    Ok(cell.get_or_init(|| value))
}

/// A short fingerprint of the built-in file, so a changed file goes to a fresh folder.
pub(crate) fn fingerprint(bytes: &[u8]) -> u64 {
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
    let runs: Vec<Run> = runs
        .iter()
        .map(|run| (run.clone(), *settings, Map::new()))
        .collect();
    build_runs(&runs, doors, detail)
}

/// A run of walls to build: its path, its settings, and the values its wall object keeps (OPO's
/// settings the user has changed, layers and offsets among them).
pub type Run = (Vec<Point>, WallSettings, Map<String, Value>);

/// A wall as the builder and the IFC export take it: its path, the settings its values make, and
/// the values themselves, which win over the settings where they have them.
pub(crate) fn run_of(path: Vec<Point>, values: &Map<String, Value>) -> Run {
    (path, WallSettings::from_values(values), values.clone())
}

/// Walls as [`build`] makes them, each run with settings of its own: walls of different heights
/// or alignments, joined where they meet. A run's stored values go over its settings' own, so
/// every setting OPO's wall type defines reaches the wall.
///
/// # Errors
///
/// When a height is not a positive number, or OPO cannot evaluate or join the walls.
pub fn build_runs(
    runs: &[Run],
    doors: &[DoorPlacement],
    detail: Detail,
) -> Result<Built, WallError> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    build_runs_on(runs, doors, detail, threads)
}

/// As [`build_runs`], with the walls built on `threads` threads; the result does not depend on it.
pub(crate) fn build_runs_on(
    runs: &[Run],
    doors: &[DoorPlacement],
    detail: Detail,
    threads: usize,
) -> Result<Built, WallError> {
    if let Some((_, s, _)) = runs
        .iter()
        .find(|(_, s, _)| !(s.height > 0.0 && s.height.is_finite()))
    {
        return Err(WallError(format!("height {} mm", s.height)));
    }
    let (library, wall) = wall_type()?;
    let (paths, bases, counted, lifts) = pieces(runs);
    let walls = paths
        .iter()
        .map(|(path, values)| {
            let mut inputs = Map::new();
            inputs.insert("path".into(), Value::clone(path));
            wall.evaluate(library, values, &inputs, None)
                .map_err(failed)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (door_objects, placed) = doors::evaluate(doors, &counted, &walls)?;
    let placements: Vec<Placement<'_, '_>> = placed
        .iter()
        .zip(&door_objects)
        .map(|(p, object)| Placement {
            object,
            wall: p.wall,
            at: p.insertion,
            height: 0.0,
            offset: 0.0,
            width: None,
        })
        .collect();
    let refs: Vec<_> = walls.iter().collect();
    let scene = build_scene(&refs, &placements, detail.lod()).map_err(failed)?;
    let mut built = Built::default();
    let wall_bases: Vec<f64> = bases.iter().zip(&lifts).map(|(b, l)| b + l).collect();
    add_walls(&scene, &wall_bases, &mut built, threads)?;
    corner_heights::apply(&paths, &walls, &placements, &wall_bases, detail, &mut built)?;
    doors::add(&scene, &placed, doors, &bases, &lifts, &mut built)?;
    Ok(built)
}

/// Moves the corner `from` to `to`: every run that starts or ends there takes `to` in its place,
/// so the walls joined at that corner follow it when they are rebuilt. Returns how many run ends
/// moved. Points are compared exactly, as the walls' paths hold them.
pub fn move_corner(runs: &mut [Vec<Point>], from: Point, to: Point) -> usize {
    let mut moved = 0;
    for run in runs.iter_mut().filter(|run| run.len() >= 2) {
        if let Some(first) = run.first_mut().filter(|p| **p == from) {
            *first = to;
            moved += 1;
        }
        if let Some(last) = run.last_mut().filter(|p| **p == from) {
            *last = to;
            moved += 1;
        }
    }
    moved
}

/// One wall for OPO: its path (metres) and values.
type Piece = (Value, Map<String, Value>);

/// The runs cut into straight pieces: each wall's path for OPO (metres, reversed when flipped)
/// and values, its base height (millimetres), and the pieces as doors count them.
pub(crate) fn pieces(runs: &[Run]) -> (Vec<Piece>, Vec<f64>, Counted, Vec<f64>) {
    let mut paths = Vec::new();
    let mut bases = Vec::new();
    let mut lifts = Vec::new();
    let mut counted = Counted::new();
    for (run, settings, stored) in runs {
        let Some(first) = run.first() else { continue };
        // The settings first; then the object's own values, which win where it has them.
        let mut values = settings.values();
        values.extend(stored.clone());
        for pair in run.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if (b[0] - a[0]).hypot(b[1] - a[1]) < 1.0 {
                counted.push(None);
                continue;
            }
            let (a, b) = ([a[0] / MM, a[1] / MM], [b[0] / MM, b[1] / MM]);
            counted.push(Some((paths.len(), a, b, settings.flip)));
            let (s, e) = if settings.flip { (b, a) } else { (a, b) };
            // OPO builds the wall at its path; the base_offset lift is applied after the scene, to
            // the walls and the doors alike, so the doors cut the walls at their lifted height.
            let mut opo = values.clone();
            opo.remove("base_offset");
            paths.push((json!([s, e]), opo));
            // The wall stands at its base_offset above its path: metres in the value, mm here.
            lifts.push(
                values
                    .get("base_offset")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
                    * MM,
            );
            bases.push(first[2]);
        }
    }
    (paths, bases, counted, lifts)
}

/// One wall's solid, its layer hatches and what building them did.
struct WallOut {
    body: Option<Body>,
    hatches: Vec<LayerHatch>,
    report: Report,
}

/// The scene's walls and their layer hatches added to `built`. Walls are independent, so each
/// chunk of them is built on its own thread, one per core; the results are added in the walls'
/// order, so the output is the same as building them one by one.
fn add_walls(
    scene: &Scene,
    bases: &[f64],
    built: &mut Built,
    threads: usize,
) -> Result<(), WallError> {
    let chunk = scene.walls.len().div_ceil(threads).max(1);
    let outs: Vec<Result<WallOut, WallError>> = std::thread::scope(|s| {
        let handles: Vec<_> = scene
            .walls
            .chunks(chunk)
            .zip(bases.chunks(chunk))
            .map(|(walls, bases)| {
                s.spawn(move || {
                    // Each thread on an engine of its own: on the shared one the walls wait on
                    // one another (solidcore's process kernel lock).
                    curva_kernel::parallel::on_own_engine(|| {
                        walls
                            .iter()
                            .zip(bases)
                            .map(|(w, base)| {
                                let lift = [0.0, 0.0, *base];
                                let mut report = Report::default();
                                let body = convert::body(&w.body, &mut report)
                                    .map_err(failed)?
                                    .map(|body| body.translated(lift));
                                let mut hatches = Vec::new();
                                for (layer, (area, material)) in w.layers.iter().enumerate() {
                                    let loops: Vec<Curve> = convert::hatch_loops(area)
                                        .into_iter()
                                        .map(|c| c.translated(lift))
                                        .collect();
                                    if !loops.is_empty() {
                                        hatches.push(LayerHatch {
                                            loops,
                                            layer,
                                            material: material.clone(),
                                            // The piece's index: set in order below, where it is known.
                                            wall: 0,
                                        });
                                    }
                                }
                                Ok(WallOut {
                                    body,
                                    hatches,
                                    report,
                                })
                            })
                            .collect::<Vec<_>>()
                    })
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a wall thread finished"))
            .collect()
    });
    for (index, out) in outs.into_iter().enumerate() {
        let out = out?;
        if let Some(body) = out.body {
            built.solids.push(body);
            built.solid_walls.push(index);
        }
        built.hatches.extend(
            out.hatches
                .into_iter()
                .map(|h| LayerHatch { wall: index, ..h }),
        );
        let r = out.report;
        built.report.extrusions += r.extrusions;
        built.report.booleans += r.booleans;
        built.report.failed.extend(r.failed);
        built.report.reused += r.reused;
    }
    Ok(())
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_type_keeps_its_own_layers_over_the_default() {
        let mut base = Map::new();
        base.insert(
            "layers".into(),
            json!([{"material": "brick", "thickness": 0.1, "function": "structure", "core": true}]),
        );
        let values = WallSettings::default().over(base);
        assert_eq!(values["layers"].as_array().map(Vec::len), Some(1));
        assert_eq!(values["layers"][0]["material"], "brick");
        assert_eq!(values["unconnected_height"], json!(3.0));
    }

    #[test]
    fn a_type_without_layers_gets_the_default_build_up() {
        let values = WallSettings::default().over(Map::new());
        assert_eq!(values["layers"], crate::wall_types::default_build_up());
    }

    #[test]
    fn an_edited_wall_keeps_its_several_layers() {
        let layers = json!([
            {"material": "brick", "thickness": 0.1, "function": "structure", "core": true},
            {"material": "plaster", "thickness": 0.02, "function": "finish"},
            {"material": "insulation", "thickness": 0.05, "function": "thermal"}
        ]);
        let mut stored = Map::new();
        stored.insert("layers".into(), layers.clone());
        let run: Run = (
            vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]],
            WallSettings::default(),
            stored,
        );
        let (paths, ..) = pieces(&[run]);
        assert_eq!(paths[0].1["layers"], layers);
    }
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
        assert!((v - 5000.0 * 230.0 * 3000.0).abs() < 5e5, "{v}");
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
        assert!((v - 9000.0 * 230.0 * 3000.0).abs() < 1e6, "{v}");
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
    fn the_plan_shows_the_leaf_at_every_detail() {
        // The swing arc and the leaf: a line at low detail, the open leaf's outline above it.
        for detail in [Detail::Low, Detail::Medium, Detail::High] {
            let built = build(
                &[vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]],
                &[DoorPlacement {
                    at: 2500.0,
                    ..DoorPlacement::default()
                }],
                &WallSettings::default(),
                detail,
            )
            .expect("builds");
            assert!(
                built.symbols.len() >= 2,
                "{detail:?}: {}",
                built.symbols.len()
            );
            if detail != Detail::Low {
                assert!(
                    built.symbols.iter().any(|c| c.is_closed().unwrap_or(false)),
                    "{detail:?}: no leaf outline"
                );
            }
        }
    }

    #[test]
    fn a_flipped_swing_mirrors_the_door_about_the_wall_centre() {
        // Across the wall (y), each door solid flipped is the same solid mirrored about the
        // wall's centre line, y = 0, not about the middle of the door's own uneven depth.
        let across = |built: &Built| -> Vec<(f64, f64)> {
            built
                .doors
                .iter()
                .map(|b| {
                    let (lo, hi) = b.bounds().expect("box");
                    (lo[1], hi[1])
                })
                .collect()
        };
        let base = across(&one_wall_with(DoorPlacement {
            at: 2500.0,
            ..DoorPlacement::default()
        }));
        let swing = across(&one_wall_with(DoorPlacement {
            at: 2500.0,
            swing_flipped: true,
            ..DoorPlacement::default()
        }));
        assert_eq!(base.len(), swing.len());
        for ((lo, hi), (flo, fhi)) in base.iter().zip(&swing) {
            assert!(
                (lo + fhi).abs() < 0.01 && (hi + flo).abs() < 0.01,
                "{lo}â€¦{hi} flipped to {flo}â€¦{fhi}"
            );
        }
    }

    #[test]
    fn doors_alike_are_built_once_in_walls_at_any_angle() {
        // Four doors: two in a wall along x, two in a wall at 30Â°, one of each flipped.
        let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let runs = [
            vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]],
            vec![[0.0, 3000.0, 0.0], [6000.0 * c, 3000.0 + 6000.0 * s, 0.0]],
        ];
        let doors: Vec<DoorPlacement> = [(0, false), (0, true), (1, false), (1, true)]
            .into_iter()
            .enumerate()
            .map(|(i, (wall, flipped))| DoorPlacement {
                wall,
                at: if i % 2 == 0 { 1500.0 } else { 4000.0 },
                hinge_flipped: flipped,
                swing_flipped: flipped,
                ..DoorPlacement::default()
            })
            .collect();
        let built = build(&runs, &doors, &WallSettings::default(), Detail::High).expect("builds");
        assert!(built.report.reused >= 3, "{:?}", built.report);
        assert!(built.report.failed.is_empty());
        // Every door is placed: the same number of solids each, all whole.
        assert_eq!(built.doors.len() % 4, 0);
        for b in &built.doors {
            assert!(b.volume().expect("volume") > 0.0);
        }
        // The doors in the turned wall lie along it.
        let one = built.doors.len() / 4;
        let (lo, hi) = built.doors[2 * one].bounds().expect("box");
        let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let off_line = (mid[1] - 3000.0) * c - mid[0] * s;
        assert!(off_line.abs() < 300.0, "{mid:?}");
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

    /// Several writers at once into a cache folder that does not exist yet: each one loads the
    /// built-in type. (Before the rename, one could load a file another had just truncated.)
    #[test]
    fn writers_at_once_into_an_empty_folder_all_load_the_built_in_type() {
        for round in 0..20 {
            let base =
                std::env::temp_dir().join(format!("curva-race-{}-{round}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            let handles: Vec<_> = (0..8)
                .map(|_| {
                    let base = base.clone();
                    std::thread::spawn(move || {
                        built_in_under(&base, "IfcWall", WALL_TEMPLATE)
                            .map(|_| ())
                            .map_err(|e| e.to_string())
                    })
                })
                .collect();
            for handle in handles {
                handle.join().expect("no panic").expect("loads");
            }
            let _ = std::fs::remove_dir_all(&base);
        }
    }
}

#[cfg(test)]
mod straight_paths {
    //! The face-built path and the boolean path build the same walls: the same solids, volume,
    //! bounds, faces and closedness, with and without a boolean after, for walls with no, one and
    //! two doors: free, mitred at one end, at both ends, at angles from square to very sharp.
    use super::*;
    use crate::convert::{Report, body, body_by_booleans};
    use crate::doors::DoorSize;
    use curva_kernel::{Body as Solid, Combine};

    /// The OPO solids of the walls and doors, as the builder makes them.
    fn wall_parts(runs: &[Run], doors: &[DoorPlacement]) -> Vec<opo_engine::Body> {
        let (library, wall) = wall_type().expect("the wall type loads");
        let (paths, _bases, counted, _lifts) = pieces(runs);
        let walls: Vec<_> = paths
            .iter()
            .map(|(path, values)| {
                let mut inputs = Map::new();
                inputs.insert("path".into(), Value::clone(path));
                wall.evaluate(library, values, &inputs, None)
                    .expect("evaluates")
            })
            .collect();
        let (door_objects, placed) = doors::evaluate(doors, &counted, &walls).expect("doors");
        let placements: Vec<Placement<'_, '_>> = placed
            .iter()
            .zip(&door_objects)
            .map(|(p, object)| Placement {
                object,
                wall: p.wall,
                at: p.insertion,
                height: 0.0,
                offset: 0.0,
                width: None,
            })
            .collect();
        let refs: Vec<_> = walls.iter().collect();
        let scene =
            build_scene(&refs, &placements, Detail::Medium.lod()).expect("the scene builds");
        scene.walls.iter().map(|w| w.body.clone()).collect()
    }

    /// Doors on every wall, `count` of them, at 15% and 35% of each wall's length: inside the wall even
    /// where a sharp mitre shortens one side.
    fn doors_on(runs: &[Run], count: usize) -> Vec<DoorPlacement> {
        let mut doors = Vec::new();
        for (wall, (points, _, _)) in runs.iter().enumerate() {
            let length = len3(sub3(points[points.len() - 1], points[0]));
            for k in 0..count {
                let at = length * [0.3, 0.7][k];
                doors.push(DoorPlacement {
                    wall,
                    at,
                    hinge_flipped: false,
                    swing_flipped: false,
                    size: DoorSize::default(),
                });
            }
        }
        doors
    }

    fn sub3(a: Point, b: Point) -> Point {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    fn len3(a: Point) -> f64 {
        (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
    }

    /// Every wall of the layout, both ways: the faces path must build each wall (no fallback to
    /// booleans), and both paths must agree on solids, volume, bounds, faces and closedness, and
    /// on the result of a boolean cut through each wall.
    fn check(name: &str, runs: &[Run], door_count: usize) -> Vec<String> {
        let doors = doors_on(runs, door_count);
        let parts = wall_parts(runs, &doors);
        let mut fallbacks: Vec<String> = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let (mut fast_report, mut slow_report) = (Report::default(), Report::default());
            let fast = body(part, &mut fast_report)
                .expect("builds")
                .expect("a solid");
            let slow = body_by_booleans(part, &mut slow_report)
                .expect("builds")
                .expect("a solid");
            let (vf, vs) = (
                fast.volume().expect("volume"),
                slow.volume().expect("volume"),
            );
            assert!(
                (vf - vs).abs() <= 1e-7 * vs.abs().max(1.0),
                "{name} wall {i}: volume {vf} and {vs}"
            );
            let ((fl, fh), (sl, sh)) = (
                fast.bounds().expect("bounds"),
                slow.bounds().expect("bounds"),
            );
            for k in 0..3 {
                assert!(
                    (fl[k] - sl[k]).abs() < 1e-3 && (fh[k] - sh[k]).abs() < 1e-3,
                    "{name} wall {i}: bounds on axis {k}: {fl:?}..{fh:?} and {sl:?}..{sh:?}"
                );
            }
            assert!(
                fast.is_solid() && slow.is_solid(),
                "{name} wall {i}: both closed"
            );
            if fast_report.booleans != 0 {
                fallbacks.push(format!("{name} wall {i}"));
            }
            let (af, asl) = (fast.area().expect("area"), slow.area().expect("area"));
            assert!(
                (af - asl).abs() <= 1e-7 * asl.abs().max(1.0),
                "{name} wall {i}: surface area {af} and {asl}"
            );
            // The face count may differ where the faces path keeps a door gap's floor as separate
            // faces that the booleans merge; the merged counts must agree.
            let (mf, ms) = (
                fast.faces_merged()
                    .expect("merged")
                    .face_surfaces()
                    .expect("faces")
                    .len(),
                slow.faces_merged()
                    .expect("merged")
                    .face_surfaces()
                    .expect("faces")
                    .len(),
            );
            assert_eq!(
                mf,
                ms,
                "{name} wall {i}: faces after merging coplanar ones (raw {} and {})",
                fast.face_surfaces().expect("faces").len(),
                slow.face_surfaces().expect("faces").len()
            );
            // A boolean after the build, through the wall's middle, gives the same result.
            let cutter = Solid::cuboid([1500.0, -1000.0, -500.0], [600.0, 2000.0, 4000.0])
                .expect("a cutter");
            let cut_fast = fast
                .combined(&cutter, Combine::Difference)
                .expect("cut")
                .expect("a solid");
            let cut_slow = slow
                .combined(&cutter, Combine::Difference)
                .expect("cut")
                .expect("a solid");
            let (cf, cs) = (
                cut_fast.volume().expect("volume"),
                cut_slow.volume().expect("volume"),
            );
            assert!(
                (cf - cs).abs() <= 1e-7 * cs.abs().max(1.0) && cut_fast.is_solid(),
                "{name} wall {i}: after a cut, {cf} and {cs}"
            );
        }
        fallbacks
    }

    /// One straight wall from the origin.
    fn free_wall() -> Vec<Run> {
        vec![(
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
            WallSettings::default(),
            Map::new(),
        )]
    }

    /// Two walls meeting at a corner, the second turned by `turn` degrees from the first's end;
    /// both walls are mitred at the corner.
    fn corner(turn: f64) -> Vec<Run> {
        let a = turn.to_radians();
        vec![
            (
                vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
                WallSettings::default(),
                Map::new(),
            ),
            (
                vec![
                    [5000.0, 0.0, 0.0],
                    [5000.0 + 4000.0 * a.cos(), 4000.0 * a.sin(), 0.0],
                ],
                WallSettings::default(),
                Map::new(),
            ),
        ]
    }

    /// Three walls: the middle one is mitred at both its ends.
    fn both_ends(turn: f64) -> Vec<Run> {
        let a = turn.to_radians();
        let c = [5000.0 + 4000.0 * a.cos(), 4000.0 * a.sin(), 0.0];
        vec![
            (
                vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
                WallSettings::default(),
                Map::new(),
            ),
            (
                vec![[5000.0, 0.0, 0.0], c],
                WallSettings::default(),
                Map::new(),
            ),
            (
                vec![c, [c[0] + 3000.0, c[1], 0.0]],
                WallSettings::default(),
                Map::new(),
            ),
        ]
    }

    #[test]
    fn a_free_wall_is_the_same_both_ways_with_no_one_or_two_doors() {
        for doors in 0..=2 {
            check(&format!("free, {doors} doors"), &free_wall(), doors);
        }
    }

    #[test]
    fn mitred_walls_are_the_same_both_ways_at_one_and_both_ends_and_at_sharp_angles() {
        let mut fallbacks: Vec<String> = Vec::new();
        for doors in 0..=2 {
            for turn in [90.0, 120.0, 150.0, 170.0] {
                fallbacks.extend(check(
                    &format!("corner {turn}, {doors} doors"),
                    &corner(turn),
                    doors,
                ));
                fallbacks.extend(check(
                    &format!("both ends {turn}, {doors} doors"),
                    &both_ends(turn),
                    doors,
                ));
            }
        }
        // At 170 degrees the mitre takes 2.6 m off one long side, so a door near the far end passes
        // beyond it: those walls take the booleans. The middle wall of three at 150 degrees does
        // the same. Anywhere else every wall must be built from faces.
        let unexpected: Vec<&String> = fallbacks
            .iter()
            .filter(|f| !f.contains("170") && !f.contains("both ends 150"))
            .collect();
        assert!(
            unexpected.is_empty(),
            "walls built by booleans, not faces: {unexpected:?}"
        );
    }
}
