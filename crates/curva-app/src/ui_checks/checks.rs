//! The checks, by the name `--check` gives each. A check is a list of steps the harness runs in
//! order (see `Step` in the parent module): pointer and key input through egui, command lines handed
//! to the processor, and assertions that read Curva's own state (the command line, the document, the
//! camera, the snaps, the layout) after the input has done its part.
//!
//! What a check cannot drive, it says. The Bevy-drawn surfaces of Shaded and Ghosted are not readable
//! through egui, so those checks assert the display mode and the snap points, not their pixels. No
//! check writes the Windows clipboard.

use super::{Act, Options, SETTLE, Spot, Step, Target, UiChecks};
use crate::*;
use curva_commands::DisplayMode;
use curva_document::{Shape, annotation::Annotation};
use curva_kernel::{Body, Curve, Point};
use curva_viewport::{Handle, SnapKind};
mod architecture;
mod clipboard;
mod closing;
mod detail_double;
mod detail_grips;
mod detail_lock;
mod dimensions;
mod layouts;
mod levels;
mod move_line;
mod object_grips;
mod panels;
mod plan_hatch;
mod previews;
mod printing;
mod sheet_move;
mod slabs;
mod snapping;
mod solids;
mod typing;
mod views;
mod wall_insert;
mod walls;
mod windows;

use architecture::*;
use clipboard::*;
use closing::*;
use detail_double::*;
use detail_grips::*;
use detail_lock::*;
use dimensions::*;
use layouts::*;
use levels::*;
use move_line::*;
use object_grips::*;
use panels::*;
use plan_hatch::*;
use previews::*;
use printing::*;
use sheet_move::*;
use slabs::*;
use snapping::*;
use solids::*;
use typing::*;
use views::*;
use wall_insert::*;
use walls::*;
use windows::*;

/// The viewport the checks drive: the perspective view, the one the starting layout shows.
const VIEW: usize = crate::PERSPECTIVE;

/// The steps of the check called `options.check`, or why there is no such check.
pub(crate) fn steps(options: &Options) -> Result<Vec<Step>, String> {
    Ok(match options.check.as_str() {
        "" | "layouts" => layouts(options),
        "typing" => typing(),
        "typeahead" => typeahead(),
        "typeahead-paused" => typeahead_paused(),
        "move-line" => move_line(),
        "sheet-move" => sheet_move(),
        "detail-double" => detail_double(),
        "detail-grips" => detail_grips(),
        "detail-lock" => detail_lock(),
        "options" => options_check(),
        "escape" => escape(),
        "previews" => previews(),
        "snapping" => snapping(),
        "fillet-edge" => fillet_edge(),
        "clipboard" => clipboard(),
        "closing" => closing(),
        "wall-insert" => wall_insert(),
        "architecture" => architecture(),
        "slabs" => slabs(),
        "levels" => levels(),
        "windows" => windows(),
        "object-grips" => object_grips(),
        "dimensions" => dimensions(),
        "panels" => panels(),
        "print" => print_check(),
        "plan-hatch" => plan_hatch_check(),
        "plan-print" => plan_print_check(),
        "paper-plan-print" => paper_plan_print_check(),
        "gumball" => gumball_check(),
        "wall-probe" => wall_probe(),
        "wall-click-probe" => wall_click_probe(),
        "wall-frame-first" => wall_frame_first(),
        "box-frame-after" => box_frame_after(),
        "wall-keyboard" => wall_keyboard(),
        "box-keyboard" => box_keyboard(),
        "views" => views(),
        other => {
            return Err(format!(
                "no check called {other:?}; the checks are layouts, typing, options, escape, previews, snapping, clipboard, architecture, dimensions, panels, print, plan-hatch, plan-print and gumball"
            ));
        }
    })
}

fn verdict(pass: bool, measured: String) -> Result<String, String> {
    if pass { Ok(measured) } else { Err(measured) }
}

// ---- Small helpers ----

/// Where a point of the model lands on a viewport's screen, in points from the viewport's corner.
fn screen_of(c: &Curva, pane: usize, at: Point) -> Option<[f64; 2]> {
    let (rect, _) = c.pane_areas.get(pane).copied().flatten()?;
    c.panes[pane].camera.project(at, viewports::pane_size(rect))
}

/// Whether two points are the same to within a micrometre-sized tolerance (model units are mm).
fn near(a: Point, b: Point) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-3)
}

fn debug_text<E: std::fmt::Debug>(error: E) -> String {
    format!("{error:?}")
}
