//! L'atlas des lettres : une texture d'une composante (la couverture), où chaque lettre est rendue
//! une fois à sa taille en pixels puis envoyée au GPU par sa seule zone (`write_texture`).
//!
//! Rangement par étagères (`etagere`, comme glyphon). Plein, il double de taille jusqu'à
//! [`MAX_SIZE`], puis il est vidé : les lettres de l'image en cours sont rendues de nouveau (la
//! scène est reprise par le moteur). Une lettre que la police ne donne pas en masque (emoji en
//! couleur) n'y entre pas : elle n'est pas dessinée.

use std::collections::HashMap;

use cosmic_text::{CacheKey, SwashContent};
use etagere::{size2, BucketedAtlasAllocator};

use super::wgpu;

const START_SIZE: u32 = 1024;
const MAX_SIZE: u32 = 4096;
/// Un texel vide autour de chaque lettre : rien ne déborde d'une lettre sur sa voisine.
const PADDING: i32 = 1;

/// Une lettre dans l'atlas.
#[derive(Clone, Copy, Debug)]
pub(super) struct Entry {
    pub origin: [u32; 2],
    pub size: [u32; 2],
    /// Décalage du coin haut-gauche de l'image par rapport au point de la lettre (`swash`).
    pub left: i32,
    pub top: i32,
}

pub(super) enum Lookup {
    /// Rangée (ou rien à dessiner : une espace).
    Found(Option<Entry>),
    /// Plus de place : vider ou agrandir, puis reprendre la scène.
    Full,
}

pub(super) struct Atlas {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: u32,
    allocator: BucketedAtlasAllocator,
    entries: HashMap<CacheKey, Option<Entry>>,
}

impl Atlas {
    pub fn new(device: &wgpu::Device) -> Self {
        let (texture, view) = texture(device, START_SIZE);
        Self { texture, view, size: START_SIZE, allocator: allocator(START_SIZE), entries: HashMap::new() }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    /// La place de la lettre `key`, rendue et envoyée si elle n'y est pas encore.
    pub fn get(&mut self, queue: &wgpu::Queue, key: CacheKey) -> Lookup {
        if let Some(entry) = self.entries.get(&key) {
            return Lookup::Found(*entry);
        }
        let Some(image) = crate::text::rasterize(key) else {
            self.entries.insert(key, None);
            return Lookup::Found(None);
        };
        let [w, h] = [image.placement.width, image.placement.height];
        if w == 0 || h == 0 || image.content != SwashContent::Mask || image.data.len() < (w * h) as usize {
            self.entries.insert(key, None);
            return Lookup::Found(None);
        }
        if w + 2 * PADDING as u32 > self.size || h + 2 * PADDING as u32 > self.size {
            // Une lettre plus grande que l'atlas : on ne la dessine pas plutôt que de tout vider.
            self.entries.insert(key, None);
            return Lookup::Found(None);
        }
        let Some(allocation) = self.allocator.allocate(size2(w as i32 + 2 * PADDING, h as i32 + 2 * PADDING)) else {
            return Lookup::Full;
        };
        let origin = [(allocation.rectangle.min.x + PADDING) as u32, (allocation.rectangle.min.y + PADDING) as u32];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: origin[0], y: origin[1], z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &image.data[..(w * h) as usize],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let entry = Entry { origin, size: [w, h], left: image.placement.left, top: image.placement.top };
        self.entries.insert(key, Some(entry));
        Lookup::Found(Some(entry))
    }

    /// Fait de la place : double la texture tant qu'elle n'a pas sa taille maximale, sinon la vide.
    /// Rend vrai si la texture a été refaite (le groupe qui la lie est à refaire).
    pub fn grow_or_clear(&mut self, device: &wgpu::Device) -> bool {
        self.entries.clear();
        if self.size < MAX_SIZE {
            self.size *= 2;
            let (texture, view) = texture(device, self.size);
            self.texture = texture;
            self.view = view;
            self.allocator = allocator(self.size);
            true
        } else {
            self.allocator.clear();
            false
        }
    }
}

fn allocator(size: u32) -> BucketedAtlasAllocator {
    BucketedAtlasAllocator::new(size2(size as i32, size as i32))
}

fn texture(device: &wgpu::Device, size: u32) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("yuyu-graphics lettres"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    (texture, view)
}
