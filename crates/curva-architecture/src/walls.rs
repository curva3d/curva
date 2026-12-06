//! Walls drawn in Curva, built by OPO (spec `docs/specs/opo-walls-and-doors.md` §3).
//!
//! This is the thin boundary the Wall command uses: it hands over the wall's corners and settings
//! and gets back Curva solids and layer hatches. Until walls are objects of their own in the model
//! (#988) the command adds these as plain shapes; once they are, the same build is what an OPO
//! object shows.

use crate::convert::{self, MM, Report};
use curva_kernel::{Body, Curve, Point};
use opo_engine::{Library, Object, build_scene};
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

/// The built-in wall type, loaded once. The OPO engine reads objects only from a folder (OPO
/// point: load from bytes), so it is written to a cache folder first.
fn wall_type() -> Result<&'static (Library, Object), WallError> {
    static WALL: OnceLock<Result<(Library, Object), WallError>> = OnceLock::new();
    WALL.get_or_init(|| {
        let root: PathBuf = std::env::temp_dir()
            .join(format!("curva-opo-{}", env!("CARGO_PKG_VERSION")))
            .join(format!("{:016x}", fingerprint(WALL_TEMPLATE)));
        let folder = root.join("IfcWall");
        let file = folder.join("object.ifcx");
        if std::fs::read(&file).ok().as_deref() != Some(WALL_TEMPLATE) {
            std::fs::create_dir_all(&folder).map_err(failed)?;
            std::fs::write(&file, WALL_TEMPLATE).map_err(failed)?;
        }
        let library = Library::new(&root);
        let wall = library.load(&folder).map_err(failed)?;
        Ok((library, wall))
    })
    .as_ref()
    .map_err(Clone::clone)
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
    for run in runs {
        let Some(first) = run.first() else { continue };
        for pair in run.windows(2) {
            let (mut a, mut b) = (pair[0], pair[1]);
            if (b[0] - a[0]).hypot(b[1] - a[1]) < 1.0 {
                continue;
            }
            if settings.flip {
                std::mem::swap(&mut a, &mut b);
            }
            pieces.push(json!([[a[0] / MM, a[1] / MM], [b[0] / MM, b[1] / MM]]));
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
    let scene = build_scene(&refs, &[], detail.lod()).map_err(failed)?;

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

    #[test]
    fn alignment_names() {
        assert_eq!(Alignment::named("leftface"), Some(Alignment::LeftFace));
        assert_eq!(Alignment::named("nowhere"), None);
    }
}
