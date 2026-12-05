//! Le moteur GPU : la scène dessinée par wgpu, dans l'image du jeu.
//!
//! [`GpuFrame`] est **le contrat** : tout ce qu'une porte doit fournir pour une image. Une porte (le
//! flou des menus détourné sur PC, un appel dans le moteur mobile, l'aperçu hors jeu, une accroche
//! qu'Horizon ajouterait) remplit ce contrat et appelle [`GpuRenderer::draw`] ; rien d'autre dans la
//! bibliothèque ne sait d'où vient le GPU.
//!
//! **L'ordre des calques** (bibliotheque-graphique.md § Le regroupement des dessins, le modèle de
//! GPUI) : la scène est parcourue dans l'ordre où le client l'a remplie, et découpée en **séries**
//! de même sorte (quads, lettres) et de même découpe. Chaque série est un seul appel de dessin
//! instancié. Une liste par-dessus un panneau passe donc par-dessus son texte aussi : rien ne
//! dessine les lettres dans un lot à part.
//!
//! Règles de performance (bibliotheque-graphique.md § Les règles de performance) : un pipeline par
//! sorte et par format de cible, créé une fois ; des tampons d'instances gardés d'une image à
//! l'autre et seulement agrandis (par deux) ; un envoi par tampon et par image ; une seule passe ;
//! rien quand la scène est vide. Les lettres sont rendues une fois, à leur taille en pixels, et
//! gardées dans un atlas (envoi par zone).

mod atlas;

/// Le wgpu avec lequel dessiner : celui du jeu sur PC (branché par le launcher), sinon celui de la
/// fonctionnalité `own-wgpu`. Une porte nomme ses types par ce chemin, pour être sûre de parler du
/// même wgpu que la bibliothèque.
pub use wgpu;

use crate::door::DoorCaps;
use crate::scene::{Color, Fill, Primitive, Quad, Rect, Scene, MAX_STOPS};
use crate::text::TextRun;
use atlas::{Atlas, Lookup};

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
    pub glyphs: usize,
    pub draw_calls: usize,
}

/// Les `f32` d'une instance de quad, alignés comme `Quad` dans `quad.wgsl` (256 octets).
const QUAD_FLOATS: usize = 64;
/// Les `f32` d'une lettre, alignés comme `Glyph` dans `glyph.wgsl` (48 octets).
const GLYPH_FLOATS: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Quads,
    Glyphs,
}

/// Une série : des instances consécutives d'une sorte, sous une même découpe (en pixels).
#[derive(Clone, Copy, Debug)]
struct Batch {
    kind: Kind,
    start: u32,
    end: u32,
    scissor: [u32; 4],
}

/// Un pipeline instancié : son shader, ses pipelines par format, son tampon d'instances.
struct Instanced {
    label: &'static str,
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    instances: wgpu::Buffer,
    /// En instances.
    capacity: u64,
    floats: usize,
    group: Option<wgpu::BindGroup>,
}

impl Instanced {
    fn new(device: &wgpu::Device, label: &'static str, source: &'static str, floats: usize, texture: bool) -> Self {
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
        if texture {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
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

    /// Agrandit le tampon pour `count` instances ; rend vrai s'il a été refait.
    fn reserve(&mut self, device: &wgpu::Device, count: u64) -> bool {
        if count <= self.capacity {
            return false;
        }
        while self.capacity < count {
            self.capacity *= 2;
        }
        self.instances = instance_buffer(device, self.label, self.capacity, self.floats);
        self.group = None;
        true
    }

    fn bind(&mut self, device: &wgpu::Device, globals: &wgpu::Buffer, texture: Option<&wgpu::TextureView>) {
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
        self.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(self.label), layout: &self.layout, entries: &entries }));
    }

    fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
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

    fn get(&self, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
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

/// Le moteur GPU : ses pipelines, ses tampons et son atlas, gardés d'une image à l'autre.
pub struct GpuRenderer {
    globals: wgpu::Buffer,
    quads: Instanced,
    glyphs: Instanced,
    atlas: Atlas,
    /// Préparés une fois, réutilisés : aucune allocation par image en régime normal.
    quad_staging: Vec<f32>,
    glyph_staging: Vec<f32>,
    batches: Vec<Batch>,
}

impl GpuRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("yuyu-graphics globals"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            globals,
            quads: Instanced::new(device, "yuyu-graphics quads", include_str!("quad.wgsl"), QUAD_FLOATS, false),
            glyphs: Instanced::new(device, "yuyu-graphics glyphs", include_str!("glyph.wgsl"), GLYPH_FLOATS, true),
            atlas: Atlas::new(device),
            quad_staging: Vec::new(),
            glyph_staging: Vec::new(),
            batches: Vec::new(),
        }
    }

    /// Dessine la scène dans l'image que donne la porte.
    pub fn draw(&mut self, frame: GpuFrame<'_>, scene: &Scene) -> DrawStats {
        if scene.is_empty() || frame.size.contains(&0) {
            return DrawStats::default();
        }
        // Échelle interface → pixels : la scène a été remplie en pixels d'interface.
        let gui = scene.size();
        let scale = if gui[0] > 0.0 { frame.size[0] as f32 / gui[0] } else { 1.0 };

        // Un atlas plein est vidé (ou agrandi) et la scène reprise : les lettres déjà placées dans
        // cette image pointeraient sinon vers des places réattribuées.
        let mut tries = 0;
        while !self.encode(frame.queue, scene, scale, frame.size) {
            tries += 1;
            if tries > 2 {
                break;
            }
            if self.atlas.grow_or_clear(frame.device) {
                self.glyphs.group = None;
            }
        }

        let quad_count = (self.quad_staging.len() / QUAD_FLOATS) as u64;
        let glyph_count = (self.glyph_staging.len() / GLYPH_FLOATS) as u64;
        self.quads.reserve(frame.device, quad_count);
        self.glyphs.reserve(frame.device, glyph_count);
        let srgb = if frame.format.is_srgb() { 1.0 } else { 0.0 };
        let globals = [frame.size[0] as f32, frame.size[1] as f32, srgb, scale];
        frame.queue.write_buffer(&self.globals, 0, &floats_to_bytes(&globals));
        if quad_count > 0 {
            frame.queue.write_buffer(&self.quads.instances, 0, &floats_to_bytes(&self.quad_staging));
        }
        if glyph_count > 0 {
            frame.queue.write_buffer(&self.glyphs.instances, 0, &floats_to_bytes(&self.glyph_staging));
        }
        self.quads.bind(frame.device, &self.globals, None);
        self.glyphs.bind(frame.device, &self.globals, Some(self.atlas.view()));
        self.quads.pipeline(frame.device, frame.format);
        self.glyphs.pipeline(frame.device, frame.format);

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
        let mut draw_calls = 0;
        let mut current: Option<Kind> = None;
        for batch in &self.batches {
            if batch.end <= batch.start || batch.scissor[2] == 0 || batch.scissor[3] == 0 {
                continue;
            }
            let pipe = match batch.kind {
                Kind::Quads => &self.quads,
                Kind::Glyphs => &self.glyphs,
            };
            if current != Some(batch.kind) {
                pass.set_pipeline(pipe.get(frame.format));
                pass.set_bind_group(0, pipe.group.as_ref().expect("groupe préparé"), &[]);
                current = Some(batch.kind);
            }
            let [x, y, w, h] = batch.scissor;
            pass.set_scissor_rect(x, y, w, h);
            pass.draw(0..6, batch.start..batch.end);
            draw_calls += 1;
        }
        DrawStats { quads: quad_count as usize, glyphs: glyph_count as usize, draw_calls }
    }

    /// Remplit les tampons et les séries. Rend faux si l'atlas est plein (à refaire).
    fn encode(&mut self, queue: &wgpu::Queue, scene: &Scene, scale: f32, size: [u32; 2]) -> bool {
        self.quad_staging.clear();
        self.glyph_staging.clear();
        self.batches.clear();
        let full = [0, 0, size[0], size[1]];
        let mut clips: Vec<[u32; 4]> = Vec::new();
        let mut clip_rects: Vec<Rect> = Vec::new();
        for item in scene.items() {
            let scissor = clips.last().copied().unwrap_or(full);
            match item {
                Primitive::Quad(quad) => {
                    let index = (self.quad_staging.len() / QUAD_FLOATS) as u32;
                    encode_quad(quad, &mut self.quad_staging);
                    extend(&mut self.batches, Kind::Quads, index, scissor);
                }
                Primitive::Text(run) => {
                    let before = (self.glyph_staging.len() / GLYPH_FLOATS) as u32;
                    if !self.encode_text(queue, run, scale) {
                        return false;
                    }
                    let after = (self.glyph_staging.len() / GLYPH_FLOATS) as u32;
                    for index in before..after {
                        extend(&mut self.batches, Kind::Glyphs, index, scissor);
                    }
                }
                Primitive::ClipPush(rect) => {
                    let rect = clip_rects.last().map_or(*rect, |outer| outer.intersect(rect));
                    clip_rects.push(rect);
                    clips.push(to_scissor(rect, scale, size));
                }
                Primitive::ClipPop => {
                    clip_rects.pop();
                    clips.pop();
                }
            }
        }
        true
    }

    /// Les lettres d'un texte : rendues et rangées dans l'atlas au besoin. Faux si l'atlas est plein.
    fn encode_text(&mut self, queue: &wgpu::Queue, run: &TextRun, scale: f32) -> bool {
        let color = run.color;
        for placed in &run.layout.glyphs {
            let physical = placed.glyph.physical((run.at[0] * scale, (run.at[1] + placed.baseline) * scale), scale);
            let entry = match self.atlas.get(queue, physical.cache_key) {
                Lookup::Found(Some(entry)) => entry,
                // Une espace, ou une lettre que la police ne sait pas rendre en masque.
                Lookup::Found(None) => continue,
                Lookup::Full => return false,
            };
            let x = (physical.x + entry.left) as f32;
            let y = (physical.y - entry.top) as f32;
            self.glyph_staging.extend_from_slice(&[
                x,
                y,
                entry.size[0] as f32,
                entry.size[1] as f32,
                entry.origin[0] as f32,
                entry.origin[1] as f32,
                0.0,
                0.0,
                color.r,
                color.g,
                color.b,
                color.a,
            ]);
        }
        true
    }
}

/// Ajoute l'instance `index` à la dernière série si elle la prolonge, sinon ouvre une série.
fn extend(batches: &mut Vec<Batch>, kind: Kind, index: u32, scissor: [u32; 4]) {
    if let Some(last) = batches.last_mut() {
        if last.kind == kind && last.scissor == scissor && last.end == index {
            last.end = index + 1;
            return;
        }
    }
    batches.push(Batch { kind, start: index, end: index + 1, scissor });
}

/// Une découpe en pixels d'interface → un rectangle de découpe du GPU, dans la cible.
fn to_scissor(rect: Rect, scale: f32, size: [u32; 2]) -> [u32; 4] {
    let clamp_x = |v: f32| (v.max(0.0) as u32).min(size[0]);
    let clamp_y = |v: f32| (v.max(0.0) as u32).min(size[1]);
    let x0 = clamp_x((rect.x * scale).floor());
    let y0 = clamp_y((rect.y * scale).floor());
    let x1 = clamp_x(((rect.x + rect.w) * scale).ceil());
    let y1 = clamp_y(((rect.y + rect.h) * scale).ceil());
    [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
}

/// Les `f32` d'un quad, dans l'ordre de `Quad` dans `quad.wgsl`.
fn encode_quad(quad: &Quad, out: &mut Vec<f32>) {
    let start = out.len();
    let r = quad.rect;
    out.extend_from_slice(&[r.x, r.y, r.w, r.h]);
    out.extend_from_slice(&quad.clamped_radii());
    let border = quad.border.filter(|b| b.width > 0.0);
    let color = |c: Color| [c.r, c.g, c.b, c.a];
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
        encode_quad(&quad, &mut out);
        assert_eq!(out.len(), QUAD_FLOATS);
        assert_eq!(&out[0..4], &[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(out[19], MAX_STOPS as f32, "arrêts limités");
        assert_eq!(&out[20..24], &[1.0, 2.0, 0.0, 1.0]);
    }

    #[test]
    fn les_series_suivent_l_ordre_des_calques() {
        let full = [0, 0, 100, 100];
        let mut batches = Vec::new();
        // panneau, son texte, une liste par-dessus, le texte de la liste
        extend(&mut batches, Kind::Quads, 0, full);
        extend(&mut batches, Kind::Glyphs, 0, full);
        extend(&mut batches, Kind::Glyphs, 1, full);
        extend(&mut batches, Kind::Quads, 1, full);
        extend(&mut batches, Kind::Quads, 2, full);
        extend(&mut batches, Kind::Glyphs, 2, full);
        let kinds: Vec<(Kind, u32, u32)> = batches.iter().map(|b| (b.kind, b.start, b.end)).collect();
        assert_eq!(kinds, [(Kind::Quads, 0, 1), (Kind::Glyphs, 0, 2), (Kind::Quads, 1, 3), (Kind::Glyphs, 2, 3)]);
    }

    #[test]
    fn une_decoupe_coupe_la_serie() {
        let mut batches = Vec::new();
        extend(&mut batches, Kind::Quads, 0, [0, 0, 100, 100]);
        extend(&mut batches, Kind::Quads, 1, [10, 10, 20, 20]);
        assert_eq!(batches.len(), 2);
    }

    #[test]
    fn la_decoupe_reste_dans_la_cible() {
        assert_eq!(to_scissor(Rect::new(-10.0, 5.0, 50.0, 500.0), 2.0, [80, 60]), [0, 10, 80, 50]);
        assert_eq!(to_scissor(Rect::new(100.0, 100.0, 10.0, 10.0), 1.0, [80, 60]), [80, 60, 0, 0]);
    }
}
