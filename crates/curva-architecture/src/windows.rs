//! Windows in walls (spec `docs/specs/windows.md`): OPO's casement window, built in. Its panels
//! can also slide, hang from the top (awning) or tilt in at the top (hopper), as the casement
//! object allows. An opening with no window in it (spec `docs/specs/openings.md`) is the same
//! object's void and nothing else.

use crate::convert::MM;
use crate::doors::DoorSize;
use crate::walls::{WallError, built_in, cached};
use opo_engine::{Library, Object};
use serde_json::{Map, Value, json};
use std::sync::OnceLock;

/// The window objects' OPO type.
pub const WINDOW_TYPE: &str = "window-casement";

/// The opening objects' OPO type: the library's `opening-niche`, which is only planned there, so
/// Curva gets its void from the casement window's object and draws no leaves.
pub const OPENING_TYPE: &str = "opening-niche";

/// The built-in casement window (see `assets/README.md`).
const WINDOW_OBJECT: &[u8] = include_bytes!("../assets/window-casement/object.ifcx");

/// The window object of the newest library version, built beside the bundled one.
const WINDOW_OBJECT_CURRENT: &[u8] = include_bytes!("../assets/window-casement-0.11.1/object.ifcx");

/// What an opening in a wall is for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    /// A door.
    #[default]
    Door,
    /// A window.
    Window(Window),
    /// A void with nothing in it: only its width, height and sill are used.
    Opening(Window),
}

/// What a window sets besides its width and height, each the type's own when `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Window {
    /// How far its bottom is above the wall's base, in millimetres.
    pub sill: Option<f64>,
    /// How many panels side by side, 1 to 3.
    pub panels: Option<u8>,
    /// How its panels open.
    pub opens: Option<Opens>,
    /// How far its frame stands from the wall's centre, in millimetres, positive to the left of
    /// the wall's path: the alignment in the wall (interior, centre, exterior).
    pub offset: Option<f64>,
}

/// How a window's panels open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opens {
    /// They do not open.
    Fixed,
    /// Hung at the side.
    Side,
    /// Tilting at the top or turning at the side.
    TiltTurn,
    /// Sliding sideways, the first panel to the left and the second to the right.
    Sliding,
    /// Hung at the top, swinging out at the bottom (an awning window).
    Awning,
    /// Hung at the bottom, tilting in at the top (a hopper window).
    Hopper,
}

impl Opens {
    /// OPO's operation for the panel at `index`, hung on the left for the first panel and on
    /// the right for the second, so that two open from the middle.
    fn operation(self, index: u8) -> &'static str {
        match (self, index % 2) {
            (Self::Fixed, _) => "fixed",
            (Self::Side, 0) => "side_left",
            (Self::Side, _) => "side_right",
            (Self::TiltTurn, 0) => "tilt_turn_left",
            (Self::TiltTurn, _) => "tilt_turn_right",
            (Self::Sliding, 0) => "sliding_left",
            (Self::Sliding, _) => "sliding_right",
            (Self::Awning, _) => "top_hung",
            (Self::Hopper, _) => "tilt",
        }
    }

    /// The way of opening a panel's OPO operation is.
    fn of_operation(operation: &str) -> Self {
        match operation {
            "fixed" => Self::Fixed,
            "side_left" | "side_right" => Self::Side,
            "sliding_left" | "sliding_right" => Self::Sliding,
            "top_hung" => Self::Awning,
            "tilt" => Self::Hopper,
            _ => Self::TiltTurn,
        }
    }
}

impl Window {
    /// The values a window object keeps (lengths in metres): only those given.
    pub(crate) fn values(&self, width: Option<f64>, height: Option<f64>) -> Map<String, Value> {
        let mut values = Map::new();
        let lengths = [
            ("width", width),
            ("height", height),
            ("sill_height", self.sill),
            ("reveal_offset", self.offset),
        ];
        for (name, mm) in lengths {
            if let Some(mm) = mm {
                values.insert(name.to_owned(), json!(mm / MM));
            }
        }
        if let Some(panels) = self.panels {
            values.insert("panels".to_owned(), json!(panels));
        }
        if let Some(opens) = self.opens {
            for index in 0..3 {
                let name = format!("panel_{}_operation", index + 1);
                values.insert(name, json!(opens.operation(index)));
            }
        }
        values
    }
}

/// The width the fit check takes for a window with none of its own, in mm: the type's.
pub const FIT_WIDTH_MM: f64 = 1200.0;

/// The window a window object's values give.
fn window_from_values(values: &Map<String, Value>) -> Window {
    let length = |name: &str| values.get(name).and_then(Value::as_f64).map(|m| m * MM);
    let panels = values.get("panels").and_then(Value::as_u64);
    let first = values.get("panel_1_operation").and_then(Value::as_str);
    Window {
        sill: length("sill_height"),
        panels: panels.and_then(|p| u8::try_from(p).ok()),
        opens: first.map(Opens::of_operation),
        offset: length("reveal_offset"),
    }
}

/// The size a window object's values give.
pub(crate) fn size_from_values(values: &Map<String, Value>) -> DoorSize {
    let length = |name: &str| values.get(name).and_then(Value::as_f64).map(|m| m * MM);
    DoorSize {
        width: length("width"),
        height: length("height"),
        kind: Kind::Window(window_from_values(values)),
        choices: crate::doors::kept(values),
        version: crate::doors::version_of(values),
    }
}

/// The size an opening object's values give: its width, height and sill only.
pub(crate) fn opening_from_values(values: &Map<String, Value>) -> DoorSize {
    let length = |name: &str| values.get(name).and_then(Value::as_f64).map(|m| m * MM);
    DoorSize {
        width: length("width"),
        height: length("height"),
        kind: Kind::Opening(Window {
            sill: length("sill_height"),
            ..Window::default()
        }),
        choices: crate::doors::kept(values),
        version: crate::doors::version_of(values),
    }
}

/// The built-in window type's file, as a document keeps it.
#[must_use]
pub fn window_type_file() -> &'static [u8] {
    WINDOW_OBJECT
}
/// The built-in window type, loaded once.
pub(crate) fn window_type() -> Result<&'static (Library, Object), WallError> {
    static WINDOW: OnceLock<(Library, Object)> = OnceLock::new();
    cached(&WINDOW, || built_in(WINDOW_TYPE, WINDOW_OBJECT))
}

/// The newest window type, loaded once. Objects built with the newest version use it.
pub(crate) fn window_type_current() -> Result<&'static (Library, Object), WallError> {
    static WINDOW_CURRENT: OnceLock<(Library, Object)> = OnceLock::new();
    cached(&WINDOW_CURRENT, || {
        built_in("window-casement-0.11.1", WINDOW_OBJECT_CURRENT)
    })
}

/// Sets the sill of a window's or opening's values (millimetres above the wall's base).
pub fn set_sill(values: &mut Map<String, Value>, sill: f64) {
    values.insert("sill_height".to_owned(), json!(sill / MM));
}

/// How thick a wall is, in millimetres, from its values: its layers added up; `None` when it
/// has none of its own.
#[must_use]
pub fn layers_thickness(values: &Map<String, Value>) -> Option<f64> {
    let total: f64 = values
        .get("layers")?
        .as_array()?
        .iter()
        .filter_map(|layer| layer.get("thickness").and_then(Value::as_f64))
        .sum();
    (total > 0.0).then_some(total * MM)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::doors::body_points;
    use crate::walls::wall_type;
    use serde_json::{Map, json};

    #[test]
    fn the_window_cuts_its_opening_and_builds_in_a_wall() {
        let (wall_library, wall) = wall_type().expect("the wall type");
        let mut inputs = Map::new();
        inputs.insert("path".into(), json!([[0.0, 0.0], [5.0, 0.0]]));
        let wall = wall
            .evaluate(wall_library, &Map::new(), &inputs, None)
            .expect("the wall evaluates");
        let (library, window) = window_type().expect("the window type");
        let host = wall.provides().expect("the wall hosts");
        let window = window
            .evaluate(library, &Map::new(), &Map::new(), Some(&host))
            .expect("the window evaluates");
        let mut points = Vec::new();
        let void = window.void().expect("a void").expect("an opening");
        body_points(&void, &mut points);
        let span = |axis: usize| {
            let values = points.iter().map(|p| p[axis]);
            let low = values.clone().fold(f64::INFINITY, f64::min);
            (low, values.fold(f64::NEG_INFINITY, f64::max))
        };
        // OPO's own defaults: 1.2 by 1.35 m, its bottom 0.9 above the wall's base.
        let (x, z) = (span(0), span(2));
        assert!((x.1 - x.0 - 1.2).abs() < 1e-3, "width {x:?}");
        assert!((z.0 - 0.9).abs() < 1e-3, "sill {z:?}");
        assert!((z.1 - 2.25).abs() < 1e-3, "head {z:?}");
    }
}

#[cfg(test)]
mod in_walls {
    use super::*;
    use crate::doors::DoorPlacement;
    use crate::walls::WALL_TYPE;
    use crate::walls::{Detail, WallSettings, build_runs};
    use curva_document::Document;
    use curva_document::opo::{Host, OpoObject, PATH};

    #[test]
    fn a_window_in_a_built_wall_cuts_it_and_has_solids_and_plan_lines() {
        let run = (
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
            WallSettings::default(),
            Map::new(),
        );
        let window = DoorPlacement {
            at: 2500.0,
            size: DoorSize {
                kind: Kind::Window(Window::default()),
                ..DoorSize::default()
            },
            ..DoorPlacement::default()
        };
        let volume = |windows: &[DoorPlacement]| {
            let built =
                build_runs(std::slice::from_ref(&run), windows, Detail::Medium).expect("builds");
            let walls: f64 = built.solids.iter().filter_map(|s| s.volume().ok()).sum();
            (walls, built)
        };
        let (solid, _) = volume(&[]);
        let (cut, built) = volume(&[window]);
        let opening = 1200.0 * 1350.0 * 230.0;
        assert!(
            (solid - cut - opening).abs() < 0.01 * opening,
            "cut {} of {opening}",
            solid - cut
        );
        assert!(!built.doors.is_empty(), "the window has no solids");
        assert!(!built.symbols.is_empty(), "the window has no plan lines");
    }

    #[test]
    fn a_window_object_in_a_document_is_built_with_its_wall() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let path = vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        let wall = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, path));
        let window = doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, 2500.0)));
        doc.refresh_history();
        assert!(doc.opo_object(window).and_then(|o| o.built).is_some());
    }
}

#[cfg(test)]
mod openings_and_types {
    use super::*;
    use crate::doors::DoorPlacement;
    use crate::walls::{Detail, WallSettings, build_runs};

    fn run() -> (Vec<[f64; 3]>, WallSettings, Map<String, Value>) {
        (
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
            WallSettings::default(),
            Map::new(),
        )
    }

    #[test]
    fn an_opening_cuts_its_wall_and_has_only_an_outline() {
        let opening = DoorPlacement {
            at: 2500.0,
            size: DoorSize {
                kind: Kind::Opening(Window::default()),
                ..DoorSize::default()
            },
            ..DoorPlacement::default()
        };
        let walls = [run()];
        let plain = build_runs(&walls, &[], Detail::Medium).expect("builds");
        let cut = build_runs(&walls, &[opening], Detail::Medium).expect("builds");
        let volume = |b: &crate::walls::Built| -> f64 {
            b.solids.iter().filter_map(|s| s.volume().ok()).sum()
        };
        let gone = volume(&plain) - volume(&cut);
        let hole = 1200.0 * 1350.0 * 230.0;
        assert!((gone - hole).abs() < 0.01 * hole, "cut {gone} of {hole}");
        assert!(cut.doors.is_empty(), "an opening has no leaves or frame");
        assert!(!cut.symbols.is_empty(), "an opening has an outline to pick");
    }

    #[test]
    fn the_opening_keeps_its_size_and_sill_in_its_values() {
        let size = DoorSize {
            width: Some(1000.0),
            height: Some(2000.0),
            kind: Kind::Opening(Window {
                sill: Some(100.0),
                ..Window::default()
            }),
            ..DoorSize::default()
        };
        let values = size.values();
        assert_eq!(values["width"], 1.0);
        assert_eq!(values["sill_height"], 0.1);
        assert!(!values.contains_key("panel_1_operation"));
        assert_eq!(DoorSize::of(OPENING_TYPE, &values), size);
    }

    #[test]
    fn each_way_of_opening_is_kept_and_read_back() {
        for (opens, first) in [
            (Opens::Sliding, "sliding_left"),
            (Opens::Awning, "top_hung"),
            (Opens::Hopper, "tilt"),
            (Opens::Fixed, "fixed"),
        ] {
            let window = Window {
                opens: Some(opens),
                offset: Some(75.0),
                ..Window::default()
            };
            let values = window.values(None, None);
            assert_eq!(values["panel_1_operation"], first);
            assert_eq!(values["reveal_offset"], 0.075);
            let back = size_from_values(&values);
            assert_eq!(back.kind, Kind::Window(window));
        }
        let values = Window {
            opens: Some(Opens::Sliding),
            ..Window::default()
        }
        .values(None, None);
        assert_eq!(values["panel_2_operation"], "sliding_right");
    }

    #[test]
    fn a_sliding_awning_and_hopper_window_each_build_in_a_wall() {
        let walls = [run()];
        for opens in [Opens::Sliding, Opens::Awning, Opens::Hopper] {
            let window = DoorPlacement {
                at: 2500.0,
                size: DoorSize {
                    kind: Kind::Window(Window {
                        opens: Some(opens),
                        offset: Some(75.0),
                        ..Window::default()
                    }),
                    ..DoorSize::default()
                },
                ..DoorPlacement::default()
            };
            let built = build_runs(&walls, &[window], Detail::Medium).expect("builds");
            assert!(!built.doors.is_empty(), "{opens:?} has no solids");
        }
    }

    #[test]
    fn a_door_keeps_its_cut_depth() {
        let size = DoorSize::default().with_cut_depth(Some(115.0));
        let values = size.values();
        assert_eq!(values["cut_depth"], 0.115);
        assert_eq!(DoorSize::from_values(&values).values()["cut_depth"], 0.115);
    }
}
