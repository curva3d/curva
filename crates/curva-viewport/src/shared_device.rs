//! One graphics adapter and device of each kind for the whole test process (#899). Each test used
//! to ask the graphics card for its own and drop them when it ended, and the crash that comes and
//! goes happened in those requests. Now the first test that asks makes them and the rest share
//! them, so a test process asks for three at most. Test builds only: the program makes its own.

use egui_wgpu::wgpu;
use std::sync::OnceLock;

/// What a test asks the card for: the default descriptor, or the viewport's own without its
/// extras (`Plain`) or with them (`Extras`).
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Default,
    Plain,
    Extras,
}

/// The adapter and device of one kind, with the instance that made the adapter.
#[derive(Clone)]
pub(crate) struct Shared {
    pub(crate) instance: wgpu::Instance,
    pub(crate) adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
}

static DEFAULT: OnceLock<Result<Shared, String>> = OnceLock::new();
static PLAIN: OnceLock<Result<Shared, String>> = OnceLock::new();
static EXTRAS: OnceLock<Result<Shared, String>> = OnceLock::new();

/// The shared adapter and device of `kind`, made by the first test that asks for them.
pub(crate) fn get(kind: Kind) -> Result<Shared, String> {
    let slot = match kind {
        Kind::Default => &DEFAULT,
        Kind::Plain => &PLAIN,
        Kind::Extras => &EXTRAS,
    };
    slot.get_or_init(|| make(kind)).clone()
}

fn make(kind: Kind) -> Result<Shared, String> {
    let (instance, adapter) = crate::timer::headless_adapter()?;
    let descriptor = match kind {
        Kind::Default => wgpu::DeviceDescriptor::default(),
        Kind::Plain => crate::device_descriptor(&adapter, false),
        Kind::Extras => crate::device_descriptor(&adapter, true),
    };
    crate::census::note("device");
    let (device, queue) = pollster::block_on(adapter.request_device(&descriptor))
        .map_err(|error| error.to_string())?;
    Ok(Shared {
        instance,
        adapter,
        device,
        queue,
    })
}
