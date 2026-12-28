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
mod command_line;
mod corner;
mod dimensions;
mod file_templates;
mod focus;
mod folding;
mod house;
mod layers;
mod layout_names;
mod layouts;
mod lengths;
mod levels;
mod memory;
mod object_menu;
mod open_views;
mod pane_layers;
mod panels;
mod plan;
mod plan_far;
mod plan_hatch;
mod previews;
mod print_steps;
mod printing;
mod properties;
mod ramps;
mod sample_sheet;
mod settings_pages;
mod sheet_tab;
mod side_by_side;
mod slabs;
mod smoke;
mod snapping;
mod solids;
mod start_card;
mod top_row;
mod typing;
mod walls;
mod windows;
mod workspaces;

use architecture::*;
use clipboard::*;
use closing::*;
use dimensions::*;
use file_templates::file_template_steps;
use layouts::*;
use levels::*;
use panels::*;
use plan::*;
use plan_hatch::*;
use previews::*;
use printing::*;
use slabs::*;
use smoke::*;
use snapping::*;
use solids::*;
use top_row::*;
use typing::*;
use walls::*;
use windows::*;

/// The viewport the checks drive: the perspective view, the one the starting layout shows.
const VIEW: usize = crate::PERSPECTIVE;

/// The steps of the check called `options.check`, or why there is no such check.
pub(crate) fn steps(options: &Options) -> Result<Vec<Step>, String> {
    Ok(match options.check.as_str() {
        "" | "layouts" => layouts(options),
        "layout-names" => layout_names::layout_names(),
        "smoke" => startup_smoke(),
        "print-steps" => print_steps::print_steps(),
        "typing" => typing(),
        "corner" => corner::corner(),
        "open-views" => open_views::open_views(),
        "focus" => focus::focus(),
        "folding" => folding::folding(),
        "workspaces" => workspaces::workspaces(),
        "empty-file" => start_card::start_card(),
        "sheet" => sheet_tab::sheet_tab(),
        "settings" => settings_pages::settings_pages(),
        "layers" => layers::layers(),
        "properties" => properties::properties(),
        "memory" => memory::memory(),
        "side-by-side" => side_by_side::side_by_side(),
        "command-line" => command_line::command_line(),
        "top-row" => top_row(),
        "specialization" => specialization(),
        "command-bar" => command_bar_check(),
        "descriptions" => descriptions_check(),
        "typeahead" => typeahead(),
        "typeahead-at-once" => typeahead_at_once(),
        "typeahead-paused" => typeahead_paused(),
        "options" => options_check(),
        "escape" => escape(),
        "previews" => previews(),
        "snapping" => snapping(),
        "fillet-edge" => fillet_edge(),
        "start-box" => start_box(),
        "clipboard" => clipboard(),
        "closing" => closing(),
        "file-templates" => file_template_steps(),
        "closing-changed" => closing_changed(),
        "architecture" => architecture(),
        "slabs" => slabs(),
        "ramps" => ramps::ramps(),
        "levels" => levels(),
        "windows" => windows(),
        "house" => house::house(),
        "lengths" => lengths::lengths(),
        "dimensions" => dimensions(),
        "panels" => panels(),
        "print" => print_check(),
        "plan-hatch" => plan_hatch_check(),
        "plan-print" => plan_print_check(),
        "plan-view" => plan_view_check(),
        "plan-far" => plan_far::plan_far(),
        "grip-pictures" => slabs::grip_pictures(),
        "plan" => plan_check(),
        "plan-edit" => plan_edit_check(),
        "paper-plan-print" => paper_plan_print_check(),
        "joint-l" => joint_l_check(),
        "joint-t" => joint_t_check(),
        "joint-butt" => joint_butt_check(),
        "gumball" => gumball_check(),
        "wall-probe" => wall_probe(),
        "wall-click-probe" => wall_click_probe(),
        "wall-frame-first" => wall_frame_first(),
        "box-frame-after" => box_frame_after(),
        "wall-keyboard" => wall_keyboard(),
        "box-keyboard" => box_keyboard(),
        "held-drag" => held_drag(),
        "live-drag" => live_drag(),
        "live-boolean" => live_boolean(),
        "object-menu" => object_menu::object_menu(),
        "pane-layers" => pane_layers::pane_layers(),
        "sample-sheet" => sample_sheet::sample_sheet(),
        other => {
            return Err(format!(
                "no check called {other:?}; the checks are layouts, typing, command-line, corner, open-views, side-by-side, properties, layers, folding, focus, workspaces, settings, sheet, empty-file, options, escape, previews, snapping, clipboard, architecture, dimensions, panels, top-row, specialization, print-steps, command-bar, descriptions, object-menu, pane-layers, ramps, print, plan-hatch, plan-print, plan-view and gumball"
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
