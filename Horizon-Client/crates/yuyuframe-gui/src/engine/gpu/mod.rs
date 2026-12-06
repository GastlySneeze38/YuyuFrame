//! Le moteur GPU : la scène dessinée par wgpu, dans l'image du jeu.
//!
//! [`GpuFrame`] est **le contrat** : tout ce qu'une porte doit fournir pour une image. Une porte (le
//! flou des menus détourné sur PC, un appel dans le moteur mobile, l'aperçu hors jeu, une accroche
//! qu'Horizon ajouterait) remplit ce contrat et appelle [`GpuRenderer::draw`] ; rien d'autre dans la
//! bibliothèque ne sait d'où vient le GPU.
//!
//! Ce fichier ne fait que l'enchaînement d'une image ; le reste a sa place :
//!
//! - `prepare.rs` : la scène parcourue et encodée en instances, ce qui est hors de vue écarté ;
//! - `order.rs` : le numéro d'ordre de chaque élément, calculé par chevauchement (GPUI) ;
//! - `batch.rs` : les instances rangées par numéro, et les **séries** de même sorte, chacune un
//!   seul appel de dessin instancié (bibliotheque-graphique.md § Le regroupement des dessins) ;
//! - `upload.rs` : le tampon unique de l'image, envoyé en une fois ;
//! - `kinds/` : une sorte par dossier, l'encodage de son instance et son shader côte à côte, plus
//!   le pipeline instancié commun ;
//! - `atlas/` : les lettres et les images, dans un atlas en pages commun ;
//! - `effects/` : le flou partagé du verre, avant la passe de l'interface ;
//! - `timing.rs` : le temps GPU, par horodatage ;
//! - `shaders/` : le WGSL commun (découpe, conversions).
//!
//! Règles de performance (bibliotheque-graphique.md § Les règles de performance) : tous les
//! pipelines préparés d'un coup, une fois par format ([`GpuRenderer::prepare`]), avec le cache de
//! pipelines du GPU quand il en a un ; un seul tampon, agrandi par deux, envoyé une fois par image ;
//! une seule passe pour l'interface ; rien quand la scène est vide.

mod atlas;
mod batch;
#[cfg(all(test, feature = "own-wgpu"))]
mod checks;
mod effects;
mod kinds;
mod order;
mod paths;
mod prepare;
mod timing;
mod upload;

/// Le wgpu avec lequel dessiner : celui du jeu sur PC (branché par le launcher), sinon celui de la
/// fonctionnalité `own-wgpu`. Une porte nomme ses types par ce chemin, pour être sûre de parler du
/// même wgpu que la bibliothèque.
pub use wgpu;

pub use super::stats::DrawStats;

use std::time::Instant;

use super::door::DoorCaps;
use crate::paint::Blend;
use crate::scene::{Primitive, Scene};
use atlas::glyphs::GlyphAtlas;
use atlas::images::ImageAtlas;
use batch::{Batch, Kind};
use effects::blur::{self, Blur};
use effects::tone::ToneReader;
pub use effects::tone::Tone;
use kinds::instanced::{self, Instanced, Texture};
use kinds::shader;
use order::Orders;
use timing::Timer;
use upload::Upload;

/// Les `f32` d'une instance de chaque sorte, dans l'ordre de [`Kind::ALL`].
const FLOATS: [usize; 4] = [kinds::glass::FLOATS, kinds::quad::FLOATS, kinds::image::FLOATS, kinds::glyph::FLOATS];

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

/// Le moteur GPU : ses pipelines, son tampon et ses atlas, gardés d'une image à l'autre.
pub struct GpuRenderer {
    /// Un pipeline par sorte, dans l'ordre de [`Kind::ALL`].
    pipes: [Instanced; 4],
    glyph_atlas: GlyphAtlas,
    image_atlas: ImageAtlas,
    sampler: wgpu::Sampler,
    blur: Blur,
    upload: Upload,
    /// Les générations que lient les groupes : tampon, lettres, images, flou.
    bound: [u64; 4],
    cache: Option<wgpu::PipelineCache>,
    /// Les formats de cible pour lesquels tous les pipelines sont prêts.
    prepared: Vec<wgpu::TextureFormat>,
    timer: Option<Timer>,
    timer_tried: bool,
    /// Préparés une fois, réutilisés : aucune allocation par image en régime normal. Par sorte
    /// (indexés par [`Kind::index`]) : les instances dans l'ordre de la scène, leurs numéros,
    /// l'ordre où les écrire, et leurs numéros une fois rangés.
    staging: [Vec<f32>; 4],
    orders: [Vec<u32>; 4],
    perms: [Vec<u32>; 4],
    sorted: [Vec<u32>; 4],
    batches: Vec<Batch>,
    grid: Orders,
    /// Le moteur du « monde » de la scène ([`crate::Scene::end_world`]) : à part, avec ses propres
    /// tampons, parce que deux envois dans le même tampon avant la soumission de l'image se
    /// marcheraient dessus. Créé au premier monde.
    world: Option<Box<GpuRenderer>>,
    /// Les chemins rendus en masque, gardés tant qu'ils servent.
    paths: paths::PathCache,
    /// Le mode de fusion de chaque quad, dans l'ordre de la scène (presque toujours `Normal`).
    quad_blends: Vec<crate::paint::Blend>,
    /// La clarté du fond, relue seulement quand elle est demandée ([`GpuRenderer::want_backdrop_tone`]).
    tone: Option<ToneReader>,
    tone_wanted: bool,
}

impl GpuRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        Self::with_pipeline_cache(device, None)
    }

    /// Avec le cache de pipelines du GPU, si le `device` l'a (`Features::PIPELINE_CACHE`, Vulkan) :
    /// `data` est ce qu'a rendu [`GpuRenderer::pipeline_cache_data`] à une partie précédente, sur
    /// la même machine. Les pipelines se préparent alors bien plus vite au premier dessin.
    /// Des données venues d'une autre carte, d'un autre pilote ou d'une autre version de wgpu sont
    /// reconnues et ignorées (le cache repart vide).
    pub fn with_pipeline_cache(device: &wgpu::Device, data: Option<&[u8]>) -> Self {
        let cache = device.features().contains(wgpu::Features::PIPELINE_CACHE).then(|| {
            // SAFETY : `data` ne vient que de `pipeline_cache_data` (gardé sur le disque par
            // l'hôte) ; wgpu vérifie son en-tête (carte, pilote, version) et, avec `fallback`,
            // repart d'un cache vide s'il ne convient pas.
            unsafe { device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor { label: Some("yuyuframe-gui"), data, fallback: true }) }
        });
        let sampler = instanced::linear_sampler(device);
        let pipe = |label, source, texture| Instanced::new(device, label, shader(source), texture);
        Self {
            pipes: [
                pipe("yuyuframe-gui verre", kinds::glass::SHADER, Texture::Filtered),
                pipe("yuyuframe-gui quads", kinds::quad::SHADER, Texture::None).with_blends(),
                pipe("yuyuframe-gui images", kinds::image::SHADER, Texture::AtlasFiltered),
                pipe("yuyuframe-gui glyphs", kinds::glyph::SHADER, Texture::AtlasFiltered),
            ],
            glyph_atlas: GlyphAtlas::new(device),
            image_atlas: ImageAtlas::new(device),
            blur: Blur::new(device, sampler.clone()),
            sampler,
            upload: Upload::new(device, FLOATS.map(|f| f as u64 * 4)),
            bound: [u64::MAX; 4],
            cache,
            prepared: Vec::new(),
            timer: None,
            timer_tried: false,
            staging: Default::default(),
            orders: Default::default(),
            perms: Default::default(),
            sorted: Default::default(),
            batches: Vec::new(),
            grid: Orders::default(),
            world: None,
            paths: Default::default(),
            quad_blends: Vec::new(),
            tone: None,
            tone_wanted: false,
        }
    }

    /// Prépare d'un coup tous les pipelines (interface et flou) pour une cible de ce format : la
    /// première image qui en a besoin ne les crée plus un par un. Une porte l'appelle dès qu'elle
    /// connaît le format, avant d'avoir quoi que ce soit à dessiner si elle le peut ; [`draw`]
    /// l'appelle de toute façon. Les polices sont chargées au passage.
    ///
    /// [`draw`]: GpuRenderer::draw
    pub fn prepare(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        if self.prepared.contains(&format) {
            return;
        }
        for pipe in &mut self.pipes {
            pipe.pipeline(device, format, self.cache.as_ref());
        }
        self.blur.pipelines(device, format, self.cache.as_ref());
        crate::text::warm_up();
        self.prepared.push(format);
    }

    /// Ce que le cache de pipelines a appris, à garder sur le disque pour la partie suivante
    /// ([`GpuRenderer::with_pipeline_cache`]). `None` sans cache.
    /// Demande (ou non) la clarté du fond : relue toutes les quelques images, en différé, tant que
    /// c'est demandé ([`GpuRenderer::backdrop_tone`]). Ne coûte rien quand rien ne la demande.
    pub fn want_backdrop_tone(&mut self, on: bool) {
        self.tone_wanted = on;
    }

    /// La dernière clarté du fond relue, s'il y en a une (une ou deux images de retard).
    pub fn backdrop_tone(&self) -> Option<&Tone> {
        self.tone.as_ref().and_then(|t| t.last.as_ref())
    }

    pub fn pipeline_cache_data(&self) -> Option<Vec<u8>> {
        self.cache.as_ref().and_then(|c| c.get_data())
    }

    /// Dessine la scène dans l'image que donne la porte. Le monde de la scène
    /// ([`Scene::end_world`]) est dessiné d'abord, puis le reste : le verre voit le monde flouté.
    pub fn draw(&mut self, frame: GpuFrame<'_>, scene: &Scene) -> DrawStats {
        let items = scene.items();
        let Some(end) = scene.world_end() else {
            return self.draw_items(frame, items, scene.size());
        };
        let mut world_stats = DrawStats::default();
        if end > 0 {
            let world = self.world.get_or_insert_with(|| Box::new(GpuRenderer::new(frame.device)));
            let first = GpuFrame {
                device: frame.device,
                queue: frame.queue,
                encoder: &mut *frame.encoder,
                target: frame.target,
                format: frame.format,
                size: frame.size,
                caps: DoorCaps { backdrop: false, ..frame.caps },
                backdrop: None,
            };
            world_stats = world.draw_items(first, &items[..end], scene.size());
        }
        let mut stats = self.draw_items(frame, &items[end + 1..], scene.size());
        stats.quads += world_stats.quads;
        stats.glyphs += world_stats.glyphs;
        stats.images += world_stats.images;
        stats.draw_calls += world_stats.draw_calls;
        stats.cpu_ms += world_stats.cpu_ms;
        stats.gpu_ms = match (stats.gpu_ms, world_stats.gpu_ms) {
            (Some(a), Some(b)) => Some(a + b),
            (a, b) => a.or(b),
        };
        stats
    }

    fn draw_items(&mut self, frame: GpuFrame<'_>, items: &[Primitive], gui: [f32; 2]) -> DrawStats {
        let started = Instant::now();
        if items.is_empty() || frame.size.contains(&0) {
            return DrawStats::default();
        }
        // Échelle interface → pixels : la scène a été remplie en pixels d'interface.
        let scale = if gui[0] > 0.0 { frame.size[0] as f32 / gui[0] } else { 1.0 };
        self.prepare(frame.device, frame.format);
        if self.timer.is_none() && !self.timer_tried {
            self.timer_tried = true;
            self.timer = Timer::new(frame.device, frame.queue);
        }
        let timing = self.timer.as_mut().is_some_and(Timer::begin);
        let backdrop = frame.backdrop.filter(|b| frame.caps.backdrop && Blur::accepts(b, frame.format, frame.size));
        if let (true, Some(backdrop)) = (self.tone_wanted, backdrop) {
            let sampler = self.sampler.clone();
            self.tone.get_or_insert_with(|| ToneReader::new(frame.device, sampler)).step(frame.device, frame.encoder, backdrop, frame.size);
        }

        // Les instances dans l'ordre de la scène, puis rangées par numéro, puis les séries.
        self.glyph_atlas.begin_frame();
        self.image_atlas.begin_frame();
        self.paths.begin_frame();
        let encoded = self.encode(frame.device, frame.queue, items, scale, frame.size, backdrop.is_some());
        for k in 0..4 {
            batch::sort(&self.orders[k], &mut self.perms[k], &mut self.sorted[k]);
        }
        batch::batches([&self.sorted[0], &self.sorted[1], &self.sorted[2], &self.sorted[3]], &mut self.batches);
        let counts: [usize; 4] = std::array::from_fn(|k| self.orders[k].len());

        // Un seul envoi : les globales et toutes les instances.
        self.upload.reserve(frame.device, std::array::from_fn(|k| (counts[k] * FLOATS[k] * 4) as u64));
        let srgb = if frame.format.is_srgb() { 1.0 } else { 0.0 };
        let globals = [frame.size[0] as f32, frame.size[1] as f32, srgb, scale];
        let sections = std::array::from_fn(|k| (self.staging[k].as_slice(), self.perms[k].as_slice(), FLOATS[k]));
        let offsets = self.upload.write(frame.queue, globals, sections);

        // Les groupes, refaits seulement quand ce qu'ils lient a changé.
        let generations = [self.upload.generation, self.glyph_atlas.generation(), self.image_atlas.generation(), u64::MAX];
        if generations[0] != self.bound[0] {
            for pipe in &mut self.pipes {
                pipe.group = None;
            }
        }
        if generations[1] != self.bound[1] {
            self.pipes[Kind::Glyphs.index()].group = None;
        }
        if generations[2] != self.bound[2] {
            self.pipes[Kind::Images.index()].group = None;
        }
        self.bound[..3].copy_from_slice(&generations[..3]);
        let [_, quads, images, glyphs] = &mut self.pipes;
        quads.bind(frame.device, self.upload.globals(), self.upload.window(Kind::Quads), None, None);
        glyphs.bind(frame.device, self.upload.globals(), self.upload.window(Kind::Glyphs), Some(self.glyph_atlas.view()), Some(&self.sampler));
        images.bind(frame.device, self.upload.globals(), self.upload.window(Kind::Images), Some(self.image_atlas.view()), Some(&self.sampler));

        // Le flou partagé du verre, avant la passe de l'interface, limité aux panneaux.
        let mut blur_passes = 0;
        let glass_count = counts[Kind::Glass.index()];
        if let (Some(backdrop), true) = (backdrop, glass_count > 0) {
            let levels = blur::levels_for(encoded.max_blur);
            let stamp = if timing { self.timer.as_ref().and_then(|t| t.writes(true, false)) } else { None };
            blur_passes = self.blur.run(frame.device, frame.encoder, backdrop, frame.format, frame.size, levels, encoded.glass_region, stamp);
            if self.blur.generation != self.bound[3] {
                self.pipes[Kind::Glass.index()].group = None;
                self.bound[3] = self.blur.generation;
            }
            if let Some(view) = self.blur.result() {
                self.pipes[Kind::Glass.index()].bind(frame.device, self.upload.globals(), self.upload.window(Kind::Glass), Some(view), Some(&self.sampler));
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
            if batch.end <= batch.start {
                continue;
            }
            let pipe = &self.pipes[batch.kind.index()];
            let Some(group) = pipe.group.as_ref() else { continue };
            if current != Some(batch.kind) {
                pass.set_pipeline(pipe.get(frame.format));
                pass.set_bind_group(0, group, &[offsets[batch.kind.index()]]);
                current = Some(batch.kind);
            }
            if batch.kind == Kind::Quads && self.quad_blends.iter().any(|b| *b != Blend::Normal) {
                // Des quads en multiplier ou en écran : la série se coupe là où le mode change.
                let perm = &self.perms[Kind::Quads.index()];
                let blend_of = |i: u32| self.quad_blends[perm[i as usize] as usize];
                let mut start = batch.start;
                while start < batch.end {
                    let blend = blend_of(start);
                    let mut end = start + 1;
                    while end < batch.end && blend_of(end) == blend {
                        end += 1;
                    }
                    pass.set_pipeline(pipe.get_blend(frame.format, blend));
                    pass.draw(0..6, start..end);
                    draw_calls += 1;
                    start = end;
                }
                pass.set_pipeline(pipe.get(frame.format));
                continue;
            }
            pass.draw(0..6, batch.start..batch.end);
            draw_calls += 1;
        }
        drop(pass);
        if let (true, Some(timer)) = (timing, self.timer.as_mut()) {
            timer.finish(frame.encoder);
        }
        DrawStats {
            quads: counts[Kind::Quads.index()],
            glyphs: counts[Kind::Glyphs.index()],
            images: counts[Kind::Images.index()],
            glass: encoded.glass,
            draw_calls,
            blur_passes,
            cpu_ms: started.elapsed().as_secs_f32() * 1000.0,
            gpu_ms: self.timer.as_ref().and_then(|t| t.last_ms),
            backdrop: backdrop.is_some(),
            glyph_pages: self.glyph_atlas.pages(),
            image_pages: self.image_atlas.pages(),
            image_evictions: self.image_atlas.evictions(),
            target: frame.size,
            scale,
        }
    }
}
