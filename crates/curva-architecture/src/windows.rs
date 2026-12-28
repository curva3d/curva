//! Windows in walls (spec `docs/specs/windows.md`): OPO's casement window, built in.

use crate::convert::MM;
use crate::doors::DoorSize;
use crate::walls::{WallError, built_in, cached};
use opo_engine::{Library, Object};
use serde_json::{Map, Value, json};
use std::sync::OnceLock;

/// The window objects' OPO type.
pub const WINDOW_TYPE: &str = "window-casement";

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

/// The size a window object's values give.
pub(crate) fn size_from_values(values: &Map<String, Value>) -> DoorSize {
    let length = |name: &str| values.get(name).and_then(Value::as_f64).map(|m| m * MM);
    let panels = values.get("panels").and_then(Value::as_u64);
    let first = values.get("panel_1_operation").and_then(Value::as_str);
    let opens = first.map(|operation| match operation {
        "fixed" => Opens::Fixed,
        "side_left" | "side_right" => Opens::Side,
        _ => Opens::TiltTurn,
    });
    DoorSize {
        opo_type: None,
        width: length("width"),
        height: length("height"),
        kind: Kind::Window(Window {
            sill: length("sill_height"),
            panels: panels.and_then(|p| u8::try_from(p).ok()),
            opens,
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
                opo_type: None,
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
