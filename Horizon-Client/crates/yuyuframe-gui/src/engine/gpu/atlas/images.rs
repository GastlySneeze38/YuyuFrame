//! L'atlas des images : des pages RGBA (sRGB, alpha prémultiplié) dans l'atlas en pages commun
//! (`pages.rs`), où chaque image est envoyée une fois, par sa seule zone, et gardée tant qu'elle
//! sert.
//!
//! Une image est rangée sous son numéro et la taille où elle est rendue (un SVG dessiné à deux
//! tailles occupe deux places). Pages juste assez grandes pour la plus grande image
//! ([`crate::image::MAX_SIDE`]), 4 au plus (~17 Mo, autant que l'ancien atlas de 2048²). Quand la
//! place manque, ce qui ne sert pas dans l'image en cours sort d'abord ; si tout sert, une page
//! s'ajoute ; au-delà, ce qui ne tient pas est dessiné de sa couleur moyenne pour cette image.

use super::pages::{Pages, Place, Policy, PADDING};
use crate::engine::gpu::wgpu;
use crate::image::{Image, MAX_SIDE};

const SIDE: u32 = MAX_SIDE + 2 * PADDING;
const MAX_PAGES: u32 = 4;

pub enum Lookup {
    Found(Place),
    /// L'image n'a pas de pixels (taille nulle) : rien à dessiner.
    Empty,
    /// Plus de place, même en sortant ce qui ne sert pas dans cette image.
    Full,
}

pub struct ImageAtlas {
    pages: Pages<(u64, u32, u32), ()>,
}

impl ImageAtlas {
    pub fn new(device: &wgpu::Device) -> Self {
        Self { pages: Pages::new(device, "yuyuframe-gui images", wgpu::TextureFormat::Rgba8Unorm, 4, SIDE, MAX_PAGES, Policy::EvictFirst) }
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

    pub fn evictions(&self) -> u64 {
        self.pages.evictions
    }

    /// Une nouvelle image commence : ce qui sera demandé désormais « sert ».
    pub fn begin_frame(&mut self) {
        self.pages.begin_frame();
    }

    /// La place de `image` rendue à `size` pixels, envoyée au GPU si elle n'y est pas encore.
    pub fn get(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, image: &Image, size: [u32; 2]) -> Lookup {
        let key = (image.id(), size[0], size[1]);
        if let Some((place, ())) = self.pages.get(&key) {
            return Lookup::Found(place);
        }
        if size[0] == 0 || size[1] == 0 || size[0].max(size[1]) > MAX_SIDE {
            return Lookup::Empty;
        }
        let Some(pixels) = image.pixels(size) else { return Lookup::Empty };
        if pixels.len() < (size[0] * size[1] * 4) as usize {
            return Lookup::Empty;
        }
        match self.pages.insert(device, queue, key, size, &pixels, ()) {
            Some(place) => Lookup::Found(place),
            None => Lookup::Full,
        }
    }
}
