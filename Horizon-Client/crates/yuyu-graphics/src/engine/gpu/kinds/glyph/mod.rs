//! Les lettres : un rectangle par lettre, en pixels entiers de la cible, qui lit sa couverture dans
//! l'atlas des lettres (`glyph.wgsl`).

use super::{rgba, ClipData};
use crate::paint::Color;

pub const SHADER: &str = include_str!("glyph.wgsl");

/// Les `f32` d'une lettre, alignés comme `Glyph` dans `glyph.wgsl` (80 octets).
pub const FLOATS: usize = 20;

/// Une lettre : sa place dans la cible (`at`, `size`, pixels), son coin dans l'atlas (texels).
pub fn encode(at: [f32; 2], size: [u32; 2], origin: [u32; 2], color: Color, clip: &ClipData, out: &mut Vec<f32>) {
    out.extend_from_slice(&[at[0], at[1], size[0] as f32, size[1] as f32, origin[0] as f32, origin[1] as f32, 0.0, 0.0]);
    out.extend_from_slice(&rgba(color));
    out.extend_from_slice(clip);
}
