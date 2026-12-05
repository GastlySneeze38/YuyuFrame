//! L'atlas des images : une texture RGBA (sRGB, alpha prémultiplié) où chaque image est envoyée
//! une fois, par sa seule zone, et gardée tant qu'elle sert.
//!
//! Une image est rangée sous son numéro et la taille où elle est rendue (un SVG dessiné à deux
//! tailles occupe deux places). Quand la place manque, les images **qui n'ont pas servi dans
//! l'image en cours** sortent, les moins récemment dessinées d'abord (`etagere` recolle les places
//! libérées). Si toutes servent, l'atlas double jusqu'à [`MAX_SIZE`] (la scène est reprise : ses
//! places changent) ; au-delà, ce qui ne tient pas est dessiné de sa couleur moyenne pour cette
//! image.

use std::collections::HashMap;

use etagere::{size2, AllocId, AtlasAllocator};

use super::wgpu;
use crate::image::Image;

const START_SIZE: u32 = 1024;
const MAX_SIZE: u32 = 2048;
/// Un texel vide autour de chaque image.
const PADDING: i32 = 1;

/// Une image dans l'atlas : coin et taille, en texels.
#[derive(Clone, Copy, Debug)]
pub(super) struct Entry {
    pub origin: [u32; 2],
    pub size: [u32; 2],
}

pub(super) enum Lookup {
    Found(Entry),
    /// Plus de place, même en sortant ce qui ne sert pas dans cette image.
    Full,
    /// L'image n'a pas de pixels (taille nulle) : rien à dessiner.
    Empty,
}

struct Slot {
    id: AllocId,
    entry: Entry,
    used: u64,
}

pub(super) struct ImageAtlas {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: u32,
    allocator: AtlasAllocator,
    slots: HashMap<(u64, u32, u32), Slot>,
    frame: u64,
    pub evictions: u64,
}

impl ImageAtlas {
    pub fn new(device: &wgpu::Device) -> Self {
        let (texture, view) = texture(device, START_SIZE);
        Self { texture, view, size: START_SIZE, allocator: allocator(START_SIZE), slots: HashMap::new(), frame: 0, evictions: 0 }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    /// Une nouvelle image commence : ce qui sera demandé désormais « sert ».
    pub fn begin_frame(&mut self) {
        self.frame += 1;
    }

    /// La place de `image` rendue à `size` pixels, envoyée au GPU si elle n'y est pas encore.
    pub fn get(&mut self, queue: &wgpu::Queue, image: &Image, size: [u32; 2]) -> Lookup {
        let key = (image.id(), size[0], size[1]);
        if let Some(slot) = self.slots.get_mut(&key) {
            slot.used = self.frame;
            return Lookup::Found(slot.entry);
        }
        // Une image qui ne tiendrait même pas dans l'atlas le plus grand (n'arrive pas : les images
        // sont bornées à `image::MAX_SIDE`).
        if size[0] == 0 || size[1] == 0 || size[0].max(size[1]) as i32 + 2 * PADDING > MAX_SIZE as i32 {
            return Lookup::Empty;
        }
        let want = size2(size[0] as i32 + 2 * PADDING, size[1] as i32 + 2 * PADDING);
        let allocation = loop {
            if let Some(allocation) = self.allocator.allocate(want) {
                break allocation;
            }
            // Sortir la moins récemment dessinée de celles qui ne servent pas dans cette image.
            let oldest = self.slots.iter().filter(|(_, s)| s.used < self.frame).min_by_key(|(_, s)| s.used).map(|(k, _)| *k);
            let Some(oldest) = oldest else { return Lookup::Full };
            if let Some(slot) = self.slots.remove(&oldest) {
                self.allocator.deallocate(slot.id);
                self.evictions += 1;
            }
        };
        let Some(pixels) = image.pixels(size) else {
            self.allocator.deallocate(allocation.id);
            return Lookup::Empty;
        };
        if pixels.len() < (size[0] * size[1] * 4) as usize {
            self.allocator.deallocate(allocation.id);
            return Lookup::Empty;
        }
        let origin = [(allocation.rectangle.min.x + PADDING) as u32, (allocation.rectangle.min.y + PADDING) as u32];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: origin[0], y: origin[1], z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &pixels[..(size[0] * size[1] * 4) as usize],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * 4), rows_per_image: Some(size[1]) },
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
        let entry = Entry { origin, size };
        self.slots.insert(key, Slot { id: allocation.id, entry, used: self.frame });
        Lookup::Found(entry)
    }

    /// Plus de place pour cette image : double l'atlas s'il le peut (vidé : la scène est reprise).
    /// Rend vrai si la texture a été refaite (le groupe qui la lie est à refaire).
    pub fn grow(&mut self, device: &wgpu::Device) -> bool {
        if self.size >= MAX_SIZE {
            return false;
        }
        self.size *= 2;
        let (texture, view) = texture(device, self.size);
        self.texture = texture;
        self.view = view;
        self.allocator = allocator(self.size);
        self.slots.clear();
        true
    }
}

fn allocator(size: u32) -> AtlasAllocator {
    AtlasAllocator::new(size2(size as i32, size as i32))
}

fn texture(device: &wgpu::Device, size: u32) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("yuyu-graphics images"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    (texture, view)
}
