//! What Curva does when Bevy's drawing fails (#1028): the graphics card refused some of Bevy's
//! work, or the device was lost. Bevy's own answer writes to its log, which isn't built into
//! Curva, and asks the program to close, which Curva, driving Bevy itself, never reads: the views
//! went blank without a word. Curva's answer keeps the reason, says it, and stops Bevy drawing,
//! as Bevy's does, rather than drawing again and again into the same refusal, which could make
//! the views flash.

// CUSTOM BEVY PART: failure-report
use bevy::{
    ecs::{resource::Resource, world::World},
    render::error_handler::{RenderError, RenderErrorHandler, RenderErrorPolicy},
};
use std::sync::Mutex;

/// Why Bevy stopped drawing, kept in its main world once it has.
#[derive(Resource)]
pub(super) struct Failure(pub(super) String);

/// The first reason any Bevy in this program stopped drawing, for Curva to say once.
static FIRST: Mutex<Option<String>> = Mutex::new(None);

/// Has `world`'s Bevy report its failures to Curva rather than to its log.
pub(super) fn install(world: &mut World) {
    world.insert_resource(RenderErrorHandler(stop));
}

/// Keeps why Bevy failed, prints it, and stops Bevy drawing.
fn stop(error: &RenderError, main: &mut World, _render: &mut World) -> RenderErrorPolicy {
    if !main.contains_resource::<Failure>() {
        let reason = reason(error);
        eprintln!("Curva: Bevy stopped drawing: {reason}");
        crate::gpu::frame_log::failed(&reason);
        if let Ok(mut first) = FIRST.lock() {
            first.get_or_insert_with(|| reason.clone());
        }
        main.insert_resource(Failure(reason));
    }
    RenderErrorPolicy::StopRendering
}

/// What went wrong, in a line: the kind of error and wgpu's description of it, whose lines
/// ("Validation Error", "Caused by:", then what was refused and why) are joined.
fn reason(error: &RenderError) -> String {
    let parts: Vec<&str> = error
        .description
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && *line != "Caused by:" && !line.ends_with(" Error"))
        .collect();
    if parts.is_empty() {
        format!("{:?}", error.ty)
    } else {
        format!("{:?}: {}", error.ty, parts.join(" "))
    }
}

/// Why Bevy stopped drawing, the first time it did in this program; `None` while it never has.
#[must_use]
pub fn bevy_failure() -> Option<String> {
    FIRST.lock().ok()?.clone()
}
