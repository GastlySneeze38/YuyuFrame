//! Le moteur GPU : la scène dessinée par wgpu, dans l'image du jeu.
//!
//! [`GpuFrame`] est **le contrat** : tout ce qu'une porte doit fournir pour une image. Une porte (le
//! flou des menus détourné sur PC, un appel dans le moteur mobile, l'aperçu hors jeu, une accroche
//! qu'Horizon ajouterait) remplit ce contrat et appelle [`GpuRenderer::draw`] ; rien d'autre dans la
//! bibliothèque ne sait d'où vient le GPU.
//!
//! **L'ordre des calques** (bibliotheque-graphique.md § Le regroupement des dessins, le modèle de
//! GPUI) : la scène est parcourue dans l'ordre où le client l'a remplie, et découpée en **séries**
//! de même sorte (quads, lettres, images, verre) et de même découpe. Chaque série est un seul appel
//! de dessin instancié. Une liste par-dessus un panneau passe donc par-dessus son texte aussi.
//!
//! **Le verre** : s'il y en a dans la scène et que la porte donne un fond lisible, l'image du jeu
//! est copiée et floutée une fois (`blur.rs`), avant la passe de l'interface ; chaque panneau lit ce
//! flou. Sans fond, chaque panneau est dessiné opaque ([`crate::Glass::opaque`]).
//!
//! **Les découpes arrondies** : le rectangle de la découpe est le rectangle de découpe du GPU (il
//! coupe aussi les séries), ses coins arrondis sont faits dans chaque shader, chaque instance
//! portant sa découpe.
//!
//! Règles de performance (bibliotheque-graphique.md § Les règles de performance) : un pipeline par
//! sorte et par format de cible, créé une fois ; des tampons d'instances gardés d'une image à
//! l'autre et seulement agrandis (par deux) ; un envoi par tampon et par image ; une seule passe
//! pour l'interface ; rien quand la scène est vide. Lettres et images sont envoyées une fois dans
//! leur atlas, par leur seule zone.

mod atlas;
mod blur;
mod images;
mod instanced;
mod timing;

/// Le wgpu avec lequel dessiner : celui du jeu sur PC (branché par le launcher), sinon celui de la
/// fonctionnalité `own-wgpu`. Une porte nomme ses types par ce chemin, pour être sûre de parler du
/// même wgpu que la bibliothèque.
pub use wgpu;

pub use crate::stats::DrawStats;

use std::time::Instant;

use crate::door::DoorCaps;
use crate::scene::{Clip, Color, Fill, Glass, ImageQuad, Primitive, Quad, Rect, Scene, MAX_STOPS};
use crate::text::TextRun;
use atlas::{Atlas, Lookup};
use blur::Blur;
use images::ImageAtlas;
use instanced::{Instanced, Texture};
use timing::Timer;

/// Ce qu'une porte donne à la bibliothèque pour dessiner une image.
pub struct GpuFrame<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    /// L'encodeur de l'image en cours : nos passes y sont ajoutées à leur place dans l'image.
    pub encoder: &'a mut wgpu::CommandEncoder,
    /// La cible, déjà dessinée : notre passe la charge et dessine par-dessus.
    pub target: &'a wgpu::TextureView,
    /// Le format de **la vue** `target` (sRGB ou non : les couleurs sont converties en conséquence).
    pub format: wgpu::TextureFormat,
    /// Taille de la cible en pixels.
    pub size: [u32; 2],
    pub caps: DoorCaps,
    /// L'image déjà dessinée derrière l'interface, à lire pour le verre (en général la texture de
    /// `target`) : copiable (`COPY_SRC`), du format de la cible au sRGB près. `None` : pas de verre,
    /// les panneaux sont dessinés opaques.
    pub backdrop: Option<&'a wgpu::Texture>,
}

/// Les `f32` d'une instance de quad, alignés comme `Quad` dans `quad.wgsl` (288 octets).
const QUAD_FLOATS: usize = 72;
/// … d'une lettre (`Glyph`, glyph.wgsl, 80 octets).
const GLYPH_FLOATS: usize = 20;
/// … d'une image (`Img`, image.wgsl, 96 octets).
const IMAGE_FLOATS: usize = 24;
/// … d'un panneau de verre (`Glass`, glass.wgsl, 112 octets).
const GLASS_FLOATS: usize = 28;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Quads,
    Glyphs,
    Images,
    Glass,
}

/// Une série : des instances consécutives d'une sorte, sous une même découpe (en pixels).
#[derive(Clone, Copy, Debug)]
struct Batch {
    kind: Kind,
    start: u32,
    end: u32,
    scissor: [u32; 4],
}

/// Quel atlas a manqué de place.
#[derive(Clone, Copy, Debug)]
enum Full {
    Glyphs,
    Images,
}

/// La découpe en cours pendant l'encodage.
#[derive(Clone, Copy)]
struct ClipState {
    clip: Clip,
    scissor: [u32; 4],
    /// Ce que chaque instance porte : rectangle (x0, y0, x1, y1) et rayons, en pixels de la cible.
    data: [f32; 8],
}

/// Sans découpe : un rectangle qui couvre tout, sans coins.
const NO_CLIP: [f32; 8] = [-1.0e9, -1.0e9, 1.0e9, 1.0e9, 0.0, 0.0, 0.0, 0.0];

/// Ce qu'un encodage a compté.
#[derive(Default)]
struct Encoded {
    glass: usize,
    /// Le flou le plus fort demandé par un panneau de verre, en pixels de la cible.
    max_blur: f32,
}

/// Le moteur GPU : ses pipelines, ses tampons et ses atlas, gardés d'une image à l'autre.
pub struct GpuRenderer {
    globals: wgpu::Buffer,
    quads: Instanced,
    glyphs: Instanced,
    images: Instanced,
    glass: Instanced,
    atlas: Atlas,
    image_atlas: ImageAtlas,
    sampler: wgpu::Sampler,
    blur: Blur,
    /// La génération de la chaîne de flou que lie le groupe du verre.
    glass_generation: u64,
    timer: Option<Timer>,
    timer_tried: bool,
    /// Préparés une fois, réutilisés : aucune allocation par image en régime normal.
    quad_staging: Vec<f32>,
    glyph_staging: Vec<f32>,
    image_staging: Vec<f32>,
    glass_staging: Vec<f32>,
    batches: Vec<Batch>,
}

fn shader(source: &str) -> String {
    format!("{}\n{}", include_str!("common.wgsl"), source)
}

impl GpuRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("yuyu-graphics globals"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = instanced::linear_sampler(device);
        Self {
            globals,
            quads: Instanced::new(device, "yuyu-graphics quads", shader(include_str!("quad.wgsl")), QUAD_FLOATS, Texture::None),
            glyphs: Instanced::new(device, "yuyu-graphics glyphs", shader(include_str!("glyph.wgsl")), GLYPH_FLOATS, Texture::Exact),
            images: Instanced::new(device, "yuyu-graphics images", shader(include_str!("image.wgsl")), IMAGE_FLOATS, Texture::Filtered),
            glass: Instanced::new(device, "yuyu-graphics verre", shader(include_str!("glass.wgsl")), GLASS_FLOATS, Texture::Filtered),
            atlas: Atlas::new(device),
            image_atlas: ImageAtlas::new(device),
            blur: Blur::new(device, sampler.clone()),
            sampler,
            glass_generation: u64::MAX,
            timer: None,
            timer_tried: false,
            quad_staging: Vec::new(),
            glyph_staging: Vec::new(),
            image_staging: Vec::new(),
            glass_staging: Vec::new(),
            batches: Vec::new(),
        }
    }

    /// Dessine la scène dans l'image que donne la porte.
    pub fn draw(&mut self, frame: GpuFrame<'_>, scene: &Scene) -> DrawStats {
        let started = Instant::now();
        if scene.is_empty() || frame.size.contains(&0) {
            return DrawStats::default();
        }
        // Échelle interface → pixels : la scène a été remplie en pixels d'interface.
        let gui = scene.size();
        let scale = if gui[0] > 0.0 { frame.size[0] as f32 / gui[0] } else { 1.0 };
        if self.timer.is_none() && !self.timer_tried {
            self.timer_tried = true;
            self.timer = Timer::new(frame.device, frame.queue);
        }
        let timing = self.timer.as_mut().is_some_and(Timer::begin);
        let backdrop = frame.backdrop.filter(|b| frame.caps.backdrop && Blur::accepts(b, frame.format, frame.size));

        // Un atlas plein est agrandi (ou vidé) et la scène reprise : ce qui est déjà placé dans
        // cette image pointerait sinon vers des places réattribuées. En dernier recours, les images
        // qui ne tiennent pas sont dessinées de leur couleur moyenne.
        self.image_atlas.begin_frame();
        let mut degrade = false;
        let mut encoded = Encoded::default();
        for _ in 0..4 {
            match self.encode(frame.queue, scene, scale, frame.size, backdrop.is_some(), degrade) {
                Ok(done) => {
                    encoded = done;
                    break;
                }
                Err(Full::Glyphs) => {
                    if self.atlas.grow_or_clear(frame.device) {
                        self.glyphs.group = None;
                    }
                }
                Err(Full::Images) => {
                    if self.image_atlas.grow(frame.device) {
                        self.images.group = None;
                    } else {
                        degrade = true;
                    }
                }
            }
        }

        let quad_count = (self.quad_staging.len() / QUAD_FLOATS) as u64;
        let glyph_count = (self.glyph_staging.len() / GLYPH_FLOATS) as u64;
        let image_count = (self.image_staging.len() / IMAGE_FLOATS) as u64;
        let glass_count = (self.glass_staging.len() / GLASS_FLOATS) as u64;
        let srgb = if frame.format.is_srgb() { 1.0 } else { 0.0 };
        let globals = [frame.size[0] as f32, frame.size[1] as f32, srgb, scale];
        frame.queue.write_buffer(&self.globals, 0, &floats_to_bytes(&globals));
        for (pipe, staging, count) in [
            (&mut self.quads, &self.quad_staging, quad_count),
            (&mut self.glyphs, &self.glyph_staging, glyph_count),
            (&mut self.images, &self.image_staging, image_count),
            (&mut self.glass, &self.glass_staging, glass_count),
        ] {
            pipe.reserve(frame.device, count);
            if count > 0 {
                frame.queue.write_buffer(&pipe.instances, 0, &floats_to_bytes(staging));
            }
            pipe.pipeline(frame.device, frame.format);
        }
        self.quads.bind(frame.device, &self.globals, None, None);
        self.glyphs.bind(frame.device, &self.globals, Some(self.atlas.view()), None);
        self.images.bind(frame.device, &self.globals, Some(self.image_atlas.view()), Some(&self.sampler));

        // Le flou partagé du verre, avant la passe de l'interface.
        let mut blur_passes = 0;
        if let (Some(backdrop), true) = (backdrop, glass_count > 0) {
            let levels = blur::levels_for(encoded.max_blur);
            let stamp = if timing { self.timer.as_ref().and_then(|t| t.writes(true, false)) } else { None };
            blur_passes = self.blur.run(frame.device, frame.encoder, backdrop, frame.format, frame.size, levels, stamp);
            if self.blur.generation != self.glass_generation {
                self.glass.group = None;
                self.glass_generation = self.blur.generation;
            }
            if let Some(view) = self.blur.result() {
                self.glass.bind(frame.device, &self.globals, Some(view), Some(&self.sampler));
            }
        }

        let attachments = [Some(wgpu::RenderPassColorAttachment {
            view: frame.target,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
        })];
        let stamp = if timing { self.timer.as_ref().and_then(|t| t.writes(blur_passes == 0, true)) } else { None };
        let mut pass = frame.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("YuyuFrame"),
            color_attachments: &attachments,
            timestamp_writes: stamp,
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
                Kind::Images => &self.images,
                Kind::Glass => &self.glass,
            };
            let Some(group) = pipe.group.as_ref() else { continue };
            if current != Some(batch.kind) {
                pass.set_pipeline(pipe.get(frame.format));
                pass.set_bind_group(0, group, &[]);
                current = Some(batch.kind);
            }
            let [x, y, w, h] = batch.scissor;
            pass.set_scissor_rect(x, y, w, h);
            pass.draw(0..6, batch.start..batch.end);
            draw_calls += 1;
        }
        drop(pass);
        if let (true, Some(timer)) = (timing, self.timer.as_mut()) {
            timer.finish(frame.encoder);
        }
        DrawStats {
            quads: quad_count as usize,
            glyphs: glyph_count as usize,
            images: image_count as usize,
            glass: encoded.glass,
            draw_calls,
            blur_passes,
            cpu_ms: started.elapsed().as_secs_f32() * 1000.0,
            gpu_ms: self.timer.as_ref().and_then(|t| t.last_ms),
            backdrop: backdrop.is_some(),
            glyph_atlas: self.atlas.size(),
            image_atlas: self.image_atlas.size(),
            image_evictions: self.image_atlas.evictions,
            target: frame.size,
            scale,
        }
    }

    /// Remplit les tampons et les séries. `Err` si un atlas est plein (à refaire).
    fn encode(&mut self, queue: &wgpu::Queue, scene: &Scene, scale: f32, size: [u32; 2], glass_ready: bool, degrade: bool) -> Result<Encoded, Full> {
        self.quad_staging.clear();
        self.glyph_staging.clear();
        self.image_staging.clear();
        self.glass_staging.clear();
        self.batches.clear();
        let mut encoded = Encoded::default();
        let full = [0, 0, size[0], size[1]];
        let mut clips: Vec<ClipState> = Vec::new();
        for item in scene.items() {
            let (scissor, clip) = clips.last().map_or((full, NO_CLIP), |c| (c.scissor, c.data));
            match item {
                Primitive::Quad(quad) => self.push_quad(quad, &clip, scissor),
                Primitive::Text(run) => {
                    let before = (self.glyph_staging.len() / GLYPH_FLOATS) as u32;
                    self.encode_text(queue, run, scale, &clip)?;
                    let after = (self.glyph_staging.len() / GLYPH_FLOATS) as u32;
                    for index in before..after {
                        extend(&mut self.batches, Kind::Glyphs, index, scissor);
                    }
                }
                Primitive::Image(image) => {
                    let px = [image.rect.w * scale, image.rect.h * scale];
                    let raster = image.image.raster_size(px);
                    match self.image_atlas.get(queue, &image.image, raster) {
                        images::Lookup::Found(entry) => {
                            let index = (self.image_staging.len() / IMAGE_FLOATS) as u32;
                            encode_image(image, entry.origin, entry.size, &clip, &mut self.image_staging);
                            extend(&mut self.batches, Kind::Images, index, scissor);
                        }
                        images::Lookup::Empty => {}
                        images::Lookup::Full if degrade => self.push_quad(&image.placeholder(), &clip, scissor),
                        images::Lookup::Full => return Err(Full::Images),
                    }
                }
                Primitive::Glass(glass) => {
                    encoded.glass += 1;
                    if glass_ready {
                        encoded.max_blur = encoded.max_blur.max(glass.blur * scale);
                        let index = (self.glass_staging.len() / GLASS_FLOATS) as u32;
                        encode_glass(glass, &clip, &mut self.glass_staging);
                        extend(&mut self.batches, Kind::Glass, index, scissor);
                    } else {
                        self.push_quad(&glass.opaque(), &clip, scissor);
                    }
                }
                Primitive::ClipPush(new) => {
                    let clip = clips.last().map_or(*new, |outer| outer.clip.within(new));
                    let r = clip.rect;
                    let data = [r.x * scale, r.y * scale, (r.x + r.w) * scale, (r.y + r.h) * scale, clip.radii[0] * scale, clip.radii[1] * scale, clip.radii[2] * scale, clip.radii[3] * scale];
                    clips.push(ClipState { clip, scissor: to_scissor(r, scale, size), data });
                }
                Primitive::ClipPop => {
                    clips.pop();
                }
            }
        }
        Ok(encoded)
    }

    fn push_quad(&mut self, quad: &Quad, clip: &[f32; 8], scissor: [u32; 4]) {
        let index = (self.quad_staging.len() / QUAD_FLOATS) as u32;
        encode_quad(quad, clip, &mut self.quad_staging);
        extend(&mut self.batches, Kind::Quads, index, scissor);
    }

    /// Les lettres d'un texte : rendues et rangées dans l'atlas au besoin.
    fn encode_text(&mut self, queue: &wgpu::Queue, run: &TextRun, scale: f32, clip: &[f32; 8]) -> Result<(), Full> {
        let color = run.color;
        for placed in &run.layout.glyphs {
            let physical = placed.glyph.physical((run.at[0] * scale, (run.at[1] + placed.baseline) * scale), scale);
            let entry = match self.atlas.get(queue, physical.cache_key) {
                Lookup::Found(Some(entry)) => entry,
                // Une espace, ou une lettre que la police ne sait pas rendre en masque.
                Lookup::Found(None) => continue,
                Lookup::Full => return Err(Full::Glyphs),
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
            self.glyph_staging.extend_from_slice(clip);
        }
        Ok(())
    }
}

/// Ajoute l'instance `index` à la dernière série si elle la prolonge, sinon ouvre une série.
fn extend(batches: &mut Vec<Batch>, kind: Kind, index: u32, scissor: [u32; 4]) {
    if let Some(last) = batches.last_mut()
        && last.kind == kind
        && last.scissor == scissor
        && last.end == index
    {
        last.end = index + 1;
        return;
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

fn rgba(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

/// Les `f32` d'un quad, dans l'ordre de `Quad` dans `quad.wgsl`.
fn encode_quad(quad: &Quad, clip: &[f32; 8], out: &mut Vec<f32>) {
    let start = out.len();
    let r = quad.rect;
    out.extend_from_slice(&[r.x, r.y, r.w, r.h]);
    out.extend_from_slice(&quad.clamped_radii());
    let border = quad.border.filter(|b| b.width > 0.0);
    out.extend_from_slice(&border.map_or([0.0; 4], |b| rgba(b.color)));
    let shadow = quad.shadow.filter(|s| s.color.a > 0.0);
    out.extend_from_slice(&shadow.map_or([0.0; 4], |s| rgba(s.color)));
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
        colors[k] = rgba(*c);
    }
    out.extend_from_slice(&offsets);
    for c in colors {
        out.extend_from_slice(&c);
    }
    out.extend_from_slice(clip);
    debug_assert_eq!(out.len() - start, QUAD_FLOATS);
}

/// Les `f32` d'une image (`Img`, image.wgsl).
fn encode_image(image: &ImageQuad, origin: [u32; 2], size: [u32; 2], clip: &[f32; 8], out: &mut Vec<f32>) {
    let start = out.len();
    let r = image.rect;
    out.extend_from_slice(&[r.x, r.y, r.w, r.h]);
    out.extend_from_slice(&[origin[0] as f32, origin[1] as f32, size[0] as f32, size[1] as f32]);
    out.extend_from_slice(&rgba(image.tint));
    out.extend_from_slice(&image.clamped_radii());
    out.extend_from_slice(clip);
    debug_assert_eq!(out.len() - start, IMAGE_FLOATS);
}

/// Les `f32` d'un panneau de verre (`Glass`, glass.wgsl).
fn encode_glass(glass: &Glass, clip: &[f32; 8], out: &mut Vec<f32>) {
    let start = out.len();
    let r = glass.rect;
    out.extend_from_slice(&[r.x, r.y, r.w, r.h]);
    out.extend_from_slice(&glass.clamped_radii());
    out.extend_from_slice(&rgba(glass.tint));
    let border = glass.border.filter(|b| b.width > 0.0);
    out.extend_from_slice(&border.map_or([0.0; 4], |b| rgba(b.color)));
    let saturation = if glass.saturation.is_finite() { glass.saturation.clamp(0.0, 3.0) } else { 1.0 };
    out.extend_from_slice(&[border.map_or(0.0, |b| b.width), saturation, 0.0, 0.0]);
    out.extend_from_slice(clip);
    debug_assert_eq!(out.len() - start, GLASS_FLOATS);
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
    use crate::scene::Shadow;

    #[test]
    fn un_quad_tient_dans_son_instance() {
        let mut out = Vec::new();
        let fill = Fill::Linear { angle: 1.0, stops: (0..10).map(|i| (i as f32 / 10.0, Color::argb(0xFF000000 | i))).collect() };
        let quad = Quad::new(Rect::new(1.0, 2.0, 3.0, 4.0), fill)
            .radius(1.0)
            .border(1.0, Color::argb(0xFFFFFFFF))
            .shadow(Shadow { offset: [1.0, 2.0], blur: 4.0, spread: 1.0, color: Color::argb(0x80000000) });
        encode_quad(&quad, &NO_CLIP, &mut out);
        assert_eq!(out.len(), QUAD_FLOATS);
        assert_eq!(&out[0..4], &[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(out[19], MAX_STOPS as f32, "arrêts limités");
        assert_eq!(&out[20..24], &[1.0, 2.0, 0.0, 1.0]);
        assert_eq!(&out[64..72], &NO_CLIP);
    }

    #[test]
    fn image_et_verre_tiennent_dans_leur_instance() {
        let image = crate::image::Image::from_rgba(2, 2, vec![255; 16]).unwrap();
        let mut out = Vec::new();
        encode_image(&ImageQuad::new(Rect::new(0.0, 0.0, 8.0, 8.0), &image).radius(2.0), [3, 4], [2, 2], &NO_CLIP, &mut out);
        assert_eq!(out.len(), IMAGE_FLOATS);
        assert_eq!(&out[4..8], &[3.0, 4.0, 2.0, 2.0]);
        out.clear();
        encode_glass(&Glass::new(Rect::new(0.0, 0.0, 8.0, 8.0)).border(1.0, Color::argb(0x40FFFFFF)), &NO_CLIP, &mut out);
        assert_eq!(out.len(), GLASS_FLOATS);
        assert_eq!(out[16], 1.0);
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
