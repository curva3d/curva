//! Timers for a rebuild, on only when the environment variable `CURVA_REBUILD_TIMING` is set. Each
//! phase's time is summed over the threads that build walls; after each rebuild one line with the
//! totals is printed to stderr and the counts are cleared. With the variable unset nothing is timed.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// The phases timed.
#[derive(Clone, Copy)]
pub(crate) enum Phase {
    /// OPO's scene: the joins and the walls' outlines.
    Opo = 0,
    /// A wall's solid from OPO's body, booleans included.
    Solid = 1,
    /// The booleans alone, inside the solids.
    Boolean = 2,
    /// A straight wall's faces, before they are sewn (the no-boolean path).
    Faces = 3,
    /// Sewing those faces into a solid and checking it is one.
    Sew = 4,
    /// The kernel's extrusion, for a solid that is not a straight wall.
    Extrude = 5,
}

const PHASES: usize = 6;

static NANOS: [AtomicU64; PHASES] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];
static BATCHES: AtomicU64 = AtomicU64::new(0);
static KEPT: AtomicU64 = AtomicU64::new(0);
static NEIGHBOURS: AtomicU64 = AtomicU64::new(0);
static HALVED: AtomicU64 = AtomicU64::new(0);
static STRAIGHT: AtomicU64 = AtomicU64::new(0);
static EXTRUDED: AtomicU64 = AtomicU64::new(0);

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CURVA_REBUILD_TIMING").is_some())
}

/// The time now, when timing is on.
pub(crate) fn start() -> Option<Instant> {
    on().then(Instant::now)
}

/// Adds the time since `started` to `phase`.
pub(crate) fn add(phase: Phase, started: Option<Instant>) {
    if let Some(t) = started {
        NANOS[phase as usize].fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
    }
}

/// One batch built: `kept` walls it keeps, and `neighbours` it builds besides them.
pub(crate) fn batch(kept: usize, neighbours: usize) {
    if on() {
        BATCHES.fetch_add(1, Relaxed);
        KEPT.fetch_add(kept as u64, Relaxed);
        NEIGHBOURS.fetch_add(neighbours as u64, Relaxed);
    }
}

/// A batch that failed and was split in halves.
pub(crate) fn halved() {
    if on() {
        HALVED.fetch_add(1, Relaxed);
    }
}

/// How many solids of the walls came straight (no boolean) and how many by the kernel's extrusion.
pub(crate) fn paths(straight: usize, extruded: usize) {
    if on() {
        STRAIGHT.fetch_add(straight as u64, Relaxed);
        EXTRUDED.fetch_add(extruded as u64, Relaxed);
    }
}

/// Prints the totals since the last report to stderr, and clears them.
pub(crate) fn report() {
    if !on() {
        return;
    }
    let ms = |phase: Phase| NANOS[phase as usize].swap(0, Relaxed) as f64 / 1e6;
    eprintln!(
        "rebuild timing (ms, summed over threads): OPO build {:.1}; solid conversion {:.1}, of \
         which booleans {:.1}, straight faces {:.1}, sewing {:.1}, kernel extrusion {:.1}; solids \
         straight {}, extruded {}; batches {}; walls kept {}; walls built besides them {}; halved \
         batches {}",
        ms(Phase::Opo),
        ms(Phase::Solid),
        ms(Phase::Boolean),
        ms(Phase::Faces),
        ms(Phase::Sew),
        ms(Phase::Extrude),
        STRAIGHT.swap(0, Relaxed),
        EXTRUDED.swap(0, Relaxed),
        BATCHES.swap(0, Relaxed),
        KEPT.swap(0, Relaxed),
        NEIGHBOURS.swap(0, Relaxed),
        HALVED.swap(0, Relaxed),
    );
}
