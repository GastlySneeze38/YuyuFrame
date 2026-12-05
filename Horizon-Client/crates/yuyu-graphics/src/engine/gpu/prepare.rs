//! La préparation d'une image : la scène parcourue dans l'ordre, chaque primitive encodée en
//! instance de sa sorte avec son **numéro d'ordre** (`order.rs`), les lettres et les images rangées
//! dans leurs atlas.
//!
//! Ce qui ne peut toucher aucun pixel (hors de la cible ou de sa découpe) n'est pas encodé : ni
//! instance, ni place dans un atlas. Les éléments d'un calque reçoivent tous le numéro du calque,
//! calculé à sa fermeture sur le rectangle qui les couvre.

use super::atlas::{glyphs, images};
use super::batch::Kind;
use super::kinds::{self, ClipData, NO_CLIP};
use super::order::{self, PxRect, EMPTY};
use super::{wgpu, GpuRenderer, FLOATS};
use crate::scene::{Clip, Primitive, Quad, Scene, TextRun};

/// Ce qu'un encodage a compté.
#[derive(Default)]
pub(super) struct Encoded {
    pub glass: usize,
    /// Le flou le plus fort demandé par un panneau de verre, en pixels de la cible.
    pub max_blur: f32,
    /// Ce que couvrent les panneaux de verre, en pixels de la cible : le flou s'y limite.
    pub glass_region: PxRect,
}

/// La découpe en cours pendant l'encodage.
#[derive(Clone, Copy)]
struct ClipState {
    clip: Clip,
    /// Les pixels qu'elle laisse passer.
    pixels: PxRect,
    data: ClipData,
}

/// Le calque en cours, s'il y en a un.
#[derive(Default)]
struct Layer {
    depth: u32,
    /// Le nombre d'instances de chaque sorte à son ouverture.
    start: [usize; 4],
    bounds: PxRect,
}

/// Ce qu'il faut savoir pendant l'encodage d'une primitive.
struct Ctx {
    scale: f32,
    size: [u32; 2],
    clip: ClipData,
    clip_pixels: PxRect,
}

impl GpuRenderer {
    /// Remplit les instances (dans l'ordre de la scène) et leurs numéros d'ordre.
    pub(super) fn encode(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene, scale: f32, size: [u32; 2], glass_ready: bool) -> Encoded {
        for k in 0..4 {
            self.staging[k].clear();
            self.orders[k].clear();
        }
        self.grid.reset(size);
        let mut encoded = Encoded::default();
        let full = [0, 0, size[0], size[1]];
        let mut clips: Vec<ClipState> = Vec::new();
        let mut layer = Layer::default();
        let mut prefetched = false;
        let items = scene.items();
        for (index, item) in items.iter().enumerate() {
            let (clip_pixels, clip) = clips.last().map_or((full, NO_CLIP), |c| (c.pixels, c.data));
            let ctx = Ctx { scale, size, clip, clip_pixels };
            match item {
                Primitive::Quad(quad) => self.push_quad(quad, &ctx, &mut layer),
                Primitive::Text(run) => self.push_text(device, queue, run, &ctx, &mut layer, &items[index..], &mut prefetched),
                Primitive::Image(image) => {
                    let r = image.rect;
                    let bounds = order::intersect(order::to_pixels(r.x, r.y, r.w, r.h, 1.0 / scale, scale, size), clip_pixels);
                    if order::is_empty(bounds) {
                        continue;
                    }
                    let raster = image.image.raster_size([r.w * scale, r.h * scale]);
                    match self.image_atlas.get(device, queue, &image.image, raster) {
                        images::Lookup::Found(place) => {
                            kinds::image::encode(image, place, &clip, &mut self.staging[Kind::Images.index()]);
                            let order = self.order(bounds, &mut layer);
                            self.orders[Kind::Images.index()].push(order);
                        }
                        images::Lookup::Empty => {}
                        // Plus de place, même en sortant ce qui ne sert pas : sa couleur moyenne.
                        images::Lookup::Full => self.push_quad(&image.placeholder(), &ctx, &mut layer),
                    }
                }
                Primitive::Glass(glass) => {
                    encoded.glass += 1;
                    if !glass_ready {
                        self.push_quad(&glass.opaque(), &ctx, &mut layer);
                        continue;
                    }
                    let r = glass.rect;
                    let bounds = order::intersect(order::to_pixels(r.x, r.y, r.w, r.h, 1.0 / scale, scale, size), clip_pixels);
                    if order::is_empty(bounds) {
                        continue;
                    }
                    encoded.max_blur = encoded.max_blur.max(glass.blur * scale);
                    encoded.glass_region = order::union(encoded.glass_region, bounds);
                    kinds::glass::encode(glass, &clip, &mut self.staging[Kind::Glass.index()]);
                    let order = self.order(bounds, &mut layer);
                    self.orders[Kind::Glass.index()].push(order);
                }
                Primitive::ClipPush(new) => {
                    let clip = clips.last().map_or(*new, |outer| outer.clip.within(new));
                    let r = clip.rect;
                    let pixels = order::intersect(order::to_pixels(r.x, r.y, r.w, r.h, 0.0, scale, size), clip_pixels);
                    let data = [r.x * scale, r.y * scale, (r.x + r.w) * scale, (r.y + r.h) * scale, clip.radii[0] * scale, clip.radii[1] * scale, clip.radii[2] * scale, clip.radii[3] * scale];
                    clips.push(ClipState { clip, pixels, data });
                }
                Primitive::ClipPop => {
                    clips.pop();
                }
                Primitive::LayerPush => {
                    if layer.depth == 0 {
                        layer.start = std::array::from_fn(|k| self.orders[k].len());
                        layer.bounds = EMPTY;
                    }
                    layer.depth += 1;
                }
                Primitive::LayerPop => {
                    if layer.depth > 0 {
                        layer.depth -= 1;
                        if layer.depth == 0 {
                            self.close_layer(&layer);
                        }
                    }
                }
            }
        }
        // Un calque laissé ouvert se ferme avec la scène.
        if layer.depth > 0 {
            self.close_layer(&layer);
        }
        encoded
    }

    /// Le numéro d'un élément couvrant `bounds` ; dans un calque, celui du calque (posé à sa
    /// fermeture).
    fn order(&mut self, bounds: PxRect, layer: &mut Layer) -> u32 {
        if layer.depth > 0 {
            layer.bounds = order::union(layer.bounds, bounds);
            0
        } else {
            self.grid.place(bounds)
        }
    }

    fn close_layer(&mut self, layer: &Layer) {
        if order::is_empty(layer.bounds) {
            return;
        }
        let order = self.grid.place(layer.bounds);
        for (orders, start) in self.orders.iter_mut().zip(layer.start) {
            for o in &mut orders[start..] {
                *o = order;
            }
        }
    }

    fn push_quad(&mut self, quad: &Quad, ctx: &Ctx, layer: &mut Layer) {
        // Ce que le vertex shader du quad couvre : l'ombre, plus un pixel pour l'anticrénelage.
        let reach = quad.shadow.filter(|s| s.color.a > 0.0).map_or(0.0, |s| s.blur.max(0.0) * 1.5 + s.spread.max(0.0) + s.offset[0].abs().max(s.offset[1].abs()));
        let r = quad.rect;
        let bounds = order::intersect(order::to_pixels(r.x, r.y, r.w, r.h, reach + 1.0 / ctx.scale, ctx.scale, ctx.size), ctx.clip_pixels);
        if order::is_empty(bounds) {
            return;
        }
        kinds::quad::encode(quad, &ctx.clip, &mut self.staging[Kind::Quads.index()]);
        let order = self.order(bounds, layer);
        self.orders[Kind::Quads.index()].push(order);
    }

    /// Les lettres d'un texte : rendues et rangées dans l'atlas au besoin, toutes au numéro du
    /// rectangle qui les couvre. Une lettre hors de la découpe n'est pas encodée.
    ///
    /// À la première lettre manquante de l'image, toutes les lettres de la suite de la scène
    /// (`rest`) qui manquent sont rendues d'un coup, sur plusieurs fils ; une image dont toutes
    /// les lettres sont déjà rangées ne paie rien de plus.
    #[allow(clippy::too_many_arguments)]
    fn push_text(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, run: &TextRun, ctx: &Ctx, layer: &mut Layer, rest: &[Primitive], prefetched: &mut bool) {
        let scale = ctx.scale;
        let glyphs = Kind::Glyphs.index();
        let before = self.staging[glyphs].len() / FLOATS[glyphs];
        let mut bounds = EMPTY;
        for placed in &run.layout.glyphs {
            let physical = placed.glyph.physical((run.at[0] * scale, (run.at[1] + placed.baseline) * scale), scale);
            let mut lookup = self.glyph_atlas.get(physical.cache_key);
            if let glyphs::Lookup::Missing = lookup {
                if !*prefetched {
                    *prefetched = true;
                    let runs = rest.iter().filter_map(|item| if let Primitive::Text(run) = item { Some(run) } else { None });
                    self.glyph_atlas.prefetch(runs.flat_map(|run| run.layout.glyphs.iter().map(move |p| p.glyph.physical((run.at[0] * scale, (run.at[1] + p.baseline) * scale), scale).cache_key)));
                }
                lookup = self.glyph_atlas.render(device, queue, physical.cache_key);
            }
            let entry = match lookup {
                glyphs::Lookup::Found(entry) => entry,
                // Une espace, ou une lettre que la police ne sait pas rendre en masque.
                glyphs::Lookup::Blank | glyphs::Lookup::Missing => continue,
                // Plus de place, même avec toutes les pages : la lettre n'est pas dessinée.
                glyphs::Lookup::Full => continue,
            };
            let at = [(physical.x + entry.left) as f32, (physical.y - entry.top) as f32];
            let [w, h] = entry.place.size.map(|v| v as f32);
            let rect = order::intersect(order::to_pixels(at[0], at[1], w, h, 0.0, 1.0, ctx.size), ctx.clip_pixels);
            if order::is_empty(rect) {
                continue;
            }
            kinds::glyph::encode(at, entry.place, run.color, &ctx.clip, &mut self.staging[glyphs]);
            bounds = order::union(bounds, rect);
        }
        let after = self.staging[glyphs].len() / FLOATS[glyphs];
        if after > before {
            let order = self.order(bounds, layer);
            self.orders[glyphs].extend(std::iter::repeat_n(order, after - before));
        }
    }
}
