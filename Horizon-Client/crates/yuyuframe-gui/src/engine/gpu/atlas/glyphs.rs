//! L'atlas des lettres : des pages d'une composante (la couverture), où chaque lettre est rendue
//! une fois à sa taille en pixels par `swash` (l'organisation de glyphon), dans l'atlas en pages
//! commun (`pages.rs`).
//!
//! Pages de 1024², 16 au plus (autant que l'ancien atlas de 4096²) ; une page s'ajoute avant
//! qu'une lettre ne sorte. Une lettre en couleur (émoji) devient une [`Image`] gardée ici, que le
//! moteur dessine par l'atlas des images ; une lettre plus grande qu'une page n'est pas dessinée.

use std::collections::{HashMap, HashSet};

use cosmic_text::{CacheKey, SwashContent, SwashImage};

use super::pages::{Pages, Place, Policy};
use crate::image::Image;
use crate::engine::gpu::wgpu;

const SIDE: u32 = 1024;
const MAX_PAGES: u32 = 16;
/// Lettres sans image retenues (espaces…) avant de vider la liste.
const MAX_BLANKS: usize = 4096;
/// Lettres en couleur gardées (leur image est petite) avant de vider la liste.
const MAX_COLORS: usize = 512;

/// Une lettre dans l'atlas.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub place: Place,
    /// Décalage du coin haut-gauche de l'image par rapport au point de la lettre (`swash`).
    pub left: i32,
    pub top: i32,
}

/// Une lettre en couleur : son image, et le décalage de son coin comme pour [`Entry`].
#[derive(Clone)]
pub struct ColorGlyph {
    pub image: Image,
    pub left: i32,
    pub top: i32,
}

pub enum Lookup {
    Found(Entry),
    /// Une lettre en couleur, à dessiner comme une image.
    Color(ColorGlyph),
    /// Pas encore dans l'atlas : à rendre ([`GlyphAtlas::render`]).
    Missing,
    /// Rien à dessiner : une espace, une lettre en couleur, une lettre plus grande qu'une page.
    Blank,
    /// Plus de place, même avec toutes les pages.
    Full,
}

pub struct GlyphAtlas {
    pages: Pages<CacheKey, [i32; 2]>,
    blanks: HashSet<CacheKey>,
    colors: HashMap<CacheKey, ColorGlyph>,
    /// Les lettres rendues d'avance pour l'image en cours ([`GlyphAtlas::prefetch`]).
    ready: HashMap<CacheKey, Option<SwashImage>>,
    /// Gardé d'une image à l'autre : les clés à rendre d'avance.
    wanted: Vec<CacheKey>,
}

impl GlyphAtlas {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            pages: Pages::new(device, "yuyuframe-gui lettres", wgpu::TextureFormat::R8Unorm, 1, SIDE, MAX_PAGES, Policy::GrowFirst),
            blanks: HashSet::new(),
            colors: HashMap::new(),
            ready: HashMap::new(),
            wanted: Vec::new(),
        }
    }

    /// Rend d'un coup, sur plusieurs fils, celles des lettres `keys` qui ne sont pas encore dans
    /// l'atlas : la première image d'un écran n'attend plus ses lettres une à une. Elles sont
    /// rangées quand [`GlyphAtlas::render`] les demande.
    pub fn prefetch(&mut self, keys: impl IntoIterator<Item = CacheKey>) {
        self.wanted.clear();
        for key in keys {
            if !self.pages.contains(&key) && !self.blanks.contains(&key) && !self.colors.contains_key(&key) && !self.ready.contains_key(&key) {
                self.wanted.push(key);
            }
        }
        self.wanted.sort_unstable();
        self.wanted.dedup();
        if self.wanted.is_empty() {
            return;
        }
        let images = crate::text::rasterize_many(&self.wanted);
        self.ready.extend(self.wanted.iter().copied().zip(images));
    }

    pub fn view(&self) -> &wgpu::TextureView {
        self.pages.view()
    }

    pub fn pages(&self) -> u32 {
        self.pages.pages()
    }

    pub fn generation(&self) -> u64 {
        self.pages.generation
    }

    pub fn begin_frame(&mut self) {
        self.pages.begin_frame();
        // Ce qui a été rendu d'avance et n'a pas servi (lettre hors de la découpe) n'est pas
        // gardé : ce n'est qu'un raccourci pour l'image en cours.
        self.ready.clear();
    }

    /// La place de la lettre `key`, si elle est déjà rangée.
    pub fn get(&mut self, key: CacheKey) -> Lookup {
        if let Some((place, [left, top])) = self.pages.get(&key) {
            return Lookup::Found(Entry { place, left, top });
        }
        if self.blanks.contains(&key) {
            return Lookup::Blank;
        }
        if let Some(color) = self.colors.get(&key) {
            return Lookup::Color(color.clone());
        }
        Lookup::Missing
    }

    /// Rend la lettre `key` (ou prend celle rendue d'avance) et la range.
    pub fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: CacheKey) -> Lookup {
        let image = self.ready.remove(&key).unwrap_or_else(|| crate::text::rasterize(key));
        if let Some(i) = image.as_ref().filter(|i| i.content == SwashContent::Color) {
            let [w, h] = [i.placement.width, i.placement.height];
            if let Ok(picture) = Image::from_premultiplied_rgba(w, h, i.data.clone()) {
                if self.colors.len() >= MAX_COLORS {
                    self.colors.clear();
                }
                let glyph = ColorGlyph { image: picture, left: i.placement.left, top: i.placement.top };
                self.colors.insert(key, glyph.clone());
                return Lookup::Color(glyph);
            }
        }
        let usable = image.as_ref().filter(|i| {
            let [w, h] = [i.placement.width, i.placement.height];
            w > 0 && h > 0 && i.content == SwashContent::Mask && i.data.len() >= (w * h) as usize && w.max(h) + 2 < SIDE
        });
        let Some(image) = usable else {
            if self.blanks.len() >= MAX_BLANKS {
                self.blanks.clear();
            }
            self.blanks.insert(key);
            return Lookup::Blank;
        };
        let (left, top) = (image.placement.left, image.placement.top);
        match self.pages.insert(device, queue, key, [image.placement.width, image.placement.height], &image.data, [left, top]) {
            Some(place) => Lookup::Found(Entry { place, left, top }),
            None => Lookup::Full,
        }
    }
}
