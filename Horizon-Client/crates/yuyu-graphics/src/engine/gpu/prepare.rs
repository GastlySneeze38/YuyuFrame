//! La préparation d'une image : la scène parcourue dans l'ordre, chaque primitive encodée en
//! instance de sa sorte, les séries ouvertes au fil de l'eau, les lettres et les images rangées
//! dans leurs atlas.

use super::atlas::{glyphs, images};
use super::batch::{extend, to_scissor, Kind};
use super::kinds::{self, ClipData, NO_CLIP};
use super::{wgpu, GpuRenderer};
use crate::scene::{Clip, Primitive, Quad, Scene, TextRun};

/// Quel atlas a manqué de place.
#[derive(Clone, Copy, Debug)]
pub(super) enum Full {
    Glyphs,
    Images,
}

/// Ce qu'un encodage a compté.
#[derive(Default)]
pub(super) struct Encoded {
    pub glass: usize,
    /// Le flou le plus fort demandé par un panneau de verre, en pixels de la cible.
    pub max_blur: f32,
}

/// La découpe en cours pendant l'encodage.
#[derive(Clone, Copy)]
struct ClipState {
    clip: Clip,
    scissor: [u32; 4],
    data: ClipData,
}

impl GpuRenderer {
    /// Remplit les tampons et les séries. `Err` si un atlas est plein (à refaire).
    pub(super) fn encode(&mut self, queue: &wgpu::Queue, scene: &Scene, scale: f32, size: [u32; 2], glass_ready: bool, degrade: bool) -> Result<Encoded, Full> {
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
                    let before = (self.glyph_staging.len() / kinds::glyph::FLOATS) as u32;
                    self.encode_text(queue, run, scale, &clip)?;
                    let after = (self.glyph_staging.len() / kinds::glyph::FLOATS) as u32;
                    for index in before..after {
                        extend(&mut self.batches, Kind::Glyphs, index, scissor);
                    }
                }
                Primitive::Image(image) => {
                    let px = [image.rect.w * scale, image.rect.h * scale];
                    let raster = image.image.raster_size(px);
                    match self.image_atlas.get(queue, &image.image, raster) {
                        images::Lookup::Found(entry) => {
                            let index = (self.image_staging.len() / kinds::image::FLOATS) as u32;
                            kinds::image::encode(image, entry.origin, entry.size, &clip, &mut self.image_staging);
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
                        let index = (self.glass_staging.len() / kinds::glass::FLOATS) as u32;
                        kinds::glass::encode(glass, &clip, &mut self.glass_staging);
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

    fn push_quad(&mut self, quad: &Quad, clip: &ClipData, scissor: [u32; 4]) {
        let index = (self.quad_staging.len() / kinds::quad::FLOATS) as u32;
        kinds::quad::encode(quad, clip, &mut self.quad_staging);
        extend(&mut self.batches, Kind::Quads, index, scissor);
    }

    /// Les lettres d'un texte : rendues et rangées dans l'atlas au besoin.
    fn encode_text(&mut self, queue: &wgpu::Queue, run: &TextRun, scale: f32, clip: &ClipData) -> Result<(), Full> {
        for placed in &run.layout.glyphs {
            let physical = placed.glyph.physical((run.at[0] * scale, (run.at[1] + placed.baseline) * scale), scale);
            let entry = match self.atlas.get(queue, physical.cache_key) {
                glyphs::Lookup::Found(Some(entry)) => entry,
                // Une espace, ou une lettre que la police ne sait pas rendre en masque.
                glyphs::Lookup::Found(None) => continue,
                glyphs::Lookup::Full => return Err(Full::Glyphs),
            };
            let at = [(physical.x + entry.left) as f32, (physical.y - entry.top) as f32];
            kinds::glyph::encode(at, entry.size, entry.origin, run.color, clip, &mut self.glyph_staging);
        }
        Ok(())
    }
}
