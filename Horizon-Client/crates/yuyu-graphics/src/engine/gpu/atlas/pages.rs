//! L'atlas en pages, commun aux lettres et aux images : une texture à plusieurs couches (une couche
//! = une page), où chaque élément est envoyé une fois, par sa seule zone, et gardé tant qu'il sert.
//!
//! Quand la place manque :
//!
//! - les éléments **qui n'ont pas servi dans l'image en cours** sortent, les moins récemment
//!   dessinés d'abord (`etagere` recolle les places libérées) ;
//! - ou une page s'ajoute, jusqu'à `max_pages` : la texture est refaite avec une couche de plus et
//!   les pages déjà remplies y sont recopiées par le GPU. Rien de ce qui est déjà placé ne bouge :
//!   la scène n'est jamais reprise.
//!
//! Les lettres ajoutent une page d'abord (une page d'une composante coûte peu, et une lettre sortie
//! serait à rendre de nouveau), les images sortent d'abord (une page RGBA pèse plus lourd).
//! Au-delà, l'appelant fait sans (la lettre n'est pas dessinée, l'image prend sa couleur moyenne).

use std::collections::HashMap;
use std::hash::Hash;

use etagere::{size2, AllocId, Allocation, AtlasAllocator};

use crate::engine::gpu::wgpu;

/// Un texel vide autour de chaque élément : rien ne déborde sur le voisin.
pub const PADDING: u32 = 1;

/// La place d'un élément : sa page, son coin et sa taille en texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub layer: u32,
    pub origin: [u32; 2],
    pub size: [u32; 2],
}

struct Slot<V> {
    id: AllocId,
    place: Place,
    value: V,
    used: u64,
}

/// Comment l'atlas fait de la place.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// Ajouter une page avant de sortir quoi que ce soit.
    GrowFirst,
    /// Sortir ce qui ne sert pas avant d'ajouter une page.
    EvictFirst,
}

pub struct Pages<K, V> {
    label: &'static str,
    format: wgpu::TextureFormat,
    texel_bytes: u32,
    side: u32,
    max_pages: u32,
    policy: Policy,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    layers: Vec<AtlasAllocator>,
    slots: HashMap<K, Slot<V>>,
    frame: u64,
    /// Éléments sortis pour faire de la place, depuis le début.
    pub evictions: u64,
    /// Change quand la texture est refaite : le groupe qui la lie est à refaire.
    pub generation: u64,
}

impl<K: Hash + Eq + Copy, V: Copy> Pages<K, V> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(device: &wgpu::Device, label: &'static str, format: wgpu::TextureFormat, texel_bytes: u32, side: u32, max_pages: u32, policy: Policy) -> Self {
        let (texture, view) = texture(device, label, format, side, 1);
        Self {
            label,
            format,
            texel_bytes,
            side,
            max_pages: max_pages.clamp(1, device.limits().max_texture_array_layers.max(1)),
            policy,
            texture,
            view,
            layers: vec![allocator(side)],
            slots: HashMap::new(),
            frame: 0,
            evictions: 0,
            generation: 0,
        }
    }

    /// La texture, vue comme un tableau de pages.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub fn pages(&self) -> u32 {
        self.layers.len() as u32
    }

    /// Une nouvelle image commence : ce qui sera demandé désormais « sert ».
    pub fn begin_frame(&mut self) {
        self.frame += 1;
    }

    /// L'élément `key` est-il rangé ? (Sans le compter comme servant.)
    pub fn contains(&self, key: &K) -> bool {
        self.slots.contains_key(key)
    }

    /// L'élément `key`, s'il est rangé (il sert alors dans cette image).
    pub fn get(&mut self, key: &K) -> Option<(Place, V)> {
        let slot = self.slots.get_mut(key)?;
        slot.used = self.frame;
        Some((slot.place, slot.value))
    }

    /// Range `pixels` (`size[0] × size[1]` texels, ligne par ligne) sous `key`, avec `value`.
    /// `None` : plus grand qu'une page, ou plus de place même en sortant ce qui ne sert pas.
    #[allow(clippy::too_many_arguments)]
    pub fn insert(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: K, size: [u32; 2], pixels: &[u8], value: V) -> Option<Place> {
        if size[0] == 0 || size[1] == 0 || size[0].max(size[1]) + 2 * PADDING > self.side {
            return None;
        }
        let row = size[0] * self.texel_bytes;
        if pixels.len() < (row * size[1]) as usize {
            return None;
        }
        let want = size2((size[0] + 2 * PADDING) as i32, (size[1] + 2 * PADDING) as i32);
        let (layer, allocation) = loop {
            if let Some(found) = self.allocate(want) {
                break found;
            }
            let made_room = match self.policy {
                Policy::GrowFirst => self.grow(device, queue) || self.evict_oldest(),
                Policy::EvictFirst => self.evict_oldest() || self.grow(device, queue),
            };
            if !made_room {
                return None;
            }
        };
        let origin = [allocation.rectangle.min.x as u32 + PADDING, allocation.rectangle.min.y as u32 + PADDING];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: origin[0], y: origin[1], z: layer },
                aspect: wgpu::TextureAspect::All,
            },
            &pixels[..(row * size[1]) as usize],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(size[1]) },
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
        let place = Place { layer, origin, size };
        self.slots.insert(key, Slot { id: allocation.id, place, value, used: self.frame });
        Some(place)
    }

    fn allocate(&mut self, want: etagere::Size) -> Option<(u32, Allocation)> {
        self.layers.iter_mut().enumerate().find_map(|(layer, allocator)| allocator.allocate(want).map(|a| (layer as u32, a)))
    }

    /// Sort l'élément le moins récemment dessiné parmi ceux qui ne servent pas dans cette image.
    fn evict_oldest(&mut self) -> bool {
        let frame = self.frame;
        let oldest = self.slots.iter().filter(|(_, s)| s.used < frame).min_by_key(|(_, s)| s.used).map(|(k, _)| *k);
        let Some(slot) = oldest.and_then(|key| self.slots.remove(&key)) else { return false };
        self.layers[slot.place.layer as usize].deallocate(slot.id);
        self.evictions += 1;
        true
    }

    /// Ajoute une page. Les pages remplies sont recopiées dans la nouvelle texture par un envoi à
    /// part, soumis tout de suite : ce qui a été écrit dans l'ancienne texture pendant cette image
    /// (par la file, avant tout envoi) y est déjà, et ce qui sera écrit dans la nouvelle passera
    /// après la copie.
    fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        let pages = self.layers.len() as u32;
        if pages >= self.max_pages {
            return false;
        }
        let (texture, view) = texture(device, self.label, self.format, self.side, pages + 1);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(self.label) });
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::Extent3d { width: self.side, height: self.side, depth_or_array_layers: pages },
        );
        queue.submit([encoder.finish()]);
        self.texture = texture;
        self.view = view;
        self.layers.push(allocator(self.side));
        self.generation += 1;
        true
    }
}

fn allocator(side: u32) -> AtlasAllocator {
    AtlasAllocator::new(size2(side as i32, side as i32))
}

fn texture(device: &wgpu::Device, label: &str, format: wgpu::TextureFormat, side: u32, layers: u32) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: layers },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    // Toujours vue en tableau, même d'une seule page (les shaders lisent un `texture_2d_array`).
    let view = texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    (texture, view)
}
