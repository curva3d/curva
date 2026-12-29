//! Curva's own window: its icon, and the graphics it asks for.

use crate::*;

/// Curva's icon, for the window's title bar and the task bar.
const ICON_PNG: &[u8] = include_bytes!("../../../packaging/icons/curva-256.png");

/// The icon as the window wants it, or `None` if it cannot be read, in which case the system's
/// default icon shows.
fn window_icon() -> Option<egui::IconData> {
    read_icon(ICON_PNG)
}

/// A picture built into Curva, or `None` if it cannot be read.
pub(crate) fn read_icon(png: &[u8]) -> Option<egui::IconData> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut rgba).ok()?;
    (info.color_type == png::ColorType::Rgba).then(|| egui::IconData {
        rgba: rgba[..info.buffer_size()].to_vec(),
        width: info.width,
        height: info.height,
    })
}

/// The window and its graphics: drawn with wgpu, not waiting for the display, with depth, and
/// maximised.
pub(crate) fn native_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        // Waiting for the display adds a frame or more of lag: over Remote Desktop the display runs
        // at 32 Hz, and measured frames took 31 ms this way against 2 ms without waiting.
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            surface: eframe::egui_wgpu::SurfaceConfig {
                present_mode: eframe::wgpu::PresentMode::AutoNoVsync,
                desired_maximum_frame_latency: Some(1),
            },
            // The viewport says what it asks of the graphics card: the baseline every
            // supported card has, plus optional extras when present (spec
            // `display-pipeline.md` §5).
            wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(
                eframe::egui_wgpu::WgpuSetupCreateNew {
                    device_descriptor: std::sync::Arc::new(|adapter| {
                        curva_viewport::device_descriptor(adapter, true)
                    }),
                    ..eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle()
                },
            ),
            ..eframe::egui_wgpu::WgpuConfiguration::default()
        },
        // Shaded views need depth, so nearer faces hide farther ones.
        depth_buffer: DEPTH_BITS,
        viewport: match window_icon() {
            Some(icon) => egui::ViewportBuilder::default()
                .with_icon(icon)
                .with_app_id(desktop::APP_ID)
                .with_maximized(true)
                .with_min_inner_size([1280.0, 680.0]),
            None => egui::ViewportBuilder::default()
                .with_app_id(desktop::APP_ID)
                .with_maximized(true)
                .with_min_inner_size([1280.0, 680.0]),
        },
        ..eframe::NativeOptions::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_icon_reads_as_a_square_with_see_through_corners() {
        let icon = window_icon().expect("the icon reads");
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        // The corner is outside the mark; the middle is on it, where the tube crosses.
        assert_eq!(icon.rgba[3], 0);
        let middle = (128 * 256 + 128) * 4;
        assert_eq!(icon.rgba[middle + 3], 255);
    }
}
