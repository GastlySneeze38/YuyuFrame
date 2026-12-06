//! Un pipeline instancié : un shader (précédé de `common.wgsl`), ses pipelines par format de
//! cible, et le groupe qui le lie à ses données. Les instances sont dans le tampon unique de
//! l'image (`upload.rs`) : le groupe en voit une fenêtre, posée à chaque image par un décalage
//! dynamique.
//!
//! Liaisons, les mêmes pour toutes les sortes : 0 = les globales, 1 = les instances (décalage
//! dynamique), 2 = une texture (facultative), 3 = un échantillonneur (avec une texture filtrée).

use crate::engine::gpu::wgpu;
use crate::paint::Blend;

/// La texture d'un pipeline.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Texture {
    None,
    /// Un atlas (tableau de pages), avec un échantillonneur : les images, et les lettres (lues
    /// texel par texel au repos, filtrées dans un calque qui zoome).
    AtlasFiltered,
    /// Une texture simple lue filtrée : le fond flouté du verre.
    Filtered,
}

pub struct Instanced {
    label: &'static str,
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    /// Les pipelines des modes de fusion, pour les sortes qui en ont ([`Instanced::with_blends`]).
    variants: Vec<(wgpu::TextureFormat, Blend, wgpu::RenderPipeline)>,
    blends: bool,
    /// À refaire quand le tampon ou la texture change.
    pub group: Option<wgpu::BindGroup>,
}

impl Instanced {
    pub fn new(device: &wgpu::Device, label: &'static str, source: String, texture: Texture) -> Self {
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
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: true, min_binding_size: None },
                count: None,
            },
        ];
        if texture != Texture::None {
            let view_dimension = if texture == Texture::Filtered { wgpu::TextureViewDimension::D2 } else { wgpu::TextureViewDimension::D2Array };
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension,
                    multisampled: false,
                },
                count: None,
            });
        }
        if matches!(texture, Texture::AtlasFiltered | Texture::Filtered) {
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
        Self { label, shader, layout, pipeline_layout, pipelines: Vec::new(), variants: Vec::new(), blends: false, group: None }
    }

    /// Lie les globales, la fenêtre des instances et la texture, si ce n'est pas déjà fait.
    pub fn bind(
        &mut self,
        device: &wgpu::Device,
        globals: wgpu::BufferBinding<'_>,
        instances: wgpu::BufferBinding<'_>,
        texture: Option<&wgpu::TextureView>,
        sampler: Option<&wgpu::Sampler>,
    ) {
        if self.group.is_some() {
            return;
        }
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(globals) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Buffer(instances) },
        ];
        if let Some(view) = texture {
            entries.push(wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(view) });
        }
        if let Some(sampler) = sampler {
            entries.push(wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) });
        }
        self.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(self.label), layout: &self.layout, entries: &entries }));
    }

    /// Prépare le pipeline pour une cible de ce format (une fois par format), et ceux des modes de
    /// fusion si la sorte les a ([`Instanced::with_blends`]).
    pub fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, cache: Option<&wgpu::PipelineCache>) {
        if self.pipelines.iter().any(|(f, _)| *f == format) {
            return;
        }
        if self.blends {
            for blend in [Blend::Multiply, Blend::Screen] {
                let pipeline = self.make(device, format, blend_state(blend), cache);
                self.variants.push((format, blend, pipeline));
            }
        }
        let pipeline = self.make(device, format, wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, cache);
        self.pipelines.push((format, pipeline));
    }

    /// Cette sorte a aussi les pipelines des modes de fusion (les quads).
    pub fn with_blends(mut self) -> Self {
        self.blends = true;
        self
    }

    /// Le pipeline d'un mode de fusion (celui par défaut pour `Normal`).
    pub fn get_blend(&self, format: wgpu::TextureFormat, blend: Blend) -> &wgpu::RenderPipeline {
        if blend == Blend::Normal {
            return self.get(format);
        }
        self.variants.iter().find(|(f, b, _)| *f == format && *b == blend).map_or_else(|| self.get(format), |(_, _, p)| p)
    }

    fn make(&self, device: &wgpu::Device, format: wgpu::TextureFormat, blend: wgpu::BlendState, cache: Option<&wgpu::PipelineCache>) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState { module: &self.shader, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache,
        })
    }

    pub fn get(&self, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
        &self.pipelines.iter().find(|(f, _)| *f == format).expect("pipeline préparé").1
    }
}

/// L'état de fusion d'un mode, couleurs prémultipliées.
fn blend_state(blend: Blend) -> wgpu::BlendState {
    use wgpu::{BlendComponent, BlendFactor, BlendOperation};
    let alpha = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::OneMinusSrcAlpha, operation: BlendOperation::Add };
    let color = match blend {
        Blend::Normal => return wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
        // dessous × forme + dessous × (1 − alpha) : la forme opaque multiplie, transparente laisse.
        Blend::Multiply => BlendComponent { src_factor: BlendFactor::Dst, dst_factor: BlendFactor::OneMinusSrcAlpha, operation: BlendOperation::Add },
        // forme + dessous × (1 − forme) = 1 − (1 − forme)(1 − dessous).
        Blend::Screen => BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::OneMinusSrc, operation: BlendOperation::Add },
    };
    wgpu::BlendState { color, alpha }
}

/// L'échantillonneur linéaire, bords bloqués, des images et du verre.
pub fn linear_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("yuyuframe-gui linéaire"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}
