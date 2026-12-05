//! Le flou partagé du verre (bibliotheque-graphique.md § Le verre) : **une** chaîne par image,
//! quel que soit le nombre de panneaux.
//!
//! L'image du jeu (le fond que donne la porte) est copiée, puis réduite de moitié `n` fois et
//! ramenée à la moitié de sa taille (dual Kawase, `blur.wgsl`) : `2n` petites passes, la plus
//! grosse sur un quart des pixels. Les panneaux lisent le résultat à la place qu'ils occupent.
//! Les textures sont gardées d'une image à l'autre et refaites seulement quand la taille ou le
//! format de l'image change.
//!
//! Deux économies :
//!
//! - **seulement autour des panneaux** : la copie et chaque passe sont limitées au rectangle qui
//!   couvre les panneaux, agrandi de la portée du flou ([`margin`]) — ce qui est hors de ce
//!   rectangle n'arrive jamais jusqu'à un panneau. Un petit panneau ne fait plus flouter tout
//!   l'écran ;
//! - **départ au quart** pour un flou fort (4 niveaux et plus) : la première passe réduit la copie
//!   au quart d'un coup (`fs_down4`).

use crate::engine::gpu::order::{self, PxRect};
use crate::engine::gpu::wgpu;

/// Niveaux à partir desquels la première passe réduit directement au quart.
const QUARTER_FROM: usize = 4;

/// Ce qu'une chaîne de `levels` niveaux peut faire voyager d'un pixel à l'autre (en pixels de
/// l'image), avec de la marge : chaque réduction lit un texel autour de lui, chaque remontée deux
/// texels du niveau d'en dessous, et le verre lit le résultat filtré. La somme fait moins de
/// `6 × 2^levels + 2`.
pub fn margin(levels: usize) -> u32 {
    (8u32 << levels.min(MAX_LEVELS)) + 8
}

/// Niveaux de réduction au plus : 6 niveaux, c'est déjà un flou de plus de 100 pixels.
pub const MAX_LEVELS: usize = 6;

/// Le nombre de niveaux pour un flou de `pixels` pixels de la cible : chaque niveau double la
/// portée, à partir d'environ 3 pixels pour le premier.
pub fn levels_for(pixels: f32) -> usize {
    if !pixels.is_finite() || pixels <= 1.0 {
        return 1;
    }
    ((pixels / 3.0).log2().ceil().max(0.0) as usize + 1).clamp(1, MAX_LEVELS)
}

struct Level {
    view: wgpu::TextureView,
    size: [u32; 2],
}

struct Chain {
    format: wgpu::TextureFormat,
    size: [u32; 2],
    copy: wgpu::Texture,
    /// `levels[0]` est la copie (taille de l'image), puis chaque niveau en fait la moitié.
    levels: Vec<Level>,
    /// `down[k]` lit le niveau `k` et écrit le niveau `k + 1`.
    down: Vec<wgpu::BindGroup>,
    /// `up[k]` lit le niveau `k + 2` et écrit le niveau `k + 1`.
    up: Vec<wgpu::BindGroup>,
    /// Gardés vivants avec les groupes qui les lient.
    _params: Vec<wgpu::Buffer>,
}

pub struct Blur {
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
    /// Par format : réduction de moitié, remontée, réduction au quart.
    pipelines: Vec<(wgpu::TextureFormat, [wgpu::RenderPipeline; 3])>,
    chain: Option<Chain>,
    /// Change à chaque fois que la chaîne est refaite : le groupe du verre qui lit son résultat
    /// est alors à refaire.
    pub generation: u64,
}

impl Blur {
    pub fn new(device: &wgpu::Device, sampler: wgpu::Sampler) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("yuyu-graphics flou"),
            source: wgpu::ShaderSource::Wgsl(include_str!("blur.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("yuyu-graphics flou"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("yuyu-graphics flou"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        Self { shader, layout, pipeline_layout, sampler, pipelines: Vec::new(), chain: None, generation: 0 }
    }

    /// Le fond flouté de la dernière image (la moitié de sa taille).
    pub fn result(&self) -> Option<&wgpu::TextureView> {
        self.chain.as_ref().and_then(|c| c.levels.get(1)).map(|l| &l.view)
    }

    /// Le fond peut-il être lu ? Même format que la cible (au sRGB près : la copie l'accepte), même
    /// taille ou plus grand, et copiable.
    pub fn accepts(backdrop: &wgpu::Texture, format: wgpu::TextureFormat, size: [u32; 2]) -> bool {
        backdrop.format().remove_srgb_suffix() == format.remove_srgb_suffix()
            && backdrop.usage().contains(wgpu::TextureUsages::COPY_SRC)
            && backdrop.width() >= size[0]
            && backdrop.height() >= size[1]
            && backdrop.sample_count() == 1
            && size[0] >= 4
            && size[1] >= 4
    }

    /// Copie le fond autour des panneaux (`region`, pixels de l'image) et le floute sur `levels`
    /// niveaux. Rend le nombre de passes encodées. `timestamp` : l'horodatage du début de la
    /// première passe.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        backdrop: &wgpu::Texture,
        format: wgpu::TextureFormat,
        size: [u32; 2],
        levels: usize,
        region: PxRect,
        mut timestamp: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) -> usize {
        if self.chain.as_ref().is_none_or(|c| c.format != format || c.size != size) {
            self.chain = Some(self.make_chain(device, format, size));
            self.generation += 1;
        }
        self.pipelines(device, format, None);
        let [down, up, down4] = &self.pipelines.iter().find(|(f, _)| *f == format).expect("pipelines du flou").1;
        let chain = self.chain.as_ref().expect("chaîne du flou");
        if chain.levels.len() < 2 {
            return 0;
        }
        let levels = levels.clamp(1, chain.levels.len() - 1);
        // Le rectangle utile : les panneaux et tout ce que le flou peut amener jusqu'à eux.
        let m = margin(levels);
        let area = order::intersect(
            [region[0].saturating_sub(m), region[1].saturating_sub(m), region[2].saturating_add(m), region[3].saturating_add(m)],
            [0, 0, size[0], size[1]],
        );
        if order::is_empty(area) {
            return 0;
        }
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo { texture: backdrop, mip_level: 0, origin: wgpu::Origin3d { x: area[0], y: area[1], z: 0 }, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyTextureInfo { texture: &chain.copy, mip_level: 0, origin: wgpu::Origin3d { x: area[0], y: area[1], z: 0 }, aspect: wgpu::TextureAspect::All },
            wgpu::Extent3d { width: area[2] - area[0], height: area[3] - area[1], depth_or_array_layers: 1 },
        );
        let mut passes = 0;
        let mut pass = |encoder: &mut wgpu::CommandEncoder, pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup, level: usize, timestamp: Option<wgpu::RenderPassTimestampWrites<'_>>| {
            let target = &chain.levels[level];
            // Le rectangle utile à l'échelle de ce niveau, arrondi vers l'extérieur.
            let shift = |v: u32, up: bool| if up { v.div_ceil(1 << level) } else { v >> level };
            let x0 = shift(area[0], false).min(target.size[0]);
            let y0 = shift(area[1], false).min(target.size[1]);
            let x1 = shift(area[2], true).min(target.size[0]);
            let y1 = shift(area[3], true).min(target.size[1]);
            if x1 <= x0 || y1 <= y0 {
                return;
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("YuyuFrame : flou"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                timestamp_writes: timestamp,
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            pass.draw(0..3, 0..1);
            passes += 1;
        };
        // Les réductions : au quart d'un coup pour un flou fort, sinon de moitié en moitié.
        let first = if levels >= QUARTER_FROM && chain.levels.len() > 2 {
            pass(encoder, down4, &chain.down[0], 2, timestamp.take());
            2
        } else {
            0
        };
        for k in first..levels {
            pass(encoder, down, &chain.down[k], k + 1, timestamp.take());
        }
        for k in (0..levels - 1).rev() {
            pass(encoder, up, &chain.up[k], k + 1, None);
        }
        passes
    }

    /// Prépare les pipelines du flou pour ce format (une fois par format).
    pub fn pipelines(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, cache: Option<&wgpu::PipelineCache>) {
        if self.pipelines.iter().any(|(f, _)| *f == format) {
            return;
        }
        let make = |entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("yuyu-graphics flou"),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState { module: &self.shader, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache,
            })
        };
        let pipelines = [make("fs_down"), make("fs_up"), make("fs_down4")];
        self.pipelines.push((format, pipelines));
    }

    fn make_chain(&self, device: &wgpu::Device, format: wgpu::TextureFormat, size: [u32; 2]) -> Chain {
        let texture = |size: [u32; 2], usage: wgpu::TextureUsages| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("yuyu-graphics flou"),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let copy = texture(size, wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING);
        let mut levels = vec![Level { view: copy.create_view(&Default::default()), size }];
        let mut at = size;
        while levels.len() <= MAX_LEVELS && at[0] >= 4 && at[1] >= 4 {
            at = [at[0] / 2, at[1] / 2];
            let level = texture(at, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
            levels.push(Level { view: level.create_view(&Default::default()), size: at });
        }
        let mut params = Vec::new();
        let mut group = |source: &Level| {
            let values = [0.5 / source.size[0] as f32, 0.5 / source.size[1] as f32, 1.0, 0.0];
            let mut bytes = Vec::with_capacity(16);
            for v in values {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("yuyu-graphics flou"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM,
                mapped_at_creation: true,
            });
            if let Ok(mut view) = buffer.slice(..).get_mapped_range_mut() {
                view.copy_from_slice(&bytes);
            }
            buffer.unmap();
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("yuyu-graphics flou"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&source.view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            params.push(buffer);
            group
        };
        let down: Vec<wgpu::BindGroup> = (0..levels.len() - 1).map(|k| group(&levels[k])).collect();
        let up: Vec<wgpu::BindGroup> = (0..levels.len().saturating_sub(2)).map(|k| group(&levels[k + 2])).collect();
        Chain { format, size, copy, levels, down, up, _params: params }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_niveaux_suivent_le_flou() {
        assert_eq!(levels_for(0.0), 1);
        assert_eq!(levels_for(3.0), 1);
        assert_eq!(levels_for(6.0), 2);
        assert_eq!(levels_for(24.0), 4);
        assert_eq!(levels_for(10_000.0), MAX_LEVELS);
        assert_eq!(levels_for(f32::NAN), 1);
    }
}
