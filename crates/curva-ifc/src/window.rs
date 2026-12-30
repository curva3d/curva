//! A window filling an opening: an `IfcWindow` with its type, as a door is written.

use crate::step::{Arg, Writer};
use crate::{Ids, Opening, extruded_box, product_shape, relate_by_type, type_object};

/// The thickness of a window's pane and frame, as written, in millimetres.
const PANE: f64 = 70.0;

/// A window in an opening.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    /// Its name.
    pub name: String,
    /// How many panels it has side by side.
    pub panels: u8,
    /// The operation of its panels, as IFC's `IfcWindowPanelOperationEnum` names it.
    pub operation: &'static str,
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
}

/// Writes the window as a pane as wide and high as the opening, centred on the wall's line, with a
/// window type of its own.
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
    let window_type = type_object(
        w,
        ids,
        "IFCWINDOWTYPE",
        &window.name,
        &[
            Arg::Enum("WINDOW"),
            Arg::Enum(window.partitioning()),
            Arg::Nil,
            Arg::Nil,
        ],
    );
    relate_by_type(w, ids, &[written], window_type);
    // The panels' operation sits on the window's own panel set (IfcWindowPanelProperties).
    let panels = w.add(
        "IFCWINDOWPANELPROPERTIES",
        &[
            Arg::Text(ids.next()),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Enum(window.operation),
            Arg::Enum("NOTDEFINED"),
            Arg::Nil,
            Arg::Nil,
        ],
    );
    w.add(
        "IFCRELDEFINESBYPROPERTIES",
        &[
            Arg::Text(ids.next()),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(written)]),
            Arg::Ref(panels),
        ],
    );
    written
}
