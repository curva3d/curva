//! A window filling an opening: an `IfcWindow` with its type, as a door is written. The type lists
//! one `IfcWindowPanelProperties` per panel, which says how the panel opens.

use crate::step::{Arg, Writer};
use crate::{Ids, Opening, extruded_box, product_shape, relate_by_type};

/// The thickness of a window's pane and frame, as written, in millimetres.
const PANE: f64 = 70.0;

/// A window in an opening.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    /// Its name.
    pub name: String,
    /// How many panels it has side by side.
    pub panels: u8,
    /// How each panel opens (`IfcWindowPanelOperationEnum`), panel by panel from the left; a panel
    /// with none writes `NOTDEFINED`.
    pub operations: Vec<Option<&'static str>>,
}

impl Window {
    /// The `IfcWindowTypePartitioningEnum` of this many panels side by side.
    fn partitioning(&self) -> &'static str {
        match self.panels {
            1 => "SINGLE_PANEL",
            2 => "DOUBLE_PANEL_VERTICAL",
            3 => "TRIPLE_PANEL_VERTICAL",
            _ => "NOTDEFINED",
        }
    }

    /// The `IfcWindowPanelPositionEnum` of panel `index`, from the left, of this many.
    fn position(&self, index: u8) -> &'static str {
        match (self.panels, index) {
            (2, 0) | (3, 0) => "LEFT",
            (2, 1) => "RIGHT",
            (3, 1) => "MIDDLE",
            (3, 2) => "RIGHT",
            _ => "NOTDEFINED",
        }
    }
}

/// Writes the window as a pane as wide and high as the opening, centred on the wall's line, with a
/// window type of its own, which lists a panel property set for each panel.
pub(crate) fn write_window(
    w: &mut Writer,
    ids: &mut Ids,
    window: &Window,
    opening: &Opening,
    context: u32,
    placement: u32,
) -> u32 {
    let body = extruded_box(
        w,
        [opening.width / 2.0, 0.0],
        [opening.width, PANE],
        opening.height,
    );
    let shape = product_shape(w, context, body);
    let g = ids.next();
    let written = w.add(
        "IFCWINDOW",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text(window.name.clone()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            Arg::Ref(shape),
            Arg::Nil,
            Arg::Real(opening.height),
            Arg::Real(opening.width),
            Arg::Enum("WINDOW"),
            Arg::Enum(window.partitioning()),
            Arg::Nil,
        ],
    );
    let panels: Vec<Arg> = (0..window.panels)
        .map(|index| Arg::Ref(panel_properties(w, ids, window, index)))
        .collect();
    // The type's shared arguments are its 9 IfcTypeObject and IfcTypeProduct ones, of which the
    // sixth is HasPropertySets (the panels), then its own four.
    let g = ids.next();
    let window_type = w.add(
        "IFCWINDOWTYPE",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text(window.name.clone()),
            Arg::Nil,
            Arg::Nil,
            Arg::List(panels),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Enum("WINDOW"),
            Arg::Enum(window.partitioning()),
            Arg::Nil,
            Arg::Nil,
        ],
    );
    relate_by_type(w, ids, &[written], window_type);
    written
}

/// Writes one panel's `IfcWindowPanelProperties`: how it opens and where it stands.
fn panel_properties(w: &mut Writer, ids: &mut Ids, window: &Window, index: u8) -> u32 {
    let g = ids.next();
    w.add(
        "IFCWINDOWPANELPROPERTIES",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text(format!("Panel {}", index + 1)),
            Arg::Nil,
            Arg::Enum(
                window
                    .operations
                    .get(index as usize)
                    .copied()
                    .flatten()
                    .unwrap_or("NOTDEFINED"),
            ),
            Arg::Enum(window.position(index)),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
        ],
    )
}
