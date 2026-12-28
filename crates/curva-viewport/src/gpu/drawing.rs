//! One frame of the viewport, drawn into the window by egui.

use crate::pilot::{BevyPicture, Pilot, PilotSeed};
use crate::{MeshVertex, Vertex};
use egui_wgpu::wgpu;
use std::sync::Arc;

use super::{LineRenderer, PIXELS_PER_MM};

/// One frame of the viewport, handed to the window's drawing.
#[derive(Clone)]
pub struct Drawing {
    /// Which view this is, below [`VIEW_SLOTS`].
    pub slot: usize,
    /// This view's grid and axes.
    pub grid: Arc<Vec<Vertex>>,
    /// The objects' lines: curves, and the edges of surfaces and solids.
    pub scene: Arc<Vec<Vertex>>,
    /// The faces of surfaces and solids, drawn when the view is shaded.
    pub faces: Arc<Vec<MeshVertex>>,
    /// The hatch patterns' lines where clipping planes cut this view's solids (#284), drawn as
    /// given.
    pub section_lines: Arc<Vec<Vertex>>,
    /// Surfaces and solids drawn from the mesh they share with their copies, each at its
    /// placement ([`crate::SceneParts::shared`]); views drawn by Bevy hold each mesh once.
    pub shapes: Arc<Vec<crate::PlacedShape>>,
    /// Whole circles drawn from their centre and axes ([`crate::SceneParts::shared`]), out of
    /// `scene`.
    pub circles: Arc<Vec<crate::PlacedCircle>>,
    /// The turns of curved faces ([`crate::SceneParts::shared`]), drawing their silhouettes where
    /// the style's faces hide nothing.
    pub turns: Arc<Vec<crate::PlacedTurn>>,
    /// Big meshes' turns, held once each ([`crate::SceneParts::big_turns`]).
    pub big_turns: Arc<Vec<crate::PlacedBigTurns>>,
    /// Meshes' wires, each mesh's points held once ([`crate::SceneParts::mesh_wires`]).
    pub mesh_wires: Arc<Vec<crate::PlacedWires>>,
    /// Which object each number in `scene` and `faces` stands for ([`crate::SceneParts`]);
    /// empty when their vertices carry no numbers.
    pub objects: Arc<Vec<u64>>,
    /// The selected objects, drawn in the selection colour through the selection table.
    pub selection: Arc<Vec<u64>>,
    /// The objects this view hides by its own layers, drawn through the selection table.
    pub hidden: Arc<Vec<u64>>,
    /// The live preview.
    pub overlay: Arc<Vec<Vertex>>,
    /// The live preview's surfaces and solids, ghosted ([`crate::ghost_faces`]).
    pub preview_faces: Arc<Vec<MeshVertex>>,
    /// The camera.
    pub matrix: [[f32; 4]; 4],
    /// The direction the camera looks, of length 1, which lights the faces.
    pub light: [f32; 3],
    /// Clipping planes cutting this view, each `[nx, ny, nz, d]`, cutting away where
    /// `n·p + d > 0`; at most [`MOST_CLIPS`] are used.
    pub clips: Vec<[f32; 4]>,
    /// How this view draws the model: its visualisation style ([`crate::Style`]). The
    /// background is the caller's.
    pub style: crate::Style,
    /// Where the view is in the window, in points.
    pub area: epaint::Rect,
    /// The window's frame number, so the first view drawn in a frame clears the scene texture.
    pub frame: u64,
    /// Behind the model.
    pub background: epaint::Color32,
    /// The 3D background's colour at the bottom, which it shades to from `background` at the
    /// top.
    pub background_low: epaint::Color32,
    /// The camera `matrix` was made from, for views Bevy draws.
    pub camera: crate::Camera,
    /// Frames, in points, to draw this view again over what is there, from the picture Bevy
    /// already made of it this frame: a sheet's objects over its details, as Rhino draws them
    /// (#826). Empty for a view drawn the ordinary way.
    pub over: Vec<epaint::Rect>,
}

impl Drawing {
    /// Curva's part of drawing this view, on Bevy's `picture` of it.
    fn draw_on(
        &self,
        picture: Option<BevyPicture>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let bevy_failed = picture.is_none()
            && resources
                .get::<Pilot>()
                .is_some_and(|pilot| pilot.failure().is_some());
        let Some(renderer) = resources.get_mut::<LineRenderer>() else {
            return Vec::new();
        };
        // The size of a pixel in the view's clip space, and of a millimetre in pixels, for widths.
        let pixels = self.area.size() * screen.pixels_per_point;
        let pixel = [
            2.0 / pixels.x.max(1.0),
            2.0 / pixels.y.max(1.0),
            PIXELS_PER_MM * screen.pixels_per_point,
        ];
        // Drawn into the scene texture now, and copied to the screen when egui paints.
        let size = screen.size_in_pixels;
        let target = renderer.compositor.target(device, size);
        let first = target.cleared != Some(self.frame);
        target.cleared = Some(self.frame);
        let (colour, depth) = (target.colour.clone(), target.depth.clone());
        // The first viewport of a frame clears the whole texture, gaps included.
        if first {
            drop(surfaces_pass(
                encoder,
                &colour,
                &depth,
                Some(self.background),
                None,
            ));
        }
        let Some((low, high)) = self.pixel_area(size, screen.pixels_per_point) else {
            return Vec::new();
        };
        renderer.compositor.set_finish(
            queue,
            self.slot,
            [low.x, low.y, high.x, high.y],
            self.style.finish,
        );
        // Bevy's picture goes to the view's place, then Curva's outlines and lines are drawn on
        // it, hidden by Bevy's depth. After Bevy failed (`pilot/failure.rs`), the lines are
        // drawn on the background alone, so the model still shows.
        let area = [low.x, low.y, high.x - low.x, high.y - low.y];
        if let Some(picture) = &picture {
            copy_bevy_picture(encoder, picture, &colour, size, low);
        } else if !bevy_failed {
            return Vec::new();
        }
        lines_on_bevy(
            renderer,
            (device, queue),
            encoder,
            self,
            picture.as_ref(),
            [&colour, &depth],
            (area, pixel),
        );
        Vec::new()
    }

    /// This sheet's objects drawn again inside each frame in `over`, its details', from the picture
    /// Bevy made of it earlier this frame (#826): its filled letters and marks over the details'
    /// pictures, the paper left out, then its lines. The lines' buffers and table are this
    /// view's, set when it was drawn.
    fn sheet_over_details(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) {
        let size = screen.size_in_pixels;
        let points = screen.pixels_per_point;
        let Some((low, high)) = self.pixel_area(size, points) else {
            return;
        };
        let frames: Vec<[u32; 4]> = self
            .over
            .iter()
            .filter_map(|frame| {
                let (a, b) = (
                    (frame.min * points).max(low),
                    (frame.max * points).min(high),
                );
                // Exactly the pixels the detail's picture was copied to ([`Self::draw_on`]), or it
                // keeps covering the sheet's lines in the first pixel at its top and left.
                let (w, h) = (b.x - a.x, b.y - a.y);
                (w >= 1.0 && h >= 1.0).then_some([a.x as u32, a.y as u32, w as u32, h as u32])
            })
            .collect();
        let picture = resources
            .get::<Pilot>()
            .and_then(|pilot| pilot.last_picture(self.slot));
        let (Some(picture), false) = (picture, frames.is_empty()) else {
            return;
        };
        let Some(format) = resources.get::<LineRenderer>().map(|r| r.compositor.format) else {
            return;
        };
        let over = resources
            .remove::<super::over::SheetOver>()
            .unwrap_or_else(|| super::over::SheetOver::new(device, format));
        let area = [low.x, low.y, high.x - low.x, high.y - low.y];
        if let Some(renderer) = resources.get_mut::<LineRenderer>() {
            let target = renderer.compositor.target(device, size);
            let (colour, depth) = (target.colour.clone(), target.depth.clone());
            let paper = held(self.background, format);
            let targets = [&colour, &depth];
            over.draw(
                (device, queue),
                encoder,
                &picture.colour,
                targets,
                (area, &frames),
                paper,
            );
            let mut pass = lines_pass(encoder, targets, false, None);
            fit(&mut pass, area);
            for &[x, y, w, h] in &frames {
                pass.set_scissor_rect(x, y, w, h);
                renderer.draw_over(&mut pass, self.slot);
            }
        }
        resources.insert(over);
    }

    /// The view's place on a window texture of `size` pixels, its corners in pixels; `None`
    /// when less than a pixel of it shows.
    fn pixel_area(
        &self,
        size: [u32; 2],
        pixels_per_point: f32,
    ) -> Option<(epaint::Pos2, epaint::Pos2)> {
        let low = (self.area.min * pixels_per_point).max(epaint::Pos2::ZERO);
        let high =
            (self.area.max * pixels_per_point).min(epaint::pos2(size[0] as f32, size[1] as f32));
        (high.x - low.x >= 1.0 && high.y - low.y >= 1.0).then_some((low, high))
    }

    /// Bevy's picture of the view, starting Bevy the first time; `None` while Bevy has not made it
    /// yet, or if Bevy cannot start.
    fn bevy_picture(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &egui_wgpu::ScreenDescriptor,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Option<BevyPicture> {
        let (low, high) = self.pixel_area(screen.size_in_pixels, screen.pixels_per_point)?;
        start_bevy(device, queue, resources)?;
        let size = [(high.x - low.x) as u32, (high.y - low.y) as u32];
        resources.get_mut::<Pilot>()?.picture(self, size)
    }
}

impl egui_wgpu::CallbackTrait for Drawing {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if !self.over.is_empty() {
            self.sheet_over_details(device, queue, screen, encoder, resources);
            return Vec::new();
        }
        // Bevy draws and sends its own work to the card first, so its picture is ready for
        // the copy below.
        if !super::frame_log::on() {
            let picture = self.bevy_picture(device, queue, screen, resources);
            return self.draw_on(picture, device, queue, screen, encoder, resources);
        }
        let made = |resources: &egui_wgpu::CallbackResources| {
            resources.get::<Pilot>().map_or(0, Pilot::pipelines)
        };
        // Bevy's time includes any wait for it to start; its count leaves out the pipelines it
        // made while starting.
        let began = std::time::Instant::now();
        start_bevy(device, queue, resources);
        let before = made(resources);
        let picture = self.bevy_picture(device, queue, screen, resources);
        let bevy = (began.elapsed(), made(resources).saturating_sub(before));
        let began = std::time::Instant::now();
        let buffers = self.draw_on(picture, device, queue, screen, encoder, resources);
        super::frame_log::note(self.frame, self.slot, bevy, began.elapsed());
        buffers
    }

    fn paint(
        &self,
        _info: epaint::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(renderer) = resources.get::<LineRenderer>() {
            renderer.compositor.copy_to_screen(pass, self.slot);
        }
    }
}

/// The pass drawing a view's background and surfaces, clearing the texture to `clear` first if
/// given, and keeping its depth for the outline pass and the lines drawn after it.
fn surfaces_pass<'encoder>(
    encoder: &'encoder mut wgpu::CommandEncoder,
    colour: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    clear: Option<epaint::Color32>,
    timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'encoder> {
    // Written as stored, like every colour Curva draws: egui gives the window a texture that
    // is not converted to linear light.
    let channel = |value: u8| f64::from(value) / 255.0;
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("curva viewport"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: colour,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: clear.map_or(wgpu::LoadOp::Load, |background| {
                    wgpu::LoadOp::Clear(wgpu::Color {
                        r: channel(background.r()),
                        g: channel(background.g()),
                        b: channel(background.b()),
                        a: 1.0,
                    })
                }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                // Kept for the outline pass and for the lines drawn after it.
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// The pass drawing a view's lines and previews over its surfaces and outlines, or, with
/// `keep`, its grid, keeping the depth for the outline pass after it.
fn lines_pass<'encoder>(
    encoder: &'encoder mut wgpu::CommandEncoder,
    [colour, depth]: [&wgpu::TextureView; 2],
    keep: bool,
    timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'encoder> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(if keep {
            "curva viewport grid"
        } else {
            "curva viewport lines"
        }),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: colour,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: if keep {
                    wgpu::StoreOp::Store
                } else {
                    wgpu::StoreOp::Discard
                },
            }),
            stencil_ops: None,
        }),
        timestamp_writes,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// Keeps a pass to the view's `area` on the texture: left, top, width and height in pixels.
fn fit(pass: &mut wgpu::RenderPass<'_>, area: [f32; 4]) {
    pass.set_viewport(area[0], area[1], area[2], area[3], 0.0, 1.0);
    pass.set_scissor_rect(
        area[0] as u32,
        area[1] as u32,
        area[2] as u32,
        area[3] as u32,
    );
}

/// Curva's outlines, lines and previews on a view Bevy drew, already on the scene texture
/// (`targets`: its colour and depth), over `area` (left, top, width, height in pixels) with
/// `pixel` sizes as [`LineRenderer::update`] takes them: the depth of Bevy's `picture` is handed
/// over first, so they are hidden behind Bevy's surfaces as behind Curva's own, and the outlines
/// read each pixel's kind of object from its alpha. Without a picture (Bevy failed), the grid and
/// lines are drawn alone: there are no surfaces to hide them or to outline.
fn lines_on_bevy(
    renderer: &mut LineRenderer,
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    encoder: &mut wgpu::CommandEncoder,
    drawing: &Drawing,
    picture: Option<&BevyPicture>,
    [colour, depth]: [&wgpu::TextureView; 2],
    (area, pixel): ([f32; 4], [f32; 3]),
) {
    renderer.update(device, queue, drawing, pixel);
    // Where the backend cannot read depth (OpenGL), Bevy's depth is not handed over: lines are not
    // hidden behind Bevy's surfaces there, which is the only thing lost.
    let depth_ok = crate::outline::supported();
    if let Some(bevy_depth) = picture
        .filter(|_| depth_ok)
        .and_then(|picture| picture.depth.as_ref())
    {
        let handover = renderer
            .handover
            .get_or_insert_with(|| super::depth::Handover::new(device));
        handover.write(
            (device, queue),
            encoder,
            bevy_depth,
            depth,
            area,
            &drawing.camera.lens(),
        );
    }
    // The grid goes under the outlines, as in Curva's own drawing, where Bevy drew nothing.
    if renderer.grid_wanted(drawing.slot) {
        let mut pass = lines_pass(encoder, [colour, depth], true, None);
        fit(&mut pass, area);
        renderer.draw_grid(&mut pass, drawing.slot);
    }
    if let Some(picture) = picture
        && renderer.outlines_wanted(drawing.slot, !drawing.shapes.is_empty())
    {
        let kinds = picture
            .colour
            .create_view(&wgpu::TextureViewDescriptor::default());
        renderer.outliner.draw(
            device,
            queue,
            encoder,
            [colour, depth],
            Some(&kinds),
            area,
            renderer.outline_look(drawing.slot, pixel[2]),
        );
    }
    // The benchmark's card timer times Curva's lines; Bevy's own time joins it in step 5.
    let timing = renderer
        .timer
        .as_mut()
        .and_then(|timer| timer.begin_view(drawing.frame));
    let clock = timing
        .as_ref()
        .map(|(queries, first)| wgpu::RenderPassTimestampWrites {
            query_set: queries,
            beginning_of_pass_write_index: Some(*first),
            end_of_pass_write_index: Some(*first + 1),
        });
    let mut pass = lines_pass(encoder, [colour, depth], false, clock);
    fit(&mut pass, area);
    renderer.draw_over(&mut pass, drawing.slot);
    drop(pass);
    if let Some(timer) = &mut renderer.timer {
        timer.finish_pass(encoder);
    }
}

/// `colour` as a picture in `format` holds it once read: its own bytes, or for an sRGB picture,
/// light values, as the graphics card turns them when it reads.
fn held(colour: epaint::Color32, format: wgpu::TextureFormat) -> [f32; 3] {
    let byte = |b: u8| f32::from(b) / 255.0;
    let light = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    [colour.r(), colour.g(), colour.b()].map(|b| {
        if format.is_srgb() {
            light(byte(b))
        } else {
            byte(b)
        }
    })
}

/// Starts Bevy if it is not running yet: takes it from the thread it was started on while the
/// window opened ([`crate::PilotStarting`]), or starts it here; `None` if it cannot start.
fn start_bevy(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    resources: &mut egui_wgpu::CallbackResources,
) -> Option<()> {
    if resources.get::<Pilot>().is_none() {
        let started = resources
            .remove::<crate::PilotStarting>()
            .and_then(crate::PilotStarting::finish);
        let pilot = match started {
            Some(pilot) => pilot,
            None => {
                let format = resources.get::<LineRenderer>()?.compositor.format;
                let seed = resources.get::<PilotSeed>()?.clone();
                Pilot::new(&seed, device, queue, format)
            }
        };
        resources.insert(pilot);
    }
    Some(())
}

/// Copies Bevy's picture of a view into its place in the scene texture, clipped to the screen.
fn copy_bevy_picture(
    encoder: &mut wgpu::CommandEncoder,
    picture: &BevyPicture,
    colour: &wgpu::TextureView,
    size: [u32; 2],
    low: epaint::Pos2,
) {
    let (x, y) = (low.x as u32, low.y as u32);
    encoder.copy_texture_to_texture(
        picture.colour.as_image_copy(),
        wgpu::TexelCopyTextureInfo {
            texture: colour.texture(),
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::Extent3d {
            width: picture.colour.width().min(size[0].saturating_sub(x)),
            height: picture.colour.height().min(size[1].saturating_sub(y)),
            depth_or_array_layers: 1,
        },
    );
}
