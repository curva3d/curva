//! Doors in walls (spec `docs/specs/opo-walls-and-doors.md` §3): each door evaluated against its
//! wall, its opening cut by OPO, and its solids built once in its own frame and placed, mirrored
//! for hinge and swing by Curva until OPO does (spec decision 4, opo-format/opo#48).

use crate::convert::{self, MM, Report};
use crate::kinds;
use crate::library_versions;
use crate::walls::{Built, WallError, built_in, failed, fingerprint};
use crate::windows::{self, Kind, WINDOW_TYPE, window_type};
use curva_document::plan::PlanRole;
use curva_kernel::{Body, Curve};
use opo_engine::{Body as OpoBody, Evaluated, Library, NurbsCurve, Object, Profile, Scene};
use serde_json::Map;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// The built-in single swing door (see `assets/README.md`).
const DOOR_OBJECT: &[u8] = include_bytes!("../assets/door-single-swing/object.ifcx");

/// The key the built-in door type goes by in a document.
pub const DOOR_TYPE: &str = "door-single-swing";

/// The built-in door type's file, as a document keeps it.
#[must_use]
pub fn door_type_file() -> &'static [u8] {
    DOOR_OBJECT
}

/// Whether objects of this type stand in a wall's opening.
#[must_use]
pub fn is_opening(opo_type: &str) -> bool {
    opo_type == DOOR_TYPE || opo_type == WINDOW_TYPE
}

/// The built-in door type, loaded once.
pub(crate) fn door_type() -> Result<&'static (Library, Object), WallError> {
    static DOOR: OnceLock<(Library, Object)> = OnceLock::new();
    crate::walls::cached(&DOOR, || built_in(DOOR_TYPE, DOOR_OBJECT))
}

/// The door object of the newest library version, built beside the bundled one.
const DOOR_OBJECT_CURRENT: &[u8] = include_bytes!("../assets/door-single-swing-0.11.1/object.ifcx");

/// The newest door type, loaded once. Objects built with the newest version use it.
pub(crate) fn door_type_current() -> Result<&'static (Library, Object), WallError> {
    static DOOR_CURRENT: OnceLock<(Library, Object)> = OnceLock::new();
    crate::walls::cached(&DOOR_CURRENT, || {
        built_in("door-single-swing-0.11.1", DOOR_OBJECT_CURRENT)
    })
}

/// A door in one of the walls.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DoorPlacement {
    /// Which wall: the straight pieces of all runs counted in order, from 0.
    pub wall: usize,
    /// How far the middle of the door is from the start of its piece, as drawn, in millimetres.
    pub at: f64,
    /// Hinges on the other jamb.
    pub hinge_flipped: bool,
    /// Opens to the other side of the wall.
    pub swing_flipped: bool,
    /// Its own size, in millimetres: nominal width and height, the type's (900 by 2100) when
    /// `None`.
    pub size: DoorSize,
}

/// A door's or window's size in millimetres, each the type's when `None`, and what else its object
/// keeps: every value besides its size (`choices`, as stored, so any input an object declares goes
/// through to the engine), and the library version it was built with (`version`, `None` for an
/// object saved before versions).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DoorSize {
    /// Nominal width.
    pub width: Option<f64>,
    /// Nominal height.
    pub height: Option<f64>,
    /// A door, or a window and what else is set for it.
    pub kind: Kind,
    /// The object of a door whose kind is not the single swing (for example `door-double-swing`), as the
    /// Kind option picked it; `None` for the single swing door.
    pub opo_type: Option<String>,
    /// The values other than the size and the version, as stored.
    pub choices: Map<String, serde_json::Value>,
    /// The library version the object was built with, when it says so.
    pub version: Option<String>,
}

/// The names the door type gives its nominal width and height (metres).
const NOMINAL: [&str; 2] = ["nominal_width", "nominal_height"];

/// The width, in millimetres, of the opening `size` makes: its own when it sets one, otherwise its
/// type's default (from the object's own parameters), and the built-in type's when the type cannot
/// be read. The fit check uses it to know how much room on the wall the opening needs.
#[must_use]
pub fn nominal_width_mm(size: &DoorSize) -> f64 {
    if let Some(width) = size.width {
        return width;
    }
    let is_window = matches!(size.kind, Kind::Window(_));
    let opo_type = size.opo_type.as_deref().unwrap_or(if is_window {
        windows::WINDOW_TYPE
    } else {
        DOOR_TYPE
    });
    let current = size.version.as_deref() == Some(library_versions::CURRENT);
    let loaded = if opo_type == DOOR_TYPE {
        if current {
            door_type_current()
        } else {
            door_type()
        }
    } else if opo_type == windows::WINDOW_TYPE {
        if current {
            windows::window_type_current()
        } else {
            windows::window_type()
        }
    } else {
        kinds::kind_object(opo_type)
    };
    let name = if is_window { "width" } else { NOMINAL[0] };
    let fallback = if is_window {
        windows::FIT_WIDTH_MM
    } else {
        FIT_WIDTH_MM
    };
    loaded
        .ok()
        .and_then(|(_, object)| {
            object
                .parameters()
                .into_iter()
                .find(|parameter| parameter.name == name)
                .and_then(|parameter| parameter.default.as_f64())
        })
        .map_or(fallback, |metres| metres * MM)
}

/// Whether OPO's words say an opening does not fit its wall: its ends lie off the path, it is wider
/// than the wall or an arc allows, it overlaps another opening, or it runs past the end of an arc.
/// Matched on OPO's own wording (`opo-recipe`'s `chord.rs`), kept here until OPO gives such a
/// refusal a kind of its own.
#[must_use]
pub(crate) fn opening_refusal(text: &str) -> bool {
    [
        "does not fit on its wall",
        "is off its wall",
        "an opening needs a width above zero",
        "an opening reaches past",
        "two openings overlap",
    ]
    .iter()
    .any(|fragment| text.contains(fragment))
}

/// The values an object keeps besides its nominal size and its version.
pub(crate) fn kept(values: &Map<String, serde_json::Value>) -> Map<String, serde_json::Value> {
    values
        .iter()
        .filter(|(name, _)| {
            !NOMINAL.contains(&name.as_str()) && name.as_str() != library_versions::VERSION_KEY
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

/// The library version an object's values say it was built with.
pub(crate) fn version_of(values: &Map<String, serde_json::Value>) -> Option<String> {
    values
        .get(library_versions::VERSION_KEY)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

impl DoorSize {
    /// The size a door object's values give (metres), the type's for any it lacks.
    #[must_use]
    pub fn from_values(values: &Map<String, serde_json::Value>) -> Self {
        let get = |name: &str| {
            values
                .get(name)
                .and_then(serde_json::Value::as_f64)
                .map(|m| m * MM)
        };
        Self {
            width: get(NOMINAL[0]),
            height: get(NOMINAL[1]),
            kind: Kind::Door,
            opo_type: None,
            choices: kept(values),
            version: version_of(values),
        }
    }

    /// The size the values of an object of type `opo_type` give: a door's or a window's.
    #[must_use]
    pub fn of(opo_type: &str, values: &Map<String, serde_json::Value>) -> Self {
        if kinds::is_window_type(opo_type) {
            let mut size = windows::size_from_values(values);
            size.opo_type = (opo_type != WINDOW_TYPE).then(|| opo_type.to_owned());
            size
        } else {
            // A door of another kind keeps its object, so it is built from that kind's file.
            let mut size = Self::from_values(values);
            size.opo_type = (opo_type != DOOR_TYPE).then(|| opo_type.to_owned());
            size
        }
    }

    /// The values a door object keeps for this size (metres): only those given.
    #[must_use]
    pub fn values(&self) -> Map<String, serde_json::Value> {
        let mut values = if let Kind::Window(window) = self.kind {
            window.values(self.width, self.height)
        } else {
            let mut values = Map::new();
            for (name, mm) in NOMINAL.iter().zip([self.width, self.height]) {
                if let Some(mm) = mm {
                    values.insert((*name).to_owned(), serde_json::json!(mm / MM));
                }
            }
            values
        };
        values.extend(self.choices.iter().map(|(n, v)| (n.clone(), v.clone())));
        if let Some(version) = &self.version {
            values.insert(
                library_versions::VERSION_KEY.to_owned(),
                serde_json::json!(version),
            );
        }
        values
    }
}

impl DoorPlacement {
    fn values(&self) -> Map<String, serde_json::Value> {
        self.size.values()
    }
}

/// Every control point of a solid.
pub(crate) fn body_points(b: &OpoBody, out: &mut Vec<[f64; 3]>) {
    match b {
        OpoBody::Extrusion { outer, holes, .. } => {
            for l in std::iter::once(outer).chain(holes) {
                for c in &l.0 {
                    out.extend(&c.points);
                }
            }
        }
        OpoBody::Revolution { .. } => {}
        OpoBody::Loft { sections } => {
            for section in sections {
                out.extend(section.iter().copied());
            }
        }
        OpoBody::Face { outer, holes } => {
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
        _ => {}
    }
}

/// Every control point of a solid before anything is cut from it: a wall's faces without the
/// openings, which need not be centred on it.
fn uncut_points(b: &OpoBody, out: &mut Vec<[f64; 3]>) {
    match b {
        OpoBody::Difference { from, .. } => uncut_points(from, out),
        OpoBody::Union { of } => of.iter().for_each(|p| uncut_points(p, out)),
        OpoBody::Extrusion { .. } | OpoBody::Loft { .. } | OpoBody::Face { .. } => {
            body_points(b, out);
        }
        OpoBody::Revolution { .. } => {}
        _ => {}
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

/// A door evaluated and ready to place: its wall in the scene, where OPO inserts it, and its
/// middle and direction along the wall (metres).
pub(crate) struct Placed {
    /// Its wall in the scene.
    pub(crate) wall: usize,
    /// OPO's insertion distance along the wall's path.
    pub(crate) insertion: f64,
    centre: [f64; 2],
    along: [f64; 2],
}

/// Each piece as doors count them: its wall in the scene, its ends as drawn (metres) and whether
/// its path runs the other way (flipped), or `None` for a piece too short to be a wall.
pub(crate) type Counted = Vec<Option<(usize, [f64; 2], [f64; 2], bool)>>;

/// The doors evaluated against their walls, placed so their middle is at `at` along the drawn
/// line.
pub(crate) fn evaluate(
    doors: &[DoorPlacement],
    counted: &Counted,
    walls: &[Evaluated<'_>],
) -> Result<(Vec<Evaluated<'static>>, Vec<Placed>), WallError> {
    let mut objects = Vec::new();
    let mut placed = Vec::new();
    for door in doors {
        let Some(Some((wall, a, b, flip))) = counted.get(door.wall).copied() else {
            return Err(WallError::new(format!(
                "a door names wall {}, which is not drawn",
                door.wall
            )));
        };
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let along = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        let at = door.at / MM;
        let centre = [a[0] + along[0] * at, a[1] + along[1] * at];
        let host = walls[wall].provides().map_err(failed)?;
        let opo_type = match (&door.size.kind, door.size.opo_type.as_deref()) {
            (Kind::Door, Some(kind)) => kind,
            (Kind::Door, None) => DOOR_TYPE,
            (Kind::Window(_), Some(kind)) => kind,
            (Kind::Window(_), None) => WINDOW_TYPE,
        };
        let mut values = door.values();
        library_versions::keep_old_meaning(opo_type, &mut values);
        // An object built with the newest library version uses that version's object; any other
        // (saved before versions) keeps the object it was drawn with.
        let current = door.size.version.as_deref() == Some(library_versions::CURRENT);
        let (library, object) = match (&door.size.kind, current, door.size.opo_type.as_deref()) {
            (Kind::Door, _, Some(kind)) => kinds::kind_object(kind)?,
            (Kind::Door, true, None) => door_type_current()?,
            (Kind::Door, false, None) => door_type()?,
            (Kind::Window(_), _, Some(kind)) => kinds::kind_object(kind)?,
            (Kind::Window(_), true, _) => windows::window_type_current()?,
            (Kind::Window(_), false, _) => window_type()?,
        };
        let d = object
            .evaluate(library, &values, &Map::new(), Some(&host))
            .map_err(failed)?;
        // The door's own middle across its width, from its opening.
        let mut local = Vec::new();
        if let Some(void) = d.void().map_err(failed)? {
            body_points(&void, &mut local);
        }
        let mid = middle(&local, [0.0, 0.0], [1.0, 0.0]);
        let from_start = if flip { length - at } else { at };
        placed.push(Placed {
            wall,
            insertion: from_start - mid,
            centre,
            along,
        });
        objects.push(d);
    }
    Ok((objects, placed))
}

/// The scene's doors added to `built`, each wall standing at its base height (millimetres).
pub(crate) fn add(
    scene: &Scene,
    placed: &[Placed],
    doors: &[DoorPlacement],
    bases: &[f64],
    lifts: &[f64],
    built: &mut Built,
) -> Result<(), WallError> {
    for ((object, p), door) in scene.objects.iter().zip(placed).zip(doors) {
        // The door's own frame: origin at the middle of its opening on the wall's centre line
        // (halfway between the wall's faces), x along the wall, y to the wall's left. Not the
        // middle of the door's own depth: handles and casings stand out unevenly, and a swing
        // flipped about that would leave the frame off the wall's faces. Doors that are the same
        // in their frame share one Curva copy, built once (#989).
        let mut world = Vec::new();
        if let Some(wall) = scene.walls.get(p.wall) {
            uncut_points(&wall.body, &mut world);
        }
        let across = [-p.along[1], p.along[0]];
        let depth = middle(&world, p.centre, across);
        let origin = [
            p.centre[0] + across[0] * depth,
            p.centre[1] + across[1] * depth,
        ];
        let copy = door_copy(object, origin, p.along, &mut built.report)?;
        built.placed.push(PlacedDoor {
            kind: if matches!(door.size.kind, Kind::Window(_)) {
                "window"
            } else {
                "door"
            },
            copy: Arc::clone(&copy),
            depth: depth * MM,
            lift: lifts[p.wall],
            hinge_flipped: door.hinge_flipped,
            swing_flipped: door.swing_flipped,
        });
        // Into place, mirrored in the frame for hinge (x) and swing (y): Curva does this until
        // OPO does (spec decision 4, opo-format/opo#48).
        let place = placement(
            p.along,
            origin,
            door.hinge_flipped,
            door.swing_flipped,
            bases[p.wall] + lifts[p.wall],
        );
        for b in &copy.solids {
            built.doors.push(b.transformed(place).map_err(failed)?);
        }
        for c in &copy.symbols {
            built.symbols.push(c.mapped_affine(place).map_err(failed)?);
        }
    }
    Ok(())
}

/// The matrix that puts a door from its own frame into the model: mirrored for the hinge (x) and
/// the swing (y), turned to the wall's direction `along`, its origin on the wall's centre line
/// (metres, scaled to millimetres) and `base` millimetres high (base plus lift). Curva does the
/// mirroring until OPO does (spec decision 4, opo-format/opo#48).
#[must_use]
pub(crate) fn placement(
    along: [f64; 2],
    origin: [f64; 2],
    hinge_flipped: bool,
    swing_flipped: bool,
    base: f64,
) -> [[f64; 4]; 4] {
    let across = [-along[1], along[0]];
    let sx = if hinge_flipped { -1.0 } else { 1.0 };
    let sy = if swing_flipped { -1.0 } else { 1.0 };
    [
        [along[0] * sx, along[1] * sx, 0.0, 0.0],
        [across[0] * sy, across[1] * sy, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [origin[0] * MM, origin[1] * MM, base, 1.0],
    ]
}

/// A door built once in its own frame, in millimetres.
#[derive(Debug)]
pub(crate) struct DoorCopy {
    /// A fingerprint of what it was built from, the same for doors alike.
    pub(crate) key: u64,
    pub(crate) solids: Vec<Body>,
    pub(crate) symbols: Vec<Curve>,
    /// Its plan data at medium detail (#987).
    pub(crate) plan: DoorPlan,
}

/// A door's plan data at medium detail, in its frame in millimetres.
#[derive(Clone, Debug, Default)]
pub(crate) struct DoorPlan {
    /// Its plan lines, with their roles: the jambs (cut) and the swing.
    pub(crate) curves: Vec<(Curve, PlanRole)>,
    /// Its plan areas, the open leaf, as closed loops.
    pub(crate) areas: Vec<Vec<Curve>>,
    /// The material of the open leaf: the leaf part's material key, if it has one.
    pub(crate) leaf_material: Option<String>,
    /// Its parts drawn in plan at medium: name, category, and the index of its solid among the
    /// copy's solids. A frame is left out: its jambs are drawn as plan lines, so it is not cut
    /// again.
    pub(crate) parts: Vec<(String, String, usize)>,
}

/// A door as built in its wall: its copy, and how far its frame's origin (the middle of the
/// door's depth) lies to the left of the wall's path, in millimetres.
#[derive(Clone, Debug)]
pub(crate) struct PlacedDoor {
    /// What the opening is, for its copy's name and key: `door` or `window`.
    pub(crate) kind: &'static str,
    pub(crate) copy: Arc<DoorCopy>,
    pub(crate) depth: f64,
    /// The wall's base_offset, in millimetres: the door stands with its wall.
    pub(crate) lift: f64,
    /// The hinge and swing flips, as the door was placed: the drawn copy mirrors with them.
    pub(crate) hinge_flipped: bool,
    pub(crate) swing_flipped: bool,
}

/// Copies kept between builds, so a preview redrawn many times, or many doors alike, build each
/// door once. Emptied when it grows past this many.
const MOST_COPIES: usize = 256;

/// The door's Curva copy in its frame at `origin` facing `along` (metres), from the kept ones
/// when the same door was built before.
fn door_copy(
    object: &opo_engine::SceneObject,
    origin: [f64; 2],
    along: [f64; 2],
    report: &mut Report,
) -> Result<Arc<DoorCopy>, WallError> {
    static COPIES: OnceLock<Mutex<HashMap<String, Arc<DoorCopy>>>> = OnceLock::new();
    let across = [-along[1], along[0]];
    // World to frame, rounded to a micrometre so doors in walls at other angles key the same: OPO
    // works out wall joins in single precision (spec §6 point 7), a few tenths of a micrometre.
    // Adding 0 turns -0 into 0, which would otherwise key apart.
    let round = |v: f64| (v * 1e6).round() / 1e6 + 0.0;
    let turn = move |dx: f64, dy: f64, z: f64| {
        [
            round(dx * along[0] + dy * along[1]),
            round(dx * across[0] + dy * across[1]),
            round(z),
        ]
    };
    let local = move |q: [f64; 3]| turn(q[0] - origin[0], q[1] - origin[1], q[2]);
    let parts: Vec<OpoBody> = object
        .parts
        .iter()
        .map(|p| in_frame(&p.body, &local, &|d: [f64; 3]| turn(d[0], d[1], d[2])))
        .collect();
    let curves: Vec<_> = object
        .symbols
        .iter()
        .flat_map(|s| &s.curves)
        .map(|c| c.mapped(&local))
        .collect();
    // Areas in the plan (the open leaf at medium and high detail), in the frame (#987).
    let areas: Vec<Profile> = object
        .symbols
        .iter()
        .filter_map(|s| s.area.as_ref())
        .map(|a| area_in_frame(a, &local))
        .collect();
    let (part_meta, symbol_roles) = plan_inputs(object);
    let key = serde_json::to_string(&(&parts, &curves, &areas, &part_meta, &symbol_roles))
        .map_err(failed)?;
    let copies = COPIES.get_or_init(Mutex::default);
    if let Some(copy) = copies.lock().map_err(failed)?.get(&key) {
        report.reused += 1;
        return Ok(Arc::clone(copy));
    }
    let copy = Arc::new(build_copy(
        fingerprint(key.as_bytes()),
        Inputs {
            parts: &parts,
            part_meta: &part_meta,
            curves: &curves,
            areas: &areas,
            symbol_roles: &symbol_roles,
        },
        report,
    )?);
    let mut kept = copies.lock().map_err(failed)?;
    if kept.len() >= MOST_COPIES {
        kept.clear();
    }
    kept.insert(key, Arc::clone(&copy));
    Ok(copy)
}

/// A door's part and symbol metadata, the plan's inputs (#987).
fn plan_inputs(object: &opo_engine::SceneObject) -> (Vec<PartMeta>, Vec<SymbolRole>) {
    let part_meta = object
        .parts
        .iter()
        .map(|p| {
            (
                p.part.clone(),
                p.category.as_ref().map(|c| format!("{c:?}").to_lowercase()),
                p.material.clone(),
            )
        })
        .collect();
    let symbol_roles = object
        .symbols
        .iter()
        .flat_map(|s| {
            s.curves
                .iter()
                .map(move |_| (s.class.clone(), s.role.clone()))
        })
        .collect();
    (part_meta, symbol_roles)
}

/// A part's name, OPO category and material key.
type PartMeta = (Option<String>, Option<String>, Option<String>);

/// A symbol's line class and role.
type SymbolRole = (Option<String>, Option<String>);

/// What a door copy is built of, in its frame.
struct Inputs<'a> {
    parts: &'a [OpoBody],
    part_meta: &'a [PartMeta],
    curves: &'a [NurbsCurve],
    areas: &'a [Profile],
    symbol_roles: &'a [SymbolRole],
}

/// The door's solids, plan lines and plan data, built once in its frame.
fn build_copy(key: u64, input: Inputs<'_>, report: &mut Report) -> Result<DoorCopy, WallError> {
    let mut solids = Vec::new();
    let mut plan_parts = Vec::new();
    for (part, (name, category, _)) in input.parts.iter().zip(input.part_meta) {
        if let Some(b) = convert::body(part, report).map_err(failed)? {
            let category = category.clone().unwrap_or_default();
            // A frame is left out of the plan's parts: its jambs are the plan's own lines.
            if category != "frame" {
                plan_parts.push((name.clone().unwrap_or_default(), category, solids.len()));
            }
            solids.push(b);
        }
    }
    let plan_curves: Vec<(Curve, PlanRole)> = input
        .curves
        .iter()
        .map(convert::curve)
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?
        .into_iter()
        .zip(input.symbol_roles)
        .map(|(c, (_, role))| {
            let role = if role.as_deref() == Some("swing") {
                PlanRole::Swing
            } else {
                PlanRole::Cut
            };
            (c, role)
        })
        .collect();
    let mut symbols: Vec<Curve> = plan_curves.iter().map(|(c, _)| c.clone()).collect();
    symbols.extend(input.areas.iter().flat_map(convert::hatch_loops));
    let plan = DoorPlan {
        curves: plan_curves,
        areas: input.areas.iter().map(convert::hatch_loops).collect(),
        leaf_material: material_of(input.part_meta, "leaf"),
        parts: plan_parts,
    };
    Ok(DoorCopy {
        key,
        solids,
        symbols,
        plan,
    })
}

/// A plan area in another frame.
fn area_in_frame(a: &Profile, point: &impl Fn([f64; 3]) -> [f64; 3]) -> Profile {
    match a {
        Profile::Area { outer, holes } => Profile::Area {
            outer: outer.mapped(point),
            holes: holes.iter().map(|h| h.mapped(point)).collect(),
        },
        Profile::Union { of } => Profile::Union {
            of: of.iter().map(|p| area_in_frame(p, point)).collect(),
        },
        Profile::Difference { from, minus } => Profile::Difference {
            from: Box::new(area_in_frame(from, point)),
            minus: minus.iter().map(|p| area_in_frame(p, point)).collect(),
        },
    }
}

/// A solid in another frame: points by `point`, extrusion directions by `vector` (OPO's own
/// `mapped` moves directions as points, which brings back rounding a key must not see).
fn in_frame(
    b: &OpoBody,
    point: &impl Fn([f64; 3]) -> [f64; 3],
    vector: &impl Fn([f64; 3]) -> [f64; 3],
) -> OpoBody {
    match b {
        OpoBody::Extrusion {
            outer,
            holes,
            direction,
        } => OpoBody::Extrusion {
            outer: outer.mapped(point),
            holes: holes.iter().map(|h| h.mapped(point)).collect(),
            direction: vector(*direction),
        },
        OpoBody::Revolution { .. } => b.clone(),
        OpoBody::Union { of } => OpoBody::Union {
            of: of.iter().map(|p| in_frame(p, point, vector)).collect(),
        },
        OpoBody::Difference { from, minus } => OpoBody::Difference {
            from: Box::new(in_frame(from, point, vector)),
            minus: minus.iter().map(|p| in_frame(p, point, vector)).collect(),
        },
        OpoBody::Loft { sections } => OpoBody::Loft {
            sections: sections
                .iter()
                .map(|s| s.iter().map(|p| point(*p)).collect())
                .collect(),
        },
        OpoBody::Face { outer, holes } => OpoBody::Face {
            outer: outer.mapped(point),
            holes: holes.iter().map(|h| h.mapped(point)).collect(),
        },
        _ => b.clone(),
    }
}

/// The material key of the first part of a category, if it has one.
fn material_of(
    parts: &[(Option<String>, Option<String>, Option<String>)],
    category: &str,
) -> Option<String> {
    parts
        .iter()
        .find(|(_, c, _)| c.as_deref() == Some(category))
        .and_then(|(_, _, material)| material.clone())
}

/// A door's nominal width when it has none, in mm: the width the fit check takes.
pub const FIT_WIDTH_MM: f64 = 900.0;

/// The tolerance the fit check allows at each end, in the model's unit.
pub(crate) const FIT_TOLERANCE: f64 = 1e-6;

/// The doors hosted by `wall` that do not fit `path`, the wall's path in the model's unit: a door's
/// opening (its nominal width, or [`FIT_WIDTH_MM`]) must lie within the path's two ends. `unit` is
/// the model's millimetres per unit. The check the WallSetPath command makes, so the two agree.
#[must_use]
pub fn doors_not_fitting(
    doc: &curva_document::Document,
    wall: u64,
    path: &[curva_kernel::Point],
    unit: f64,
) -> Vec<u64> {
    let length: f64 = path
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum();
    doc.hosted_by(wall)
        .into_iter()
        .filter(|&door| {
            let Some(object) = doc.opo_object(door) else {
                return false;
            };
            let Some(host) = object.host else {
                return false;
            };
            let fallback = match object.opo_type.as_str() {
                DOOR_TYPE => FIT_WIDTH_MM,
                WINDOW_TYPE => windows::FIT_WIDTH_MM,
                _ => return false,
            };
            let size = DoorSize::of(&object.opo_type, &object.values);
            let width = size.width.unwrap_or(fallback);
            let half = width / unit / 2.0;
            host.distance - half < -FIT_TOLERANCE || host.distance + half > length + FIT_TOLERANCE
        })
        .collect()
}
