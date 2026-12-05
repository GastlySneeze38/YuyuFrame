//! Les lettres : un rectangle par lettre qui lit sa couverture dans sa page de l'atlas des lettres
//! (`glyph.wgsl`). Au repos le rectangle est en pixels entiers, à la taille de la lettre rendue, et
//! chaque pixel lit un texel exact ; dans un calque qui zoome, il est agrandi et la lettre est lue
//! filtrée.

use super::{rgba, ClipData};
use crate::engine::gpu::atlas::pages::Place;
use crate::paint::Color;

pub const SHADER: &str = include_str!("glyph.wgsl");

/// Les `f32` d'une lettre, alignés comme `Glyph` dans `glyph.wgsl` (96 octets).
pub const FLOATS: usize = 24;

/// Une lettre : sa place dans la cible (`at`, `size`, pixels), sa place dans l'atlas.
pub fn encode(at: [f32; 2], size: [f32; 2], place: Place, color: Color, clip: &ClipData, out: &mut Vec<f32>) {
    let [w, h] = place.size.map(|v| v as f32);
    out.extend_from_slice(&[at[0], at[1], size[0], size[1], place.origin[0] as f32, place.origin[1] as f32, w, h]);
    out.extend_from_slice(&[place.layer as f32, 0.0, 0.0, 0.0]);
    out.extend_from_slice(&rgba(color));
    out.extend_from_slice(clip);
}
