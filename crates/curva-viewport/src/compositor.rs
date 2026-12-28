//! The window-sized texture the viewports are drawn into, instead of straight onto the screen, and
//! its copy to the screen with each view's finish (`crate::finish`).
//!
//! Everything happens in egui's paint callbacks: the viewports draw into the texture while egui
//! prepares the frame, and each view's part is copied to the screen when it paints.

use egui_wgpu::wgpu;

fn texture(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size[0].max(1),
                height: size[1].max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// A texture and the sampler it is read with.
fn sampled_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let scene = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let filtering = wgpu::SamplerBindingType::Filtering;
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("curva scene copy"),
        entries: &[
            entry(0, scene),
            entry(1, wgpu::BindingType::Sampler(filtering)),
        ],
    })
}

/// The window-sized texture the viewports draw into, with its depth buffer.
pub(crate) struct SceneTarget {
    pub(crate) size: [u32; 2],
    pub(crate) colour: wgpu::TextureView,
    pub(crate) depth: wgpu::TextureView,
    copy_group: wgpu::BindGroup,
    /// The frame it was last cleared in, so the first viewport of a frame clears it.
    pub(crate) cleared: Option<u64>,
}

/// The texture the viewports are drawn through, and its copy to the screen.
pub(crate) struct Compositor {
    pub(crate) format: wgpu::TextureFormat,
    sampler: wgpu::Sampler,
    copy_layout: wgpu::BindGroupLayout,
    /// The copy to the screen, with each view's finish (`crate::finish`).
    finished: crate::finish::FinishedCopy,
    pub(crate) target: Option<SceneTarget>,
}

impl Compositor {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        #[cfg(test)]
        crate::census::note("compositor");
        let copy_layout = sampled_layout(device);
        Self {
            format,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("curva scene copy"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..wgpu::SamplerDescriptor::default()
            }),
            finished: crate::finish::FinishedCopy::new(device, format, &copy_layout),
            copy_layout,
            target: None,
        }
    }

    /// Makes sure the scene texture matches the window, and returns it.
    pub(crate) fn target(&mut self, device: &wgpu::Device, size: [u32; 2]) -> &mut SceneTarget {
        if self
            .target
            .as_ref()
            .is_none_or(|target| target.size != size)
        {
            let colour = texture(
                device,
                "curva scene",
                size,
                self.format,
                // Writable and readable too, for the tests that check the lines on Bevy's
                // views.
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC,
            );
            let depth = texture(
                device,
                "curva scene depth",
                size,
                crate::gpu::DEPTH_FORMAT,
                // Read by the outline pass (`crate::outline`).
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            );
            let copy_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("curva scene copy"),
                layout: &self.copy_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&colour),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            self.target = Some(SceneTarget {
                size,
                colour,
                depth,
                copy_group,
                cleared: None,
            });
        }
        self.target.as_mut().expect("made just above")
    }

    /// Copies view slot `slot` from the scene texture to the screen with its finish, inside
    /// egui's pass.
    pub(crate) fn copy_to_screen(&self, pass: &mut wgpu::RenderPass<'_>, slot: usize) {
        if let Some(target) = &self.target {
            self.finished.draw(pass, &target.copy_group, slot);
        }
    }

    /// Sets view slot `slot`'s finish, its corners `area` in the window's pixels.
    pub(crate) fn set_finish(
        &self,
        queue: &wgpu::Queue,
        slot: usize,
        area: [f32; 4],
        finish: crate::FinishLook,
    ) {
        self.finished.set(queue, slot, area, finish);
    }
}
