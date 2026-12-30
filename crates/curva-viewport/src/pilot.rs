//! The Bevy pilot (decision 0028, `docs/specs/bevy-pilot.md`): a view set to Bevy has Bevy draw
//! its picture, on Curva's own graphics device, and the picture is copied into the scene texture
//! where the view sits. Step 1 draws the background only; faces come in step 2, Curva's lines on
//! top in step 3.
// CUSTOM BEVY PART: bevy-host

use std::collections::HashMap;
use std::sync::Mutex;

mod clip;
mod failure;
pub use failure::bevy_failure;
mod scene;
mod warm;
pub use scene::{Lighting, Look};
use scene::{SharedMeshes, ViewScene};
pub use warm::PilotStarting;

use crate::Drawing;
use crate::camera::Lens;
use std::sync::Arc;

use egui_wgpu::wgpu;

use bevy::{
    app::{AppLabel, PanicHandlerPlugin, SubApps, TerminalCtrlCHandlerPlugin},
    asset::RenderAssetUsages,
    camera::{ClearColorConfig, RenderTarget, ScalingMode, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    image::Image,
    prelude::*,
    render::{
        RenderApp, RenderPlugin,
        pipelined_rendering::PipelinedRenderingPlugin,
        render_asset::RenderAssets,
        render_resource::{TextureFormat, TextureUsages},
        renderer::{RenderAdapter, RenderAdapterInfo, RenderDevice, RenderInstance, RenderQueue},
        settings::RenderCreation,
        sync_world::RenderEntity,
        texture::GpuImage,
        view::ViewDepthStencilTexture,
    },
    window::ExitCondition,
};

/// What Bevy needs from the window's graphics set-up besides the device and queue, kept at
/// start-up so Bevy can be started the first time a view is set to it.
#[derive(Clone)]
pub struct PilotSeed {
    /// The window's graphics instance.
    pub instance: wgpu::Instance,
    /// The graphics card the window's device was made on.
    pub adapter: wgpu::Adapter,
}

/// One Bevy view: its camera, the picture it draws into, and what it shows.
struct PilotView {
    camera: Entity,
    target: Handle<Image>,
    size: [u32; 2],
    scene: ViewScene,
    /// What its camera was last given: the view and size, and the look's lighting; Bevy redoes
    /// work for each change, so only changes are given.
    placed: Option<(Lens, [u32; 2])>,
    lit: Option<Look>,
}

/// Bevy, running on Curva's device, with a camera and a copy of the scene for each view drawn by
/// it.
pub(crate) struct Pilot {
    apps: Mutex<SubApps>,
    views: HashMap<usize, PilotView>,
    meshes: SharedMeshes,
    /// How every Bevy view's surfaces look, until styles set it per view.
    pub(crate) look: Look,
    /// What surfaces reflect all around them, for each lighting, made the first time a view draws.
    skies: Option<[EnvironmentMapLight; 2]>,
    /// The format of the pictures Bevy draws: the scene texture's, in its sRGB form, so a copy
    /// moves the stored bytes unchanged.
    format: TextureFormat,
    /// Whether the card draws Bevy's ambient occlusion: it writes five pictures at once, which
    /// only a recommended card's device is asked for (`device_descriptor`).
    can_occlude: bool,
}

impl Pilot {
    /// Starts Bevy on `device` and `queue`, drawing pictures that copy into a texture of
    /// `format`.
    pub(crate) fn new(
        seed: &PilotSeed,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self {
        #[cfg(test)]
        crate::census::note("app");
        let render = RenderPlugin {
            render_creation: RenderCreation::manual(
                RenderDevice::new(device.clone()),
                RenderQueue::new(queue.clone()),
                RenderAdapterInfo::new(seed.adapter.get_info()),
                RenderAdapter::new(seed.adapter.clone()),
                RenderInstance::new(seed.instance.clone()),
            ),
            synchronous_pipeline_compilation: true,
            ..default()
        };
        let window = WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            ..default()
        };
        let mut app = App::new();
        // Curva owns the window, the panic hook and Ctrl-C; Bevy draws when a view asks, on
        // this thread, so its picture is ready before the view is shown.
        app.add_plugins(
            DefaultPlugins
                .set(window)
                .set(render)
                .disable::<PipelinedRenderingPlugin>()
                .disable::<TerminalCtrlCHandlerPlugin>()
                .disable::<PanicHandlerPlugin>(),
        )
        .insert_resource(GlobalAmbientLight {
            color: Color::WHITE,
            brightness: 0.0,
            ..default()
        });
        clip::install(&mut app);
        failure::install(app.world_mut());
        one_thread(&mut app);
        keep_buffers_within(&mut app, device.limits().max_buffer_size);
        app.finish();
        app.cleanup();
        Self {
            apps: Mutex::new(std::mem::take(app.sub_apps_mut())),
            views: HashMap::new(),
            meshes: SharedMeshes::within(device.limits().max_buffer_size),
            look: Look::default(),
            skies: None,
            format: format.add_srgb_suffix(),
            can_occlude: device.limits().max_storage_textures_per_shader_stage
                >= crate::timer::OCCLUSION_STORAGE,
        }
    }

    /// Has Bevy draw `drawing`'s view, `size` pixels, and returns the picture; `None` while
    /// Bevy has not made it yet, or after it failed.
    #[cfg(test)]
    pub(crate) fn draw(&mut self, drawing: &Drawing, size: [u32; 2]) -> Option<wgpu::Texture> {
        self.picture(drawing, size).map(|picture| picture.colour)
    }

    /// The picture Bevy last drew of view `slot`, without drawing it again: a view not drawn since
    /// keeps it, as each update draws only the views handed to it.
    pub(crate) fn last_picture(&self, slot: usize) -> Option<BevyPicture> {
        let apps = self.apps.lock().ok()?;
        if apps.main.world().contains_resource::<failure::Failure>() {
            return None;
        }
        let (colour, depth) = picture_of(&apps, self.views.get(&slot)?)?;
        Some(BevyPicture { colour, depth })
    }

    /// Why Bevy stopped drawing (`failure.rs`); `None` while it draws.
    pub(crate) fn failure(&self) -> Option<String> {
        let apps = self
            .apps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let failure = apps.main.world().get_resource::<failure::Failure>()?;
        Some(failure.0.clone())
    }

    /// How many pipelines Bevy has made so far, for the frame log and its tests.
    pub(crate) fn pipelines(&self) -> usize {
        let apps = self
            .apps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        apps.sub_apps
            .get(&RenderApp.intern())
            .and_then(|render| {
                render
                    .world()
                    .get_resource::<bevy::render::render_resource::PipelineCache>()
            })
            .map_or(0, |cache| cache.pipelines().count())
    }

    /// Has Bevy draw `drawing`'s view, `size` pixels, and returns its picture and depth; `None`
    /// while Bevy has not made it yet, or after it failed (`failure.rs`): it draws nothing more,
    /// and its last pictures are stale.
    pub(crate) fn picture(&mut self, drawing: &Drawing, size: [u32; 2]) -> Option<BevyPicture> {
        if self.failure().is_some() {
            return None;
        }
        self.draw_all(&[(drawing, size)])
            .pop()
            .flatten()
            .map(|(colour, depth)| BevyPicture { colour, depth })
    }

    /// How `drawing`'s surfaces look: every view's look, with what its style changes. A style lit
    /// by the sun, as Massing is, lights its view by the sun (#551); one with its Shadows layer on
    /// casts shadows from the view's sun, whatever the lighting; and its Ambient occlusion layer
    /// shows on a card that can draw it, weaker cards running with the effects off (spec
    /// `display-on-bevy.md`).
    fn look_of(look: Look, can_occlude: bool, drawing: &Drawing) -> Look {
        let mut lit = look;
        if drawing.style.light() == Some(crate::Light::Sun) {
            lit.lighting = Lighting::Sunlit;
        }
        lit.shadows |= drawing.style.shadows;
        if drawing.style.shadows {
            lit.shadow_tone = drawing.style.shadow_tone;
        }
        if can_occlude && lit.occlusion.is_none() {
            lit.occlusion = drawing
                .style
                .occlusion
                .map(|layer| layer.spread * drawing.style.units_per_metre / 1000.0);
        }
        lit
    }

    /// Has Bevy draw each of `views`, at its size, in one update, and returns their pictures and
    /// depths in order; `None` for one Bevy has not made yet.
    fn draw_all(
        &mut self,
        views: &[(&Drawing, [u32; 2])],
    ) -> Vec<Option<(wgpu::Texture, Option<wgpu::Texture>)>> {
        let Ok(mut apps) = self.apps.lock() else {
            return vec![None; views.len()];
        };
        let world = apps.main.world_mut();
        let skies = self
            .skies
            .get_or_insert_with(|| scene::skies(&mut world.resource_mut::<Assets<Image>>()));
        let skies = skies.clone();
        let mut fresh = false;
        for (drawing, size) in views {
            let size = size.map(|side| side.max(1));
            let slot = drawing.slot;
            fresh |= !self.views.contains_key(&slot);
            let view = self.views.entry(slot).or_insert_with(|| {
                // Render layer 0 is Bevy's default; each view gets its own above it.
                let scene = ViewScene::new(world, slot + 1);
                let (camera, target) = make_camera(world, size, self.format, scene.layer());
                PilotView {
                    camera,
                    target,
                    size,
                    scene,
                    placed: None,
                    lit: None,
                }
            });
            if view.size != size {
                fresh = true;
                world.resource_mut::<Assets<Image>>().remove(&view.target);
                world.despawn(view.camera);
                (view.camera, view.target) =
                    make_camera(world, size, self.format, view.scene.layer());
                view.size = size;
                view.placed = None;
                view.lit = None;
            }
            let lit = Self::look_of(self.look, self.can_occlude, drawing);
            view.scene.update(world, &mut self.meshes, drawing, lit);
            let lens = drawing.camera.lens();
            if view.placed != Some((lens, size)) {
                view.placed = Some((lens, size));
                world.entity_mut(view.camera).insert(look(&lens, size));
            }
            light_view(world, view, lit, &skies);
            show_on(world, view.camera, drawing.background);
        }
        // Only this frame's views are drawn.
        for (slot, view) in &self.views {
            let drawn = views.iter().any(|(drawing, _)| drawing.slot == *slot);
            if let Some(mut camera) = world.get_mut::<Camera>(view.camera)
                && camera.is_active != drawn
            {
                camera.is_active = drawn;
            }
        }
        apps.update();
        // A new view's picture reaches the card during the first update, and its faces' pipelines
        // are ready from the third: on one thread (`one_thread`), Bevy readies them in an order
        // that takes one update more than on many.
        if fresh {
            apps.update();
            apps.update();
        }
        views
            .iter()
            .map(|(drawing, _)| picture_of(&apps, self.views.get(&drawing.slot)?))
            .collect()
    }
}

/// The look a view drawn in `style` gets from Curva's `look`: a style lit by the sun, as Massing
/// is, lights its view by the sun (#551); one with its Shadows layer on casts shadows from the
/// view's sun, whatever the lighting, as dark and coloured as the layer says (#226).
/// Has `camera` draw this frame, on `background`.
fn show_on(world: &mut World, camera: Entity, background: epaint::Color32) {
    let colour = Color::srgb_u8(background.r(), background.g(), background.b());
    if let Some(mut camera) = world.get_mut::<Camera>(camera)
        && (!matches!(camera.clear_color, ClearColorConfig::Custom(c) if c == colour)
            || !camera.is_active)
    {
        camera.clear_color = ClearColorConfig::Custom(colour);
        camera.is_active = true;
    }
}

/// The picture Bevy drew of `view`, and the depth it drew it with, from its render world; `None`
/// while it has not made it yet.
fn picture_of(apps: &SubApps, view: &PilotView) -> Option<(wgpu::Texture, Option<wgpu::Texture>)> {
    let render = apps
        .sub_apps
        .get(&RenderApp.intern())
        .map(bevy::app::SubApp::world);
    let images = render.and_then(|render| render.get_resource::<RenderAssets<GpuImage>>());
    let colour = images?.get(&view.target)?.texture.clone();
    let depth = apps
        .main
        .world()
        .get::<RenderEntity>(view.camera)
        .and_then(|entity| render?.get::<ViewDepthStencilTexture>(entity.id()))
        .map(|depth| (**depth.texture()).clone());
    Some(((*colour).clone(), depth))
}

/// A view Bevy drew this frame: its picture, and its depth (four samples per pixel, one with
/// ambient occlusion; reversed: near is 1).
pub(crate) struct BevyPicture {
    pub(crate) colour: wgpu::Texture,
    pub(crate) depth: Option<wgpu::Texture>,
}

/// A camera on render layer `layer` drawing into a new picture of `size`.
fn make_camera(
    world: &mut World,
    size: [u32; 2],
    format: TextureFormat,
    layer: RenderLayers,
) -> (Entity, Handle<Image>) {
    let mut image = Image::new_target_texture(size[0], size[1], format, None);
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    // Copied into the scene texture after Bevy draws it.
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = world.resource_mut::<Assets<Image>>().add(image);
    // Colours as Curva writes them: no tone mapping or dithering changing the stored values.
    let camera = world
        .spawn((
            Camera3d {
                // Curva reads Bevy's depth, to hide its lines behind Bevy's surfaces.
                depth_texture_usages: (TextureUsages::RENDER_ATTACHMENT
                    | TextureUsages::TEXTURE_BINDING)
                    .into(),
                ..default()
            },
            // Four samples per pixel, which the depth handover reads (`gpu/depth.rs`).
            Msaa::Sample4,
            RenderTarget::Image(target.clone().into()),
            Tonemapping::None,
            DebandDither::Disabled,
            layer,
            // Curva lights its views with sun-like lights only, which reach everywhere: sorting
            // lights into Bevy's thousands of regions of the view found nothing (0.04 ms a frame).
            bevy::light::cluster::ClusterConfig::Single,
        ))
        .id();
    (camera, target)
}

/// Keeps Bevy's shared mesh buffers within `most` bytes, the largest buffer Curva's device may
/// make. Bevy grows them to 512 MB by default, past the 256 MB every supported card allows; once
/// a scene's faces passed 256 MB, the buffer was refused without a word and Bevy drew nothing at
/// all, not even the background (the *Meshes* scene, 15.7 million triangles).
fn keep_buffers_within(app: &mut App, most: u64) {
    use bevy::render::mesh::allocator::MeshAllocatorSettings;
    let mut settings = MeshAllocatorSettings::default();
    settings.max_slab_size = settings.max_slab_size.min(most);
    // A mesh too large for a shared buffer gets one of its own, which must fit too: no part is
    // larger than half the largest buffer (`SharedMeshes::within`).
    settings.large_threshold = settings.large_threshold.min(most / 2);
    app.sub_app_mut(RenderApp).insert_resource(settings);
}

/// Runs Bevy's schedules on this thread alone, each system after the other. Handing systems out
/// to other threads cost more than it saved: about 0.25 ms of the 3 ms a frame on an empty scene,
/// 0.2 ms of 4 ms on *Medium* (22 November 2026, `docs/performance.md`). Systems that split their
/// own work across threads still do.
fn one_thread(app: &mut App) {
    use bevy::ecs::schedule::{ScheduleLabel, SingleThreadedExecutor};
    for label in [
        First.intern(),
        PreUpdate.intern(),
        Update.intern(),
        PostUpdate.intern(),
        Last.intern(),
    ] {
        app.edit_schedule(label, |schedule| {
            schedule.set_executor(SingleThreadedExecutor::new());
        });
    }
    app.sub_app_mut(RenderApp)
        .edit_schedule(bevy::render::Render, |schedule| {
            schedule.set_executor(SingleThreadedExecutor::new());
        });
}

/// Curva's camera as Bevy's: the same eye, direction, lens and depth range.
fn look(lens: &Lens, size: [u32; 2]) -> (Transform, Projection) {
    let v = |p: [f64; 3]| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
    let transform =
        Transform::from_translation(v(lens.eye)).looking_to(v(lens.forward), v(lens.up));
    let aspect = size[0] as f32 / size[1] as f32;
    let projection = if lens.parallel {
        let height = 2.0 * lens.half_height as f32;
        Projection::Orthographic(OrthographicProjection {
            near: lens.near as f32,
            far: lens.far as f32,
            scaling_mode: ScalingMode::Fixed {
                width: height * aspect,
                height,
            },
            ..OrthographicProjection::default_3d()
        })
    } else {
        Projection::Perspective(PerspectiveProjection {
            fov: lens.fov as f32,
            aspect_ratio: aspect,
            near: lens.near as f32,
            far: lens.far as f32,
            ..default()
        })
    };
    (transform, projection)
}

/// How many redraws [`save_bevy_picture`] times.
pub const TIMED_FRAMES: usize = 120;

/// A graphics device without a window, with Bevy and Curva's lines on it, kept for pictures so
/// each picture does not start Bevy again.
struct Pictures {
    device: wgpu::Device,
    queue: wgpu::Queue,
    resources: egui_wgpu::CallbackResources,
    frame: u64,
}

thread_local! {
    /// The picture device, kept for the thread's life. Never dropped when the thread ends: Bevy's
    /// own per-thread values may be gone by then, and dropping it panicked a test's thread on
    /// exit. The system frees it with the program.
    static PICTURES: std::cell::RefCell<Option<std::mem::ManuallyDrop<Pictures>>> =
        const { std::cell::RefCell::new(None) };
}

/// The format pictures are drawn in.
const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Pictures {
    fn new() -> Result<Self, String> {
        #[cfg(test)]
        crate::census::note("device");
        let (instance, adapter) = crate::timer::headless_adapter()?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&crate::device_descriptor(&adapter, true)))
                .map_err(|error| error.to_string())?;
        let seed = PilotSeed { instance, adapter };
        let pilot = Pilot::new(&seed, &device, &queue, PICTURE_FORMAT);
        let mut resources = egui_wgpu::CallbackResources::default();
        resources.insert(crate::LineRenderer::new(&device, PICTURE_FORMAT));
        resources.insert(pilot);
        Ok(Self {
            device,
            queue,
            resources,
            frame: 0,
        })
    }

    /// Draws `drawing` as the window draws a Bevy view, `size` pixels.
    fn draw(&mut self, drawing: &mut Drawing, size: [u32; 2]) {
        self.draw_frame(std::slice::from_mut(drawing), size);
    }

    /// Draws `drawings` one after another in one frame of the window, as egui draws a window's
    /// views and a sheet's details: each is prepared on the frame's one encoder, and the frame
    /// goes to the graphics card in one submission, so every write the views make lands before
    /// any of them is drawn (#1003).
    fn draw_frame(&mut self, drawings: &mut [Drawing], size: [u32; 2]) {
        use egui_wgpu::CallbackTrait;
        self.frame += 1;
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: size,
            pixels_per_point: 1.0,
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut extra = Vec::new();
        for drawing in drawings {
            drawing.frame = self.frame;
            extra.extend(drawing.prepare(
                &self.device,
                &self.queue,
                &screen,
                &mut encoder,
                &mut self.resources,
            ));
        }
        self.queue
            .submit(extra.into_iter().chain([encoder.finish()]));
    }

    /// The last picture drawn, `size` pixels, four bytes each, row by row; opaque, as on the
    /// screen (Bevy's surfaces mark their kind in the alpha, #828).
    fn pixels(&mut self, size: [u32; 2]) -> Result<Vec<u8>, String> {
        let renderer = self
            .resources
            .get_mut::<crate::LineRenderer>()
            .ok_or("no line renderer")?;
        let target = renderer.compositor.target(&self.device, size);
        let mut pixels =
            crate::gpu::read_texture(&self.device, &self.queue, target.colour.texture(), size);
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        Ok(pixels)
    }
}

/// Runs `job` with the kept picture device, making it the first time.
fn with_pictures<R>(job: impl FnOnce(&mut Pictures) -> Result<R, String>) -> Result<R, String> {
    PICTURES.with(|kept| {
        let mut kept = kept.borrow_mut();
        if kept.is_none() {
            *kept = Some(std::mem::ManuallyDrop::new(Pictures::new()?));
        }
        job(kept.as_mut().ok_or("no picture device")?)
    })
}

/// `picture` as a view Bevy draws, seen by `camera` (`picture.matrix` made from it), its faces
/// numbered by `objects` as [`crate::SceneParts`] numbers them.
fn picture_drawing(
    picture: crate::Picture,
    objects: Vec<u64>,
    camera: crate::Camera,
    background: (epaint::Color32, epaint::Color32),
    size: [u32; 2],
) -> Drawing {
    // A style with its grid off (Paper) draws none of the grid's lines.
    let lines = if picture.style.grid {
        picture.lines
    } else {
        picture
            .lines
            .into_iter()
            .filter(|vertex| vertex.width != crate::GRID_WIDTH)
            .collect()
    };
    Drawing {
        slot: 0,
        grid: Arc::default(),
        scene: Arc::new(lines),
        faces: Arc::new(picture.faces),
        shapes: Arc::default(),
        circles: Arc::default(),
        turns: Arc::default(),
        section_lines: Arc::default(),
        big_turns: Arc::default(),
        mesh_wires: Arc::default(),
        objects: Arc::new(objects),
        selection: Arc::default(),
        hidden: Arc::default(),
        overlay: Arc::default(),
        preview_faces: Arc::default(),
        matrix: picture.matrix,
        light: picture.light,
        clips: Vec::new(),
        style: picture.style,
        area: epaint::Rect::from_min_size(
            epaint::Pos2::ZERO,
            epaint::vec2(size[0] as f32, size[1] as f32),
        ),
        frame: 0,
        background: background.0,
        background_low: background.1,
        camera,
        over: Vec::new(),
    }
}

/// Lights `view` as `look` says, with its sky from `skies` (Studio's, then Sunlit's), when that
/// changed since it was last lit.
fn light_view(
    world: &mut World,
    view: &mut PilotView,
    look: Look,
    skies: &[EnvironmentMapLight; 2],
) {
    if view.lit == Some(look) {
        return;
    }
    view.lit = Some(look);
    let sky = skies[usize::from(look.lighting == Lighting::Sunlit)].clone();
    world.entity_mut(view.camera).insert((
        AmbientLight {
            brightness: scene::ambient(look),
            ..default()
        },
        sky,
        // Sharp shadow edges for a crisp Shadows layer, Bevy's soft ones otherwise (#226).
        if look.shadow_tone.crisp {
            bevy::light::ShadowFilteringMethod::Hardware2x2
        } else {
            bevy::light::ShadowFilteringMethod::Gaussian
        },
    ));
    occlude(&mut world.entity_mut(view.camera), look.occlusion);
}

/// Gives a camera Bevy's ambient occlusion reaching `radius` (in the model's units), or takes it
/// away. It needs one sample per pixel, so a view with it is smoothed afterwards (SMAA, which
/// keeps the picture still from frame to frame where TAA's jitter would make Curva's lines,
/// hidden by Bevy's depth, shimmer), and its depth reaches Curva's lines with one sample
/// (`gpu/depth.rs`).
fn occlude(camera: &mut EntityWorldMut, radius: Option<f32>) {
    use bevy::anti_alias::smaa::Smaa;
    use bevy::core_pipeline::prepass::{DepthPrepass, NormalPrepass};
    use bevy::pbr::ScreenSpaceAmbientOcclusion;
    match radius {
        Some(radius) => {
            camera.insert((
                Msaa::Off,
                Smaa::default(),
                ScreenSpaceAmbientOcclusion {
                    radius: radius.max(f32::MIN_POSITIVE),
                    // As thick as a tenth of its reach: thin walls let light pass behind them.
                    // As thick as its reach: a model's walls and boxes are solid, not shells,
                    // so light does not pass behind them.
                    constant_object_thickness: radius,
                    ..default()
                },
            ));
        }
        // Only a camera that had it changes: Bevy redoes a view's set-up for each change.
        None if camera.contains::<ScreenSpaceAmbientOcclusion>() => {
            // With the prepasses it brought: nothing else reads them.
            camera.remove::<(
                Smaa,
                ScreenSpaceAmbientOcclusion,
                DepthPrepass,
                NormalPrepass,
            )>();
            camera.insert(Msaa::Sample4);
        }
        None => {}
    }
}

/// Draws `picture` as a view Bevy draws, through the window's own path: Bevy's surfaces in
/// `look` on `background` (its top and bottom colours), with Curva's lines, outlines and previews on them, seen by `camera`
/// (`picture.matrix` made from it), its faces numbered by `objects` as [`crate::SceneParts`]
/// numbers them (empty when the selection is in the colours). Returns the picture, `size` pixels,
/// four bytes each, row by row. Pictures for agents and `curva --picture`.
pub fn bevy_picture(
    picture: crate::Picture,
    objects: Vec<u64>,
    camera: crate::Camera,
    look: Look,
    background: (epaint::Color32, epaint::Color32),
    size: [u32; 2],
) -> Result<Vec<u8>, String> {
    let mut drawing = picture_drawing(picture, objects, camera, background, size);
    with_pictures(|pictures| {
        if let Some(pilot) = pictures.resources.get_mut::<Pilot>() {
            pilot.look = look;
        }
        pictures.draw(&mut drawing, size);
        pictures.pixels(size)
    })
}

/// As [`bevy_picture`], saved as a PNG file at `path`; returns the median time to draw one frame,
/// in milliseconds, over [`TIMED_FRAMES`] redraws: what the look costs.
pub fn save_bevy_picture(
    picture: crate::Picture,
    objects: Vec<u64>,
    camera: crate::Camera,
    look: Look,
    background: epaint::Color32,
    size: [u32; 2],
    path: &std::path::Path,
) -> Result<f64, String> {
    let mut drawing = picture_drawing(picture, objects, camera, (background, background), size);
    let (pixels, mut times) = with_pictures(|pictures| {
        if let Some(pilot) = pictures.resources.get_mut::<Pilot>() {
            pilot.look = look;
        }
        pictures.draw(&mut drawing, size);
        let pixels = pictures.pixels(size)?;
        let mut times = Vec::with_capacity(TIMED_FRAMES);
        for _ in 0..TIMED_FRAMES {
            let started = std::time::Instant::now();
            pictures.draw(&mut drawing, size);
            pictures
                .device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|error| error.to_string())?;
            times.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        Ok((pixels, times))
    })?;
    times.sort_by(f64::total_cmp);
    save_png(path, size, &pixels)?;
    Ok(times.get(TIMED_FRAMES / 2).copied().unwrap_or(0.0))
}

/// Saves `pixels` (four bytes each, row by row) as a PNG file of `size` pixels.
pub fn save_png(path: &std::path::Path, size: [u32; 2], pixels: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|error| error.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
    writer
        .write_image_data(pixels)
        .map_err(|error| error.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;

    mod backs;
    mod faces;
    mod grid;
    mod outlines;
    mod shadows;
    mod sheets;
    mod wires;

    use crate::{MeshVertex, NO_OBJECT, StandardView};

    const BACKGROUND: epaint::Color32 = epaint::Color32::from_rgb(200, 120, 40);
    const SIZE: [u32; 2] = [64, 48];

    /// Curva runs one Bevy at a time; tests that start Bevy take turns too, as two at once crash
    /// some graphics (Windows' software graphics, on which the checks run), and with every other
    /// test that makes a graphics device (#899).
    fn one_at_a_time() -> crate::device_turn::Turn {
        crate::device_turn::take()
    }

    /// Bevy on a device made as Curva makes its own; `None` on a machine with no graphics.
    fn pilot() -> Option<(Pilot, wgpu::Device, wgpu::Queue)> {
        let shared = crate::shared_device::get(crate::shared_device::Kind::Extras).ok()?;
        let seed = PilotSeed {
            instance: shared.instance,
            adapter: shared.adapter,
        };
        let (device, queue) = (shared.device, shared.queue);
        let pilot = Pilot::new(&seed, &device, &queue, wgpu::TextureFormat::Rgba8Unorm);
        Some((pilot, device, queue))
    }

    /// Bevy started on a thread of its own while the window opens has made the pipelines a
    /// shaded view needs, so the first view drawn after makes none: they took about a second of
    /// the first frame. Without its small first view, it would have made none yet.
    #[test]
    fn bevy_started_ahead_has_made_the_first_views_pipelines() {
        let _turn = one_at_a_time();
        let Ok(shared) = crate::shared_device::get(crate::shared_device::Kind::Extras) else {
            return;
        };
        let seed = PilotSeed {
            instance: shared.instance,
            adapter: shared.adapter,
        };
        let (device, queue) = (shared.device, shared.queue);
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let starting = PilotStarting::start(seed, device, queue, format).expect("a thread");
        let mut pilot = starting.finish().expect("Bevy started");
        let made = pilot.pipelines();
        assert!(made > 0, "no pipelines made ahead");
        let view = drawing(StandardView::Perspective, square([0.0, 0.0, 1.0], [0.5; 3]));
        // Drawn a few times, as the window does, until every texture its lighting needs is ready.
        for _ in 0..4 {
            assert!(pilot.draw(&view, SIZE).is_some());
        }
        assert_eq!(
            pilot.pipelines(),
            made,
            "the first view made pipelines of its own"
        );
    }

    /// A square much larger than the view, through the origin, facing along `normal`, as object
    /// number 0.
    fn square(normal: [f32; 3], colour: [f32; 3]) -> Vec<MeshVertex> {
        let n = Vec3::from_array(normal);
        let a = n.any_orthonormal_vector() * 1.0e5;
        let b = n.cross(a);
        let corner = |p: Vec3| MeshVertex {
            position: p.to_array(),
            normal,
            colour,
            object: 0,
            kind: crate::FaceKind::Given,
        };
        [-a - b, a - b, a + b, -a - b, a + b, -a + b]
            .into_iter()
            .map(corner)
            .collect()
    }

    /// A view of `faces` from `view`, as the window would hand it over.
    fn drawing(view: StandardView, faces: Vec<MeshVertex>) -> Drawing {
        let camera = view.camera();
        Drawing {
            slot: 0,
            grid: Arc::default(),
            scene: Arc::default(),
            faces: Arc::new(faces),
            shapes: Arc::default(),
            circles: Arc::default(),
            turns: Arc::default(),
            section_lines: Arc::default(),
            big_turns: Arc::default(),
            mesh_wires: Arc::default(),
            objects: Arc::new(vec![7]),
            selection: Arc::default(),
            hidden: Arc::default(),
            overlay: Arc::default(),
            preview_faces: Arc::default(),
            matrix: camera.matrix(f64::from(SIZE[0]) / f64::from(SIZE[1])),
            light: camera.forward().map(|value| value as f32),
            clips: Vec::new(),
            style: crate::Style::shaded(),
            area: epaint::Rect::from_min_size(
                epaint::Pos2::ZERO,
                epaint::vec2(SIZE[0] as f32, SIZE[1] as f32),
            ),
            frame: 0,
            background: BACKGROUND,
            background_low: BACKGROUND,
            camera,
            over: Vec::new(),
        }
    }

    /// The middle pixel of Bevy's picture of `drawing`.
    fn middle(
        pilot: &mut Pilot,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        drawing: &Drawing,
    ) -> [u8; 4] {
        let texture = pilot.draw(drawing, SIZE).expect("Bevy's picture");
        assert_eq!([texture.width(), texture.height()], SIZE);
        let pixels = crate::gpu::read_texture(device, queue, &texture, SIZE);
        let at = ((SIZE[1] / 2 * SIZE[0] + SIZE[0] / 2) * 4) as usize;
        pixels[at..at + 4].try_into().unwrap()
    }

    /// In a view already drawn, new faces, a new shape and a new look show on the very next
    /// picture: the window draws only when something changes, so a change Bevy readied an update
    /// late would not show until the next one.
    #[test]
    fn a_change_shows_on_the_next_picture() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let background = [200, 120, 40, 255];
        let mut view = drawing(StandardView::Top, Vec::new());
        for _ in 0..3 {
            middle(&mut pilot, &device, &queue, &view);
        }
        view.faces = Arc::new(square([0.0, 0.0, 1.0], [0.2, 0.6, 0.3]));
        let shown = middle(&mut pilot, &device, &queue, &view);
        assert_ne!(shown, background, "new faces show at once");
        view.faces = Arc::default();
        middle(&mut pilot, &device, &queue, &view);
        let slab = curva_kernel::Body::cuboid([-5.0e4, -5.0e4, -1.0], [1.0e5, 1.0e5, 2.0]).unwrap();
        view.shapes = Arc::new(vec![crate::PlacedShape {
            object: 0,
            colour: [0.6; 3],
            mesh: slab.shared_mesh().unwrap(),
            placement: slab.placement(),
            colours: None,
            kind: crate::FaceKind::Nurbs,
            closed: true,
        }]);
        let shown = middle(&mut pilot, &device, &queue, &view);
        assert_ne!(shown, background, "a new shape shows at once");
        // Massing lights by the sun with shadows; Ghosted draws see-through.
        for massing in [true, false] {
            view.style = if massing {
                crate::Style::massing()
            } else {
                crate::Style::ghosted()
            };
            let first = middle(&mut pilot, &device, &queue, &view);
            for _ in 0..3 {
                middle(&mut pilot, &device, &queue, &view);
            }
            let settled = middle(&mut pilot, &device, &queue, &view);
            assert_eq!(first, settled, "a new look shows at once");
        }
    }

    /// Faces past the largest buffer the device allows still draw (the *Meshes* scene, 15.7
    /// million triangles, drew nothing at all): on a device whose buffers hold at most 8 MB,
    /// 120,000 triangles of one object (8.6 MB) give a picture, background and all.
    #[test]
    fn faces_larger_than_a_buffer_still_draw() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot_within(8 * 1024 * 1024) else {
            return;
        };
        let mut faces = Vec::new();
        for i in 0..120_000_u32 {
            let (x, y) = (
                (i % 400) as f32 * 10.0 - 2000.0,
                (i / 400) as f32 * 10.0 - 1500.0,
            );
            for (dx, dy) in [(0.0, 0.0), (9.0, 0.0), (0.0, 9.0)] {
                faces.push(MeshVertex {
                    position: [x + dx, y + dy, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    colour: [0.6; 3],
                    object: 0,
                    kind: crate::FaceKind::Given,
                });
            }
        }
        let view = drawing(StandardView::Top, faces);
        for _ in 0..3 {
            pilot.draw(&view, SIZE);
        }
        let texture = pilot.draw(&view, SIZE).expect("Bevy's picture");
        let pixels = crate::gpu::read_texture(&device, &queue, &texture, SIZE);
        assert_eq!(pixels[3], 255, "the picture is drawn, not left empty");
    }

    /// As [`pilot`], on a device whose buffers hold at most `most_bytes`.
    fn pilot_within(most_bytes: u64) -> Option<(Pilot, wgpu::Device, wgpu::Queue)> {
        crate::census::note("device");
        let (instance, adapter) = crate::timer::headless_adapter().ok()?;
        let mut descriptor = crate::device_descriptor(&adapter, true);
        descriptor.required_limits.max_buffer_size = most_bytes;
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor)).ok()?;
        let seed = PilotSeed { instance, adapter };
        let pilot = Pilot::new(&seed, &device, &queue, wgpu::TextureFormat::Rgba8Unorm);
        Some((pilot, device, queue))
    }

    /// Copies of one solid are drawn from one Bevy mesh, each at its placement (#153): the copy
    /// over the middle shows there; moved away, the middle shows the background, the mesh still
    /// held once; with no copies left, the mesh is let go.
    #[test]
    fn copies_of_a_solid_share_one_mesh() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let slab = curva_kernel::Body::cuboid([-5.0e4, -5.0e4, -1.0], [1.0e5, 1.0e5, 2.0]).unwrap();
        let away = slab.translated([1.0e6, 0.0, 0.0]);
        let copy = |body: &curva_kernel::Body| crate::PlacedShape {
            object: 0,
            colour: [0.6; 3],
            mesh: body.shared_mesh().unwrap(),
            placement: body.placement(),
            colours: None,
            kind: crate::FaceKind::Nurbs,
            closed: true,
        };
        let mut view = drawing(StandardView::Top, Vec::new());
        view.shapes = Arc::new(vec![copy(&slab), copy(&away)]);
        let shown = middle(&mut pilot, &device, &queue, &view);
        assert_ne!(shown, [200, 120, 40, 255], "the copy over the middle shows");
        assert_eq!(pilot.meshes.1.len(), 1, "two copies, one mesh");
        view.shapes = Arc::new(vec![copy(&away), copy(&away)]);
        let moved = middle(&mut pilot, &device, &queue, &view);
        assert_eq!(moved, [200, 120, 40, 255], "both copies moved away");
        assert_eq!(pilot.meshes.1.len(), 1);
        view.shapes = Arc::default();
        middle(&mut pilot, &device, &queue, &view);
        assert_eq!(pilot.meshes.1.len(), 0, "no copies, no mesh");
    }

    /// The *Far* check on Bevy's surfaces (#225): a box 500 km from the origin, in a window scene
    /// measured from its own origin and seen by the camera measured the same way, gives the
    /// picture the box gives at the origin. Measured from the origin, Bevy's single precision
    /// would step by 32 mm out there.
    #[test]
    fn far_from_the_origin_bevy_draws_as_at_the_origin() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let mut picture_at = |offset: [f64; 3]| {
            let mut doc = curva_document::Document::default();
            let corner = [offset[0] - 3.0, offset[1] - 4.0, offset[2]];
            doc.add_body(curva_kernel::Body::cuboid(corner, [6.0, 8.0, 5.0]).unwrap());
            let outlines = crate::Outlines::of(doc.state());
            let parts = crate::SceneParts::shared(&outlines);
            let mut camera = StandardView::Perspective.camera();
            let (low, high) = outlines.bounds().unwrap();
            camera.frame(low, high);
            let camera = camera.measured_from(parts.origin);
            let mut view = drawing(StandardView::Perspective, parts.faces.clone());
            view.shapes = Arc::new(parts.shapes.clone());
            view.objects = Arc::new(parts.objects.clone());
            view.matrix = camera.matrix(f64::from(SIZE[0]) / f64::from(SIZE[1]));
            view.light = camera.forward().map(|value| value as f32);
            view.camera = camera;
            // Bevy's first picture of a new scene comes ready on a later update.
            for _ in 0..3 {
                pilot.draw(&view, SIZE);
            }
            let texture = pilot.draw(&view, SIZE).expect("Bevy's picture");
            crate::gpu::read_texture(&device, &queue, &texture, SIZE)
        };
        let near = picture_at([0.0; 3]);
        let far = picture_at([5.0e8, 5.0e8, 0.0]);
        let shown = near.chunks(4).filter(|p| p[..3] != [200, 120, 40]).count();
        assert!(shown > 200, "the box shows: {shown} pixels");
        let differing = near
            .chunks(4)
            .zip(far.chunks(4))
            .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 2))
            .count();
        assert!(differing <= 8, "{differing} pixels differ");
    }

    /// A box standing on a slab, `scale` millimetres to the unit, seen in perspective and framed
    /// whole, as a window scene measured from its own origin.
    fn slab_and_box(scale: f64) -> Drawing {
        let mut doc = curva_document::Document::default();
        let box_at = |corner: [f64; 3], size: [f64; 3]| {
            curva_kernel::Body::cuboid(corner.map(|v| v * scale), size.map(|v| v * scale)).unwrap()
        };
        doc.add_body(box_at([-10.0, -10.0, -0.5], [20.0, 20.0, 0.5]));
        doc.add_body(box_at([-2.0, -2.0, 0.0], [4.0, 4.0, 6.0]));
        let outlines = crate::Outlines::of(doc.state());
        let parts = crate::SceneParts::shared(&outlines);
        let mut camera = StandardView::Perspective.camera();
        let (low, high) = outlines.bounds().unwrap();
        camera.frame(low, high);
        let camera = camera.measured_from(parts.origin);
        let mut view = drawing(StandardView::Perspective, parts.faces.clone());
        view.shapes = Arc::new(parts.shapes.clone());
        view.objects = Arc::new(parts.objects.clone());
        view.matrix = camera.matrix(f64::from(SIZE[0]) / f64::from(SIZE[1]));
        view.light = camera.forward().map(|value| value as f32);
        view.camera = camera;
        view
    }

    /// Bevy's whole picture of `view`, once Bevy has had the updates a new scene needs.
    fn whole_picture(
        pilot: &mut Pilot,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &Drawing,
    ) -> Vec<u8> {
        for _ in 0..3 {
            pilot.draw(view, SIZE);
        }
        let texture = pilot.draw(view, SIZE).expect("Bevy's picture");
        crate::gpu::read_texture(device, queue, &texture, SIZE)
    }

    /// How many pixels of two pictures differ by more than `by` in some channel.
    fn differing(a: &[u8], b: &[u8], by: u8) -> usize {
        a.chunks(4)
            .zip(b.chunks(4))
            .filter(|(p, q)| p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > by))
            .count()
    }

    /// Bevy's settings follow the model's size in millimetres, not Bevy's metre defaults (spec
    /// `display-on-bevy.md` step 4): a box standing on a slab, casting its shadow in the Sunlit
    /// look, drawn 10 mm across and then 10 km across in the same view, framed alike, gives the
    /// same picture.
    #[test]
    fn a_model_draws_alike_at_any_size() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        pilot.look = Look {
            lighting: Lighting::Sunlit,
            shadows: true,
            occlusion: None,
            ..Look::default()
        };
        let small = whole_picture(&mut pilot, &device, &queue, &slab_and_box(1.0));
        let large = whole_picture(&mut pilot, &device, &queue, &slab_and_box(1.0e6));
        let shown = small.chunks(4).filter(|p| p[..3] != [200, 120, 40]).count();
        assert!(shown > 200, "the model shows: {shown} pixels");
        let apart = differing(&small, &large, 6);
        assert!(apart <= shown / 50, "{apart} of {shown} pixels differ");
    }

    /// Turning a view Sunlit without moving it sets its shadows for the model's size, as a view
    /// that was Sunlit from the start has them: a 10 km model, where Bevy's metre defaults would
    /// lose the shadow.
    #[test]
    fn turning_sunlit_sets_the_shadows_for_the_model() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let view = slab_and_box(1.0e6);
        let sunlit = Look {
            lighting: Lighting::Sunlit,
            shadows: true,
            occlusion: None,
            ..Look::default()
        };
        pilot.look = sunlit;
        let from_the_start = whole_picture(&mut pilot, &device, &queue, &view);
        // Shadows set for a 10 mm model, then the 10 km one in Studio, then turned Sunlit without
        // moving: its shadows must be set again for its size.
        whole_picture(&mut pilot, &device, &queue, &slab_and_box(1.0));
        pilot.look = Look::default();
        whole_picture(&mut pilot, &device, &queue, &view);
        pilot.look = sunlit;
        let turned = whole_picture(&mut pilot, &device, &queue, &view);
        let apart = differing(&from_the_start, &turned, 6);
        assert!(apart <= 8, "{apart} pixels differ");
    }

    /// A style's Shadows layer casts shadows from the view's sun whatever the lighting (#226,
    /// spec `views-and-styles.md` §2.1): in the Studio look, a box standing on a slab casts its
    /// shadow once the layer is on, and none while it is off, with the faces as bright as before
    /// (only darker pixels change); in the Sunlit look, the sun casts one only while it is on.
    #[test]
    fn the_shadows_layer_casts_shadows_from_the_views_sun() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let plain = slab_and_box(1.0);
        let mut shadowed = plain.clone();
        shadowed.style.shadows = true;
        // Full shadows, plain to see: how dark they are is `tests/shadows.rs`'s.
        shadowed.style.shadow_tone = crate::ShadowTone::default();
        for lighting in [Lighting::Studio, Lighting::Sunlit] {
            pilot.look = Look {
                lighting,
                ..Look::default()
            };
            let without = whole_picture(&mut pilot, &device, &queue, &plain);
            let with = whole_picture(&mut pilot, &device, &queue, &shadowed);
            // Only darker: a shadow adds nothing.
            let darker = with
                .chunks(4)
                .zip(without.chunks(4))
                .filter(|(w, o)| (0..3).all(|c| w[c] <= o[c]) && (0..3).any(|c| w[c] + 12 < o[c]))
                .count();
            assert!(darker > 15, "{lighting:?}: {darker} pixels in shadow");
            assert!(
                differing(&with, &without, 12) <= darker + 8,
                "{lighting:?}: only the shadow differs"
            );
            assert_eq!(
                whole_picture(&mut pilot, &device, &queue, &plain),
                without,
                "{lighting:?}: turned off again, no shadow"
            );
        }
    }

    /// A style's Ambient occlusion layer darkens where surfaces meet, on a card that draws it
    /// (#226): a box standing on a slab darkens the slab round its foot, and turned off again
    /// the picture is as before. On a card that cannot, the picture is unchanged.
    #[test]
    fn the_ambient_occlusion_layer_darkens_where_surfaces_meet() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let plain = slab_and_box(1.0);
        let mut occluded = plain.clone();
        // The box is 4 mm wide and 6 mm tall.
        occluded.style.occlusion = Some(crate::Occlusion {
            spread: 3.0,
            strength: 0.45,
            colour: [0.0; 3],
        });
        let without = whole_picture(&mut pilot, &device, &queue, &plain);
        let with = whole_picture(&mut pilot, &device, &queue, &occluded);
        if pilot.can_occlude {
            let darker = with
                .chunks(4)
                .zip(without.chunks(4))
                .filter(|(w, o)| (0..3).all(|c| w[c] + 8 < o[c]))
                .count();
            assert!(darker > 15, "{darker} pixels darker");
        } else {
            assert_eq!(with, without, "no ambient occlusion on this card");
        }
        assert_eq!(
            whole_picture(&mut pilot, &device, &queue, &plain),
            without,
            "turned off again, as before"
        );
    }

    /// A new selection recolours only the objects whose selection changed (step 5), and does so
    /// rightly: a copy over the middle turns the selection colour when its object is picked, and
    /// back when another object is picked instead, then when nothing is.
    #[test]
    fn a_new_selection_recolours_what_changed() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let slab = curva_kernel::Body::cuboid([-5.0e4, -5.0e4, -1.0], [1.0e5, 1.0e5, 2.0]).unwrap();
        let away = slab.translated([1.0e6, 0.0, 0.0]);
        let copy = |body: &curva_kernel::Body, object: u32| crate::PlacedShape {
            object,
            colour: [0.6; 3],
            mesh: body.shared_mesh().unwrap(),
            placement: body.placement(),
            colours: None,
            kind: crate::FaceKind::Nurbs,
            closed: true,
        };
        let mut view = drawing(StandardView::Top, Vec::new());
        view.objects = Arc::new(vec![7, 8]);
        view.shapes = Arc::new(vec![copy(&slab, 0), copy(&away, 1)]);
        let plain = middle(&mut pilot, &device, &queue, &view);
        view.selection = Arc::new(vec![7]);
        let picked = middle(&mut pilot, &device, &queue, &view);
        // Washed in the selection's colour, not painted over with it.
        let orange = |p: [u8; 4]| p[0] > p[2] + 30;
        assert!(orange(picked), "picked: {picked:?}");
        assert!(!orange(plain), "plain: {plain:?}");
        view.selection = Arc::new(vec![8]);
        assert_eq!(middle(&mut pilot, &device, &queue, &view), plain);
        view.selection = Arc::new(vec![7, 8]);
        assert_eq!(middle(&mut pilot, &device, &queue, &view), picked);
        view.selection = Arc::default();
        assert_eq!(middle(&mut pilot, &device, &queue, &view), plain);
    }

    /// An object the view hides by its own layers leaves the picture, stays out of it when its
    /// copies are made again, and comes back when the view shows it again.
    #[test]
    fn an_object_the_view_hides_is_not_drawn() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let slab = curva_kernel::Body::cuboid([-5.0e4, -5.0e4, -1.0], [1.0e5, 1.0e5, 2.0]).unwrap();
        let copy = |colour: [f32; 3]| crate::PlacedShape {
            object: 0,
            colour,
            mesh: slab.shared_mesh().unwrap(),
            placement: slab.placement(),
            colours: None,
            kind: crate::FaceKind::Nurbs,
            closed: true,
        };
        let mut view = drawing(StandardView::Top, Vec::new());
        view.objects = Arc::new(vec![7]);
        let empty = middle(&mut pilot, &device, &queue, &view);
        view.shapes = Arc::new(vec![copy([0.6; 3])]);
        let shown = middle(&mut pilot, &device, &queue, &view);
        assert_ne!(shown, empty);
        view.hidden = Arc::new(vec![7]);
        assert_eq!(middle(&mut pilot, &device, &queue, &view), empty);
        view.shapes = Arc::new(vec![copy([0.9, 0.1, 0.1])]);
        assert_eq!(middle(&mut pilot, &device, &queue, &view), empty);
        view.shapes = Arc::new(vec![copy([0.6; 3])]);
        view.hidden = Arc::default();
        assert_eq!(middle(&mut pilot, &device, &queue, &view), shown);
    }

    /// Every `// CUSTOM BEVY PART:` mark has a row in `docs/bevy/custom-parts.md`, and every row a
    /// mark (decision 0030), as the kernel's custom operations are kept.
    #[test]
    fn custom_bevy_parts_match_their_list() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let list = std::fs::read_to_string(root.join("docs/bevy/custom-parts.md")).unwrap();
        let rows: std::collections::BTreeSet<String> = list
            .lines()
            .skip_while(|line| !line.starts_with("| Part | Code"))
            .skip(2)
            .take_while(|line| line.starts_with("| "))
            .map(|line| line.split('|').nth(1).unwrap().trim().to_owned())
            .collect();
        let mut marks = std::collections::BTreeSet::new();
        let mut stack = vec![root.join("crates")];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for line in text.lines() {
                        if let Some(name) = line.trim().strip_prefix("// CUSTOM BEVY PART: ") {
                            marks.insert(name.trim().to_owned());
                        }
                    }
                }
            }
        }
        assert_eq!(marks, rows, "marks in the code and rows in the list differ");
    }

    /// With nothing to show, a view's picture is its background colour, made by Bevy on a device
    /// Curva made; a new size makes a new picture.
    #[test]
    fn pilot_draws_the_background_on_curvas_device() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let empty = drawing(StandardView::Top, Vec::new());
        let texture = pilot.draw(&empty, SIZE).expect("Bevy's picture");
        let pixels = crate::gpu::read_texture(&device, &queue, &texture, SIZE);
        for pixel in pixels.chunks(4) {
            assert_eq!(pixel, [200, 120, 40, 255]);
        }
        let texture = pilot.draw(&empty, [32, 32]).expect("resized");
        assert_eq!([texture.width(), texture.height()], [32, 32]);
    }

    /// When the graphics card refuses work on Curva's device, Bevy stops drawing, and Curva knows
    /// why rather than showing stale or blank pictures without a word (#1028).
    #[test]
    fn a_refusal_by_the_card_stops_bevy_and_says_why() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, _queue)) = pilot() else {
            return;
        };
        let empty = drawing(StandardView::Top, Vec::new());
        assert!(pilot.draw(&empty, SIZE).is_some());
        assert_eq!(pilot.failure(), None);
        // A buffer both read and written by the processor is refused without a feature Curva
        // never asks for.
        drop(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("refused on purpose"),
            size: 4,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::MAP_WRITE,
            mapped_at_creation: false,
        }));
        // Bevy reads the refusal at the start of its next update.
        let _ = pilot.draw(&empty, SIZE);
        let reason = pilot.failure().expect("Bevy's failure kept");
        assert!(reason.starts_with("Validation: "), "{reason}");
        assert!(reason.contains("refused on purpose"), "{reason}");
        assert!(pilot.draw(&empty, SIZE).is_none());
        assert!(pilot.last_picture(empty.slot).is_none());
        assert!(crate::bevy_failure().is_some());
    }

    /// Behind the scene is Curva's own background: its top colour at the top, its bottom colour
    /// at the bottom, blended between as Curva blends it.
    #[test]
    fn views_keep_curvas_background() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let mut view = drawing(StandardView::Perspective, Vec::new());
        view.background = epaint::Color32::from_rgb(200, 210, 220);
        view.background_low = epaint::Color32::from_rgb(40, 50, 60);
        let texture = pilot.draw(&view, SIZE).expect("Bevy's picture");
        let pixels = crate::gpu::read_texture(&device, &queue, &texture, SIZE);
        let at = |row: u32| {
            let i = ((row * SIZE[0] + SIZE[0] / 2) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        };
        let near = |a: [u8; 3], b: [u8; 3], by: u8| (0..3).all(|c| a[c].abs_diff(b[c]) <= by);
        assert!(near(at(0), [200, 210, 220], 6), "top {:?}", at(0));
        assert!(
            near(at(SIZE[1] - 1), [40, 50, 60], 6),
            "bottom {:?}",
            at(SIZE[1] - 1)
        );
        assert!(
            near(at(SIZE[1] / 2), [120, 130, 140], 6),
            "middle {:?}",
            at(SIZE[1] / 2)
        );
    }

    /// A style whose background is paper draws the Background layer's grain (#226): lighter and
    /// darker specks behind the model, fixed to the view's pixels, and not on its faces.
    #[test]
    fn a_paper_background_shows_its_grain_behind_the_model() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        // A paper beige, with the Background layer's grain at `grain`.
        let paper = |grain: f32| {
            let mut view = curva_document::style::ViewStyle::shaded();
            view.background.fill = curva_document::style::Fill::Paper;
            view.background.top = curva_document::style::Colour([239, 233, 223]);
            view.background.grain = grain;
            crate::Style::of(&view)
        };
        let background = |grain: f32| {
            let mut view = drawing(StandardView::Top, Vec::new());
            view.style = paper(grain);
            view.background = epaint::Color32::from_rgb(239, 233, 223);
            view.background_low = view.background;
            view
        };
        let shades = |pixels: &[u8]| -> std::collections::BTreeSet<u8> {
            pixels
                .chunks(4)
                .filter(|pixel| pixel[3] == 255)
                .map(|pixel| pixel[0])
                .collect()
        };
        let mean = |pixels: &[u8]| -> f64 {
            let all: f64 = pixels
                .chunks(4)
                .filter(|pixel| pixel[3] == 255)
                .map(|pixel| f64::from(pixel[0]))
                .sum();
            all / f64::from(SIZE[0] * SIZE[1])
        };
        let texture = pilot.draw(&background(0.0), SIZE).expect("Bevy's picture");
        let plain = crate::gpu::read_texture(&device, &queue, &texture, SIZE);
        let texture = pilot.draw(&background(0.6), SIZE).expect("Bevy's picture");
        let grained = crate::gpu::read_texture(&device, &queue, &texture, SIZE);
        assert_eq!(shades(&plain).len(), 1, "no grain: one flat colour");
        assert!(
            shades(&grained).len() > 8,
            "the grain scatters the paper: {:?}",
            shades(&grained)
        );
        assert!(
            (mean(&plain) - mean(&grained)).abs() < 4.0,
            "lighter and darker specks: {} against {}",
            mean(&plain),
            mean(&grained)
        );
        // The grain lies behind the model: a face in front keeps its colour.
        let mut face = |grain: f32| {
            let mut view = drawing(StandardView::Top, square([0.0, 0.0, 1.0], [0.6; 3]));
            view.style = paper(grain);
            view.background = epaint::Color32::from_rgb(239, 233, 223);
            view.background_low = view.background;
            middle(&mut pilot, &device, &queue, &view)
        };
        assert_eq!(face(0.6), face(0.0), "the face is not grained");
    }

    /// Curva's lines on a view Bevy draws are hidden behind Bevy's surfaces exactly as behind
    /// Curva's own: seen from above, a red line just above a grey face shows, a blue line just
    /// below it does not. Drawn through the window's own path (`Drawing::prepare`).
    #[test]
    fn lines_on_bevy_views_hide_behind_bevy_surfaces() {
        lines_hide_behind_bevy_surfaces(None);
    }

    /// So they are in a view with ambient occlusion, whose depth has one sample per pixel where
    /// others have four (`gpu/depth.rs`), on a card that draws it.
    #[test]
    fn lines_hide_behind_bevy_surfaces_with_ambient_occlusion() {
        lines_hide_behind_bevy_surfaces(Some(5.0));
    }

    /// A red line above a face shows and a blue one below it does not, in a view whose Ambient
    /// occlusion layer reaches `occlusion` millimetres, or has none.
    fn lines_hide_behind_bevy_surfaces(occlusion: Option<f32>) {
        use egui_wgpu::CallbackTrait;
        let _turn = one_at_a_time();
        let Ok(shared) = crate::shared_device::get(crate::shared_device::Kind::Extras) else {
            return;
        };
        let (device, queue) = (shared.device, shared.queue);
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut resources = egui_wgpu::CallbackResources::default();
        resources.insert(crate::LineRenderer::new(&device, format));
        resources.insert(PilotSeed {
            instance: shared.instance,
            adapter: shared.adapter,
        });
        let mut lines = Vec::new();
        let (red, blue) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        crate::lines::segment_with(&mut lines, [-1.0e5, 0.0, 10.0], [0.0, 0.0, 10.0], red, 4.0);
        crate::lines::segment_with(
            &mut lines,
            [0.0, 0.0, -10.0],
            [1.0e5, 0.0, -10.0],
            blue,
            4.0,
        );
        let mut view = drawing(StandardView::Top, square([0.0, 0.0, 1.0], [0.6; 3]));
        view.style.occlusion = occlusion.map(|spread| crate::Occlusion {
            spread,
            strength: 0.45,
            colour: [0.0; 3],
        });
        view.scene = Arc::new(lines);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: SIZE,
            pixels_per_point: 1.0,
        };
        // Twice: Bevy's first picture of a new view comes ready on its second update.
        for frame in 0..2 {
            view.frame = frame;
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            let extra = view.prepare(&device, &queue, &screen, &mut encoder, &mut resources);
            queue.submit(extra.into_iter().chain([encoder.finish()]));
        }
        let renderer = resources.get_mut::<crate::LineRenderer>().unwrap();
        let target = renderer.compositor.target(&device, SIZE);
        let pixels = crate::gpu::read_texture(&device, &queue, target.colour.texture(), SIZE);
        let row = SIZE[1] / 2;
        let along = |x: u32| {
            let i = ((row * SIZE[0] + x) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        };
        let left = (0..SIZE[0] / 2)
            .map(along)
            .filter(|p| p[0] > 200 && p[2] < 80)
            .count();
        let right = (SIZE[0] / 2..SIZE[0])
            .map(along)
            .filter(|p| p[2] > 200 && p[0] < 80)
            .count();
        assert!(left > 10, "the red line above the face should show");
        assert_eq!(right, 0, "the blue line below the face should be hidden");
        // Raised above the face, the blue line shows: it was hidden by the face, not missing.
        let mut lines = Vec::new();
        crate::lines::segment_with(&mut lines, [0.0, 0.0, 10.0], [1.0e5, 0.0, 10.0], blue, 4.0);
        view.scene = Arc::new(lines);
        view.frame = 2;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let extra = view.prepare(&device, &queue, &screen, &mut encoder, &mut resources);
        queue.submit(extra.into_iter().chain([encoder.finish()]));
        let renderer = resources.get_mut::<crate::LineRenderer>().unwrap();
        let target = renderer.compositor.target(&device, SIZE);
        let pixels = crate::gpu::read_texture(&device, &queue, target.colour.texture(), SIZE);
        let shown = (SIZE[0] / 2..SIZE[0])
            .map(|x| {
                let i = ((row * SIZE[0] + x) * 4) as usize;
                [pixels[i], pixels[i + 1], pixels[i + 2]]
            })
            .filter(|p| p[2] > 200 && p[0] < 80)
            .count();
        assert!(shown > 10, "the blue line above the face should show");
    }

    /// A clipping plane cuts Bevy's surfaces as it cuts Curva's: a grey face seen from above,
    /// cut by a plane through the middle, shows the background where it is cut away.
    #[test]
    fn clipping_planes_cut_bevy_surfaces() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let mut view = drawing(StandardView::Top, square([0.0, 0.0, 1.0], [0.6; 3]));
        // Cuts away where x > 0: the right half of the picture seen from above.
        view.clips = vec![[1.0, 0.0, 0.0, 0.0]];
        let texture = pilot.draw(&view, SIZE).expect("Bevy's picture");
        let pixels = crate::gpu::read_texture(&device, &queue, &texture, SIZE);
        let at = |x: u32| {
            let i = (((SIZE[1] / 2) * SIZE[0] + x) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        };
        let (kept, cut) = (at(SIZE[0] / 4), at(SIZE[0] * 3 / 4));
        assert_eq!(kept[0], kept[2], "the kept half is the grey face: {kept:?}");
        assert_eq!(cut, [200, 120, 40], "the cut half shows the background");
    }

    /// A command's live preview of the surfaces it makes shows on a view Bevy draws, in the
    /// preview colour and half see-through, and goes when the command has none.
    #[test]
    fn previews_show_half_see_through() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let mut view = drawing(StandardView::Top, Vec::new());
        view.preview_faces = Arc::new(square([0.0, 0.0, 1.0], crate::PREVIEW_COLOUR));
        let shown = middle(&mut pilot, &device, &queue, &view);
        // Orange over the orange-brown background, but not opaque preview orange.
        assert_ne!(&shown[..3], &[200, 120, 40], "the preview shows");
        view.preview_faces = Arc::default();
        let gone = middle(&mut pilot, &device, &queue, &view);
        assert_eq!(&gone[..3], &[200, 120, 40], "the preview goes");
    }

    /// How many pipelines Bevy has made so far.
    fn pipelines_made(pilot: &Pilot) -> usize {
        pilot.pipelines()
    }

    /// #699: the first preview needs no new pipeline: Bevy readied it as the view was made, so a
    /// command's first preview does not stop Curva while Bevy makes one (seconds on Windows).
    #[test]
    fn the_first_preview_needs_no_new_pipeline() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let mut view = drawing(StandardView::Top, Vec::new());
        for _ in 0..3 {
            middle(&mut pilot, &device, &queue, &view);
        }
        let before = pipelines_made(&pilot);
        assert!(before > 0, "Bevy made its pipelines");
        view.preview_faces = Arc::new(square([0.0, 0.0, 1.0], crate::PREVIEW_COLOUR));
        let shown = middle(&mut pilot, &device, &queue, &view);
        assert_ne!(&shown[..3], &[200, 120, 40], "the preview shows");
        assert_eq!(
            pipelines_made(&pilot),
            before,
            "no pipeline made for the first preview"
        );
    }

    /// In the Studio look a white face is light grey, as in Rhino's Shaded, but not burnt out:
    /// lighter seen from above (lit from the viewer, from above and by the sky) than from the
    /// front, and grey, not tinted.
    #[test]
    fn faces_are_lit_brightly_but_not_burnt_out() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let top = middle(
            &mut pilot,
            &device,
            &queue,
            &drawing(StandardView::Top, square([0.0, 0.0, 1.0], [1.0; 3])),
        );
        let front = middle(
            &mut pilot,
            &device,
            &queue,
            &drawing(StandardView::Front, square([0.0, -1.0, 0.0], [1.0; 3])),
        );
        println!("top {top:?}, front {front:?}");
        for (pixel, range) in [(top, 210..=250), (front, 175..=230)] {
            assert!(range.contains(&pixel[0]), "{pixel:?} outside {range:?}");
            assert!(
                pixel[0] == pixel[1] && pixel[1] == pixel[2],
                "tinted: {pixel:?}"
            );
        }
        assert!(
            top[0] > front[0],
            "top {top:?} not lighter than front {front:?}"
        );
    }

    /// Selecting turns a face the selection colour; Wireframe hides it; Ghosted lets the
    /// background show through.
    #[test]
    fn faces_follow_selection_and_display_mode() {
        let _turn = one_at_a_time();
        let Some((mut pilot, device, queue)) = pilot() else {
            return;
        };
        let grey = [0.6; 3];
        let mut view = drawing(StandardView::Top, square([0.0, 0.0, 1.0], grey));
        let plain = middle(&mut pilot, &device, &queue, &view);
        assert_eq!(plain[0], plain[2], "grey: {plain:?}");
        view.selection = Arc::new(vec![7]);
        let picked = middle(&mut pilot, &device, &queue, &view);
        assert!(picked[0] > picked[2] + 30, "selection colour: {picked:?}");
        view.selection = Arc::default();
        view.style = crate::Style::ghosted();
        let ghosted = middle(&mut pilot, &device, &queue, &view);
        assert!(
            ghosted[0] > plain[0] && ghosted[2] < plain[2],
            "background through: {ghosted:?}"
        );
        view.style = crate::Style::wireframe();
        assert_eq!(
            middle(&mut pilot, &device, &queue, &view),
            [200, 120, 40, 255]
        );
        // Faces with no object number still draw.
        let mut loose = square([0.0, 0.0, 1.0], grey);
        for corner in &mut loose {
            corner.object = NO_OBJECT;
        }
        let shown = middle(
            &mut pilot,
            &device,
            &queue,
            &drawing(StandardView::Top, loose),
        );
        assert_eq!(shown, plain);
    }
}
