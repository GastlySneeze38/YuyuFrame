//! Le moteur GPU : la scène dessinée par wgpu, dans l'image du jeu.
//!
//! [`GpuFrame`] est **le contrat** : tout ce qu'une porte doit fournir pour une image. Une porte (le
//! flou des menus détourné sur PC, un appel dans le moteur mobile, l'aperçu hors jeu, une accroche
//! qu'Horizon ajouterait) remplit ce contrat et appelle [`GpuRenderer::draw`] ; rien d'autre dans la
//! bibliothèque ne sait d'où vient le GPU.
//!
//! Ce fichier ne fait que l'enchaînement d'une image ; le reste a sa place :
//!
//! - `prepare.rs` : la scène parcourue dans l'ordre et encodée en instances ;
//! - `batch.rs` : les **séries** de même sorte (quads, lettres, images, verre) et de même découpe,
//!   chacune un seul appel de dessin instancié (bibliotheque-graphique.md § Le regroupement des
//!   dessins, le modèle de GPUI). Une liste par-dessus un panneau passe par-dessus son texte aussi ;
//! - `kinds/` : une sorte par dossier, l'encodage de son instance et son shader côte à côte, plus
//!   le pipeline instancié commun ;
//! - `atlas/` : les lettres et les images, envoyées une fois par leur seule zone ;
//! - `effects/` : le flou partagé du verre, avant la passe de l'interface ;
//! - `timing.rs` : le temps GPU, par horodatage ;
//! - `shaders/` : le WGSL commun (découpe arrondie, conversions).
//!
//! Règles de performance (bibliotheque-graphique.md § Les règles de performance) : un pipeline par
//! sorte et par format de cible, créé une fois ; des tampons d'instances gardés d'une image à
//! l'autre et seulement agrandis (par deux) ; un envoi par tampon et par image ; une seule passe
//! pour l'interface ; rien quand la scène est vide.

mod atlas;
mod batch;
mod effects;
mod kinds;
mod prepare;
mod timing;

/// Le wgpu avec lequel dessiner : celui du jeu sur PC (branché par le launcher), sinon celui de la
/// fonctionnalité `own-wgpu`. Une porte nomme ses types par ce chemin, pour être sûre de parler du
/// même wgpu que la bibliothèque.
pub use wgpu;

pub use super::stats::DrawStats;

use std::time::Instant;

use super::door::DoorCaps;
use crate::scene::Scene;
use atlas::glyphs::Atlas;
use atlas::images::ImageAtlas;
use batch::{Batch, Kind};
use effects::blur::{self, Blur};
use kinds::instanced::{self, floats_to_bytes, Instanced, Texture};
use kinds::shader;
use prepare::{Encoded, Full};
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
            quads: Instanced::new(device, "yuyu-graphics quads", shader(kinds::quad::SHADER), kinds::quad::FLOATS, Texture::None),
            glyphs: Instanced::new(device, "yuyu-graphics glyphs", shader(kinds::glyph::SHADER), kinds::glyph::FLOATS, Texture::Exact),
            images: Instanced::new(device, "yuyu-graphics images", shader(kinds::image::SHADER), kinds::image::FLOATS, Texture::Filtered),
            glass: Instanced::new(device, "yuyu-graphics verre", shader(kinds::glass::SHADER), kinds::glass::FLOATS, Texture::Filtered),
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

        let quad_count = (self.quad_staging.len() / kinds::quad::FLOATS) as u64;
        let glyph_count = (self.glyph_staging.len() / kinds::glyph::FLOATS) as u64;
        let image_count = (self.image_staging.len() / kinds::image::FLOATS) as u64;
        let glass_count = (self.glass_staging.len() / kinds::glass::FLOATS) as u64;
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
}
