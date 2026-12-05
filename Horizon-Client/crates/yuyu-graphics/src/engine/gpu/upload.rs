//! Un seul tampon pour toute l'image : les globales en tête, puis les instances de chaque sorte, à
//! la suite, rangées par numéro d'ordre. Il part au GPU en **un seul envoi** par image.
//!
//! Chaque sorte voit sa part par une fenêtre de taille fixe (sa capacité) posée à un décalage qui
//! change d'une image à l'autre (décalage dynamique du groupe) : les parts sont collées les unes aux
//! autres, sans trou, et rien n'est à refaire tant que les capacités suffisent. Capacités et tampon
//! ne font que grandir (par deux) : aucune allocation par image en régime normal.

use super::batch::Kind;
use super::wgpu;

/// La taille des globales (`Globals` de `common.wgsl`).
const GLOBALS: u64 = 16;
/// Instances prévues au départ, par sorte.
const START: u64 = 64;

fn align_up(v: u64, align: u64) -> u64 {
    v.div_ceil(align) * align
}

pub struct Upload {
    buffer: wgpu::Buffer,
    /// L'alignement des décalages (le plus grand des deux exigés par le GPU).
    align: u64,
    /// La fenêtre de chaque sorte, en octets.
    capacity: [u64; 4],
    /// Les octets de l'image, gardés d'une image à l'autre.
    bytes: Vec<u8>,
    /// Change quand le tampon est refait : les groupes qui le lient sont à refaire.
    pub generation: u64,
}

impl Upload {
    pub fn new(device: &wgpu::Device, strides: [u64; 4]) -> Self {
        let limits = device.limits();
        let align = u64::from(limits.min_storage_buffer_offset_alignment.max(limits.min_uniform_buffer_offset_alignment)).max(16);
        let capacity = strides.map(|s| align_up(START * s, align));
        Self { buffer: buffer(device, total(align, capacity)), align, capacity, bytes: Vec::new(), generation: 0 }
    }

    /// Agrandit les fenêtres pour `need` octets par sorte. Rend vrai si le tampon a été refait.
    pub fn reserve(&mut self, device: &wgpu::Device, need: [u64; 4]) -> bool {
        let mut grown = false;
        for (capacity, need) in self.capacity.iter_mut().zip(need) {
            while *capacity < need {
                *capacity = align_up(*capacity * 2, self.align);
                grown = true;
            }
        }
        if grown {
            self.buffer = buffer(device, total(self.align, self.capacity));
            self.generation += 1;
        }
        grown
    }

    /// Les globales, pour la liaison 0 de chaque groupe.
    pub fn globals(&self) -> wgpu::BufferBinding<'_> {
        wgpu::BufferBinding { buffer: &self.buffer, offset: 0, size: wgpu::BufferSize::new(GLOBALS) }
    }

    /// La fenêtre d'une sorte, pour la liaison 1 de son groupe (décalée à chaque image).
    pub fn window(&self, kind: Kind) -> wgpu::BufferBinding<'_> {
        wgpu::BufferBinding { buffer: &self.buffer, offset: 0, size: wgpu::BufferSize::new(self.capacity[kind.index()]) }
    }

    /// Écrit l'image et l'envoie d'un coup. `sections[k]` : les `f32` des instances de la sorte
    /// `k` dans l'ordre de la scène, l'ordre où les écrire (`perm`), et leur nombre de `f32` par
    /// instance. Rend le décalage de chaque sorte.
    pub fn write(&mut self, queue: &wgpu::Queue, globals: [f32; 4], sections: [(&[f32], &[u32], usize); 4]) -> [u32; 4] {
        let bytes = &mut self.bytes;
        bytes.clear();
        bytes.extend_from_slice(bytemuck::cast_slice(&globals));
        let mut offsets = [0u32; 4];
        for (k, (staging, perm, floats)) in sections.into_iter().enumerate() {
            bytes.resize(align_up(bytes.len() as u64, self.align) as usize, 0);
            offsets[k] = bytes.len() as u32;
            // Déjà dans l'ordre (le cas courant) : la sorte entière d'un coup.
            if perm.iter().enumerate().all(|(at, &i)| at == i as usize) {
                bytes.extend_from_slice(bytemuck::cast_slice(&staging[..perm.len() * floats]));
                continue;
            }
            for &i in perm {
                let at = i as usize * floats;
                bytes.extend_from_slice(bytemuck::cast_slice(&staging[at..at + floats]));
            }
        }
        queue.write_buffer(&self.buffer, 0, bytes);
        offsets
    }
}

/// La taille du tampon : de quoi poser chaque fenêtre à n'importe quel décalage qu'elle peut avoir
/// (les parts précédentes au plus pleines).
fn total(align: u64, capacity: [u64; 4]) -> u64 {
    align_up(GLOBALS, align) + capacity.iter().map(|c| align_up(*c, align)).sum::<u64>()
}

fn buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("yuyu-graphics instances"),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_fenetre_tient_dans_le_tampon() {
        // Les parts collées au plus serré, chaque fenêtre de sa pleine capacité depuis son décalage.
        let align = 256;
        let capacity = [512, 1024, 256, 2048];
        let used = [512u64, 1000, 256, 2048];
        let mut offset = align_up(GLOBALS, align);
        for k in 0..4 {
            assert!(offset + capacity[k] <= total(align, capacity));
            offset = align_up(offset + used[k], align);
        }
    }
}
