//! The Finish layer as a view is copied to the screen (#226).

use crate::FinishLook;
use crate::glass::Compositor;
use egui_wgpu::wgpu;

const SIZE: [u32; 2] = [64, 48];
const GREY: u8 = 128;

/// A flat grey view copied to a screen through the finish, read back as red, green, blue and
/// alpha for each pixel; `None` on a machine without graphics.
fn copied(finish: FinishLook) -> Option<Vec<u8>> {
    let _turn = crate::device_turn::take();
    crate::census::note("instance");
    crate::census::note("adapter");
    crate::census::note("device");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut compositor = Compositor::new(&device, format);
    let extent = wgpu::Extent3d {
        width: SIZE[0],
        height: SIZE[1],
        depth_or_array_layers: 1,
    };
    let target = compositor.target(&device, SIZE);
    queue.write_texture(
        target.colour.texture().as_image_copy(),
        &vec![GREY; (SIZE[0] * SIZE[1] * 4) as usize],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SIZE[0] * 4),
            rows_per_image: Some(SIZE[1]),
        },
        extent,
    );
    let area = [0.0, 0.0, SIZE[0] as f32, SIZE[1] as f32];
    compositor.set_finish(&queue, 0, area, finish);
    let made = |format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("curva finish test"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let screen = made(format, usage | wgpu::TextureUsages::COPY_SRC);
    let depth = made(crate::gpu::DEPTH_FORMAT, usage);
    let (screen_view, depth_view) = (
        screen.create_view(&wgpu::TextureViewDescriptor::default()),
        depth.create_view(&wgpu::TextureViewDescriptor::default()),
    );
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("curva finish test"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &screen_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        compositor.copy_to_screen(&mut pass, 0);
    }
    queue.submit([encoder.finish()]);
    Some(crate::gpu::read_texture(&device, &queue, &screen, SIZE))
}

/// The red of the pixel `x` across and `y` down.
fn red(pixels: &[u8], x: u32, y: u32) -> u8 {
    pixels[((y * SIZE[0] + x) * 4) as usize]
}

/// With no finish the view reaches the screen unchanged; a vignette darkens the corners and
/// leaves the middle; a wash lightens the top and leaves the bottom; grain scatters lighter and
/// darker specks that average out to the view's own colour.
#[test]
fn the_finish_lies_over_the_view_as_its_style_says() {
    let Some(plain) = copied(FinishLook::default()) else {
        eprintln!("no graphics adapter to draw with, so not checked");
        return;
    };
    assert!(
        plain.chunks(4).all(|p| p[..3] == [GREY; 3]),
        "no finish: unchanged"
    );

    let vignette = copied(FinishLook {
        vignette: 1.0,
        ..FinishLook::default()
    })
    .unwrap();
    let (middle, corner) = (red(&vignette, 32, 24), red(&vignette, 0, 0));
    assert!(middle.abs_diff(GREY) <= 1, "vignette: middle {middle}");
    assert!(corner < 80, "vignette: corner {corner}");

    let wash = copied(FinishLook {
        wash: 1.0,
        ..FinishLook::default()
    })
    .unwrap();
    let (top, bottom) = (red(&wash, 32, 0), red(&wash, 32, SIZE[1] - 1));
    assert!(top > 180, "wash: top {top}");
    assert!(bottom.abs_diff(GREY) <= 2, "wash: bottom {bottom}");

    let grain = copied(FinishLook {
        grain: 1.0,
        ..FinishLook::default()
    })
    .unwrap();
    let reds: Vec<u8> = grain.chunks(4).map(|p| p[0]).collect();
    let mut kinds = reds.clone();
    kinds.sort_unstable();
    kinds.dedup();
    let mean = reds.iter().map(|&r| f64::from(r)).sum::<f64>() / reds.len() as f64;
    assert!(kinds.len() > 10, "grain: {} shades", kinds.len());
    assert!((mean - f64::from(GREY)).abs() < 3.0, "grain: mean {mean}");
}
