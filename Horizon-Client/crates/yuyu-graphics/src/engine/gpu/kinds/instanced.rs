//! Un pipeline instancié : un shader (précédé de `common.wgsl`), ses pipelines par format de
//! cible, son tampon d'instances gardé d'une image à l'autre et seulement agrandi (par deux).
//!
//! Liaisons, les mêmes pour toutes les sortes : 0 = les globales, 1 = les instances, 2 = une
//! texture (facultative), 3 = un échantillonneur (avec une texture filtrée).

use crate::engine::gpu::wgpu;

/// La texture d'un pipeline.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Texture {
    None,
    /// Lue texel par texel (`textureLoad`) : l'atlas des lettres.
    Exact,
    /// Lue filtrée, avec un échantillonneur : images, verre.
    Filtered,
}

pub struct Instanced {
    label: &'static str,
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    pub instances: wgpu::Buffer,
    /// En instances.
    capacity: u64,
    floats: usize,
    /// À refaire quand le tampon ou la texture change.
    pub group: Option<wgpu::BindGroup>,
}

impl Instanced {
    pub fn new(device: &wgpu::Device, label: &'static str, source: String, floats: usize, texture: Texture) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(source.into()) });
        let visibility = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let mut entries = vec![
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
        ];
        if texture != Texture::None {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: texture == Texture::Filtered },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            });
        }
        if texture == Texture::Filtered {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            });
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let capacity = 64;
        let instances = instance_buffer(device, label, capacity, floats);
        Self { label, shader, layout, pipeline_layout, pipelines: Vec::new(), instances, capacity, floats, group: None }
    }

    /// Agrandit le tampon pour `count` instances.
    pub fn reserve(&mut self, device: &wgpu::Device, count: u64) {
        if count <= self.capacity {
            return;
        }
        while self.capacity < count {
            self.capacity *= 2;
        }
        self.instances = instance_buffer(device, self.label, self.capacity, self.floats);
        self.group = None;
    }

    pub fn bind(&mut self, device: &wgpu::Device, globals: &wgpu::Buffer, texture: Option<&wgpu::TextureView>, sampler: Option<&wgpu::Sampler>) {
        if self.group.is_some() {
            return;
        }
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: self.instances.as_entire_binding() },
        ];
        if let Some(view) = texture {
            entries.push(wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(view) });
        }
        if let Some(sampler) = sampler {
            entries.push(wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) });
        }
        self.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(self.label), layout: &self.layout, entries: &entries }));
    }

    pub fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        if self.pipelines.iter().any(|(f, _)| *f == format) {
            return;
        }
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState { module: &self.shader, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        self.pipelines.push((format, pipeline));
    }

    pub fn get(&self, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
        &self.pipelines.iter().find(|(f, _)| *f == format).expect("pipeline préparé").1
    }
}

fn instance_buffer(device: &wgpu::Device, label: &str, capacity: u64, floats: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: capacity * (floats as u64) * 4,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Des `f32` en octets, pour l'envoi au GPU.
pub fn floats_to_bytes(values: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for v in values {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    bytes
}

/// L'échantillonneur linéaire, bords bloqués, des images et du verre.
pub fn linear_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("yuyu-graphics linéaire"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}
