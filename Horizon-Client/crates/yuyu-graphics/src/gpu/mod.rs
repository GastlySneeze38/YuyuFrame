//! Le moteur GPU : la scène dessinée par wgpu, dans l'image du jeu.
//!
//! [`GpuFrame`] est **le contrat** : tout ce qu'une porte doit fournir pour une image. Une porte (le
//! flou des menus détourné sur PC, un appel dans le moteur mobile, l'aperçu hors jeu, une accroche
//! qu'Horizon ajouterait) remplit ce contrat et appelle [`GpuRenderer::draw`] ; rien d'autre dans la
//! bibliothèque ne sait d'où vient le GPU.
//!
//! Règles de performance (bibliotheque-graphique.md § Les règles de performance) : un pipeline par
//! format de cible, créé une fois ; un tampon d'instances gardé et seulement agrandi (par deux) ;
//! un envoi par image ; aucune passe quand la scène est vide.

/// Le wgpu avec lequel dessiner : celui du jeu sur PC (branché par le launcher), sinon celui de la
/// fonctionnalité `own-wgpu`. Une porte nomme ses types par ce chemin, pour être sûre de parler du
/// même wgpu que la bibliothèque.
pub use wgpu;

use crate::door::DoorCaps;
use crate::scene::{Fill, Primitive, Quad, Scene, MAX_STOPS};

/// Ce qu'une porte donne à la bibliothèque pour dessiner une image.
pub struct GpuFrame<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    /// L'encodeur de l'image en cours : notre passe y est ajoutée à sa place dans l'image.
    pub encoder: &'a mut wgpu::CommandEncoder,
    /// La cible, déjà dessinée : notre passe la charge et dessine par-dessus.
    pub target: &'a wgpu::TextureView,
    /// Le format de **la vue** `target` (sRGB ou non : les couleurs sont converties en conséquence).
    pub format: wgpu::TextureFormat,
    /// Taille de la cible en pixels.
    pub size: [u32; 2],
    pub caps: DoorCaps,
}

/// Ce qu'une image a coûté.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawStats {
    pub quads: usize,
    pub draw_calls: usize,
}

/// Les `f32` d'une instance de quad, alignés comme `Quad` dans `quad.wgsl` (256 octets).
const QUAD_FLOATS: usize = 64;
const QUAD_BYTES: u64 = (QUAD_FLOATS * 4) as u64;

/// Le moteur GPU : ses pipelines et ses tampons, gardés d'une image à l'autre.
pub struct GpuRenderer {
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    globals: wgpu::Buffer,
    instances: wgpu::Buffer,
    /// En quads.
    capacity: u64,
    group: wgpu::BindGroup,
    /// Préparées une fois, réutilisées : aucune allocation par image en régime normal.
    staging: Vec<f32>,
}

impl GpuRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("yuyu-graphics quad"),
            source: wgpu::ShaderSource::Wgsl(include_str!("quad.wgsl").into()),
        });
        let visibility = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("yuyu-graphics quad"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("yuyu-graphics quad"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("yuyu-graphics globals"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let capacity = 64;
        let instances = Self::instance_buffer(device, capacity);
        let group = Self::bind_group(device, &layout, &globals, &instances);
        Self {
            shader,
            layout,
            pipeline_layout,
            pipelines: Vec::new(),
            globals,
            instances,
            capacity,
            group,
            staging: Vec::new(),
        }
    }

    fn instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("yuyu-graphics quads"),
            size: capacity * QUAD_BYTES,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn bind_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, globals: &wgpu::Buffer, instances: &wgpu::Buffer) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("yuyu-graphics quad"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: instances.as_entire_binding() },
            ],
        })
    }

    fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
        if let Some(i) = self.pipelines.iter().position(|(f, _)| *f == format) {
            return &self.pipelines[i].1;
        }
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("yuyu-graphics quad"),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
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
        &self.pipelines.last().expect("pipeline ajouté").1
    }

    /// Dessine la scène dans l'image que donne la porte.
    pub fn draw(&mut self, frame: GpuFrame<'_>, scene: &Scene) -> DrawStats {
        if scene.is_empty() || frame.size.contains(&0) {
            return DrawStats::default();
        }
        // Échelle interface → pixels : la scène a été remplie en pixels d'interface.
        let gui = scene.size();
        let scale = if gui[0] > 0.0 { frame.size[0] as f32 / gui[0] } else { 1.0 };

        self.staging.clear();
        for item in scene.items() {
            match item {
                Primitive::Quad(quad) => encode(quad, &mut self.staging),
            }
        }
        let count = (self.staging.len() / QUAD_FLOATS) as u64;
        if count > self.capacity {
            while self.capacity < count {
                self.capacity *= 2;
            }
            self.instances = Self::instance_buffer(frame.device, self.capacity);
            self.group = Self::bind_group(frame.device, &self.layout, &self.globals, &self.instances);
        }
        let srgb = if frame.format.is_srgb() { 1.0 } else { 0.0 };
        let globals = [frame.size[0] as f32, frame.size[1] as f32, srgb, scale];
        frame.queue.write_buffer(&self.globals, 0, &floats_to_bytes(&globals));
        frame.queue.write_buffer(&self.instances, 0, &floats_to_bytes(&self.staging));

        let device = frame.device;
        let format = frame.format;
        self.pipeline(device, format);
        let pipeline = &self.pipelines.iter().find(|(f, _)| *f == format).expect("pipeline préparé").1;
        let attachments = [Some(wgpu::RenderPassColorAttachment {
            view: frame.target,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
        })];
        let mut pass = frame.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("YuyuFrame"),
            color_attachments: &attachments,
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..6, 0..count as u32);
        DrawStats { quads: count as usize, draw_calls: 1 }
    }
}

/// Les `f32` d'un quad, dans l'ordre de `Quad` dans `quad.wgsl`.
fn encode(quad: &Quad, out: &mut Vec<f32>) {
    let start = out.len();
    let r = quad.rect;
    out.extend_from_slice(&[r.x, r.y, r.w, r.h]);
    out.extend_from_slice(&quad.clamped_radii());
    let border = quad.border.filter(|b| b.width > 0.0);
    let color = |c: crate::scene::Color| [c.r, c.g, c.b, c.a];
    out.extend_from_slice(&border.map_or([0.0; 4], |b| color(b.color)));
    let shadow = quad.shadow.filter(|s| s.color.a > 0.0);
    out.extend_from_slice(&shadow.map_or([0.0; 4], |s| color(s.color)));
    let stops = quad.fill.stops();
    out.extend_from_slice(&[
        border.map_or(0.0, |b| b.width),
        shadow.map_or(0.0, |s| s.blur),
        shadow.map_or(0.0, |s| s.spread),
        stops.len() as f32,
    ]);
    let (radial, angle) = match &quad.fill {
        Fill::Radial { .. } => (1.0, 0.0),
        Fill::Linear { angle, .. } => (0.0, *angle),
        Fill::Solid(_) => (0.0, 0.0),
    };
    let offset = shadow.map_or([0.0; 2], |s| s.offset);
    out.extend_from_slice(&[offset[0], offset[1], radial, angle]);
    let mut offsets = [0.0f32; MAX_STOPS];
    let mut colors = [[0.0f32; 4]; MAX_STOPS];
    for (k, (o, c)) in stops.iter().enumerate() {
        offsets[k] = *o;
        colors[k] = color(*c);
    }
    out.extend_from_slice(&offsets);
    for c in colors {
        out.extend_from_slice(&c);
    }
    debug_assert_eq!(out.len() - start, QUAD_FLOATS);
}

fn floats_to_bytes(values: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for v in values {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Color, Rect, Shadow};

    #[test]
    fn un_quad_tient_dans_son_instance() {
        let mut out = Vec::new();
        let fill = Fill::Linear { angle: 1.0, stops: (0..10).map(|i| (i as f32 / 10.0, Color::argb(0xFF000000 | i))).collect() };
        let quad = Quad::new(Rect::new(1.0, 2.0, 3.0, 4.0), fill)
            .radius(1.0)
            .border(1.0, Color::argb(0xFFFFFFFF))
            .shadow(Shadow { offset: [1.0, 2.0], blur: 4.0, spread: 1.0, color: Color::argb(0x80000000) });
        encode(&quad, &mut out);
        assert_eq!(out.len(), QUAD_FLOATS);
        assert_eq!(&out[0..4], &[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(out[19], MAX_STOPS as f32, "arrêts limités");
        assert_eq!(&out[20..24], &[1.0, 2.0, 0.0, 1.0]);
    }
}
