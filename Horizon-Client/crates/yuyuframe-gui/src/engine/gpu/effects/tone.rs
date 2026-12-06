//! La clarté du fond (`UiBackdropTone` du client Java) : là où un texte est posé à nu sur le
//! monde, il passe au noir sur un fond clair et reste blanc sur un fond sombre.
//!
//! Toutes les [`EVERY`] images (et seulement si quelqu'un l'a demandée), le fond de l'image est
//! réduit sur le GPU à une grille de [`GRID`] cases (chaque case la moyenne de 16 lectures filtrées),
//! copiée dans un tampon, puis **relue en différé** : la demande de lecture ne peut partir qu'une
//! fois la commande de copie soumise, c'est-à-dire à l'image suivante, et le résultat arrive une
//! ou deux images plus tard. Sur un fond qui bouge lentement, ce retard ne se voit pas.
//!
//! Les valeurs sont celles du fond tel qu'il est encodé (sRGB) : une clarté perçue, pas une
//! lumière physique.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use crate::engine::gpu::wgpu;

/// La grille : 64 × 36 cases, une rangée de 256 octets (l'alignement des copies vers un tampon).
pub const GRID: [u32; 2] = [64, 36];
/// Une relecture toutes les 8 images.
pub const EVERY: u32 = 8;

const SHADER: &str = r#"
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var linear: sampler;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let cell = vec2<f32>(1.0 / 64.0, 1.0 / 36.0);
    let origin = floor(at.xy) * cell;
    var sum = vec3<f32>(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let uv = origin + (vec2<f32>(f32(x), f32(y)) + 0.5) * 0.25 * cell;
            sum += textureSampleLevel(source, linear, uv, 0.0).rgb;
        }
    }
    let c = sum / 16.0;
    return vec4<f32>(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0, 0.0, 1.0);
}
"#;

const IDLE: u8 = 0;
const COPIED: u8 = 1;
const MAPPING: u8 = 2;
const READY: u8 = 3;

/// La dernière grille relue : la clarté de chaque case, de 0 (noir) à 1 (blanc).
#[derive(Clone, Debug, PartialEq)]
pub struct Tone {
    pub cells: Vec<f32>,
}

impl Tone {
    /// La clarté moyenne sous `rect` (fractions de l'écran : x, y, largeur, hauteur de 0 à 1).
    pub fn luminance(&self, rect: [f32; 4]) -> f32 {
        let [gw, gh] = GRID.map(|v| v as usize);
        let x0 = ((rect[0] * gw as f32).floor().max(0.0) as usize).min(gw - 1);
        let y0 = ((rect[1] * gh as f32).floor().max(0.0) as usize).min(gh - 1);
        let x1 = (((rect[0] + rect[2]) * gw as f32).ceil() as usize).clamp(x0 + 1, gw);
        let y1 = (((rect[1] + rect[3]) * gh as f32).ceil() as usize).clamp(y0 + 1, gh);
        let mut sum = 0.0;
        for y in y0..y1 {
            for x in x0..x1 {
                sum += self.cells[y * gw + x];
            }
        }
        sum / ((x1 - x0) * (y1 - y0)) as f32
    }

    /// Le fond est-il clair sous `rect` (un texte blanc s'y perdrait) ?
    pub fn is_light(&self, rect: [f32; 4]) -> bool {
        self.luminance(rect) > 0.6
    }
}

pub struct ToneReader {
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    layout: wgpu::BindGroupLayout,
    shader: wgpu::ShaderModule,
    sampler: wgpu::Sampler,
    copy: Option<(wgpu::Texture, wgpu::TextureView, [u32; 2], wgpu::TextureFormat)>,
    grid: wgpu::Texture,
    grid_view: wgpu::TextureView,
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
    frame: u32,
    pub last: Option<Tone>,
}

impl ToneReader {
    pub fn new(device: &wgpu::Device, sampler: wgpu::Sampler) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("yuyuframe-gui clarté du fond"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("yuyuframe-gui clarté du fond"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let grid = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("yuyuframe-gui clarté du fond"),
            size: wgpu::Extent3d { width: GRID[0], height: GRID[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let grid_view = grid.create_view(&Default::default());
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("yuyuframe-gui clarté du fond"),
            size: u64::from(GRID[0] * 4 * GRID[1]),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { pipeline: None, layout, shader, sampler, copy: None, grid, grid_view, buffer, state: Arc::new(AtomicU8::new(IDLE)), frame: 0, last: None }
    }

    /// À chaque image où la clarté est voulue : avance la relecture en cours, et lance une
    /// nouvelle réduction quand c'est le moment.
    pub fn step(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, backdrop: &wgpu::Texture, size: [u32; 2]) {
        match self.state.load(Ordering::Acquire) {
            COPIED => {
                // La copie a été soumise avec l'image précédente : la lecture peut être demandée.
                self.state.store(MAPPING, Ordering::Release);
                let state = self.state.clone();
                self.buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| state.store(if r.is_ok() { READY } else { IDLE }, Ordering::Release));
                return;
            }
            MAPPING => return,
            READY => {
                self.read();
                self.state.store(IDLE, Ordering::Release);
            }
            _ => {}
        }
        self.frame += 1;
        if self.frame % EVERY != 1 && self.last.is_some() {
            return;
        }
        let format = backdrop.format();
        let view_format = format.remove_srgb_suffix();
        if self.copy.as_ref().is_none_or(|(_, _, s, f)| *s != size || *f != format) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("yuyuframe-gui clarté du fond"),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[view_format],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor { format: Some(view_format), ..Default::default() });
            self.copy = Some((texture, view, size, format));
        }
        if self.pipeline.is_none() {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&self.layout)], ..Default::default() });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("yuyuframe-gui clarté du fond"),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &self.shader, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
            self.pipeline = Some((wgpu::TextureFormat::Rgba8Unorm, pipeline));
        }
        let (copy, view, _, _) = self.copy.as_ref().expect("copie du fond");
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo { texture: backdrop, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyTextureInfo { texture: copy, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) }],
        });
        {
            let attachments = [Some(wgpu::RenderPassColorAttachment {
                view: &self.grid_view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })];
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("yuyuframe-gui clarté du fond"), color_attachments: &attachments, ..Default::default() });
            pass.set_pipeline(&self.pipeline.as_ref().expect("pipeline").1);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &self.grid, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &self.buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(GRID[0] * 4), rows_per_image: Some(GRID[1]) } },
            wgpu::Extent3d { width: GRID[0], height: GRID[1], depth_or_array_layers: 1 },
        );
        self.state.store(COPIED, Ordering::Release);
    }

    fn read(&mut self) {
        let slice = self.buffer.slice(..);
        if let Ok(data) = slice.get_mapped_range() {
            self.last = Some(Tone { cells: data.as_chunks::<4>().0.iter().map(|px| px[0] as f32 / 255.0).collect() });
        }
        self.buffer.unmap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_clarte_d_une_zone() {
        let mut cells = vec![0.0; 64 * 36];
        for y in 0..36 {
            for x in 32..64 {
                cells[y * 64 + x] = 1.0;
            }
        }
        let tone = Tone { cells };
        assert!(tone.is_light([0.6, 0.1, 0.2, 0.2]));
        assert!(!tone.is_light([0.1, 0.1, 0.2, 0.2]));
        assert!((tone.luminance([0.25, 0.0, 0.5, 1.0]) - 0.5).abs() < 0.05);
    }
}
