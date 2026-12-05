//! Le verre dépoli : un rectangle arrondi qui lit le flou partagé de l'image (`effects/blur`),
//! un peu saturé, sous un voile, avec le relief du verre du client Java (`glass.wgsl`).

use super::{rgba, ClipData};
use crate::scene::Glass;

pub const SHADER: &str = include_str!("glass.wgsl");

/// Les `f32` d'un panneau de verre, alignés comme `Glass` dans `glass.wgsl` (112 octets).
pub const FLOATS: usize = 28;

/// Portée de la réfraction hors du panneau, en pixels de la cible : le bord lit le fond jusqu'à
/// cette distance au-delà de lui (`GlassRim.BEND_REACH_PX` du client Java). Le flou s'étend
/// d'autant autour des panneaux.
pub const BEND_REACH: f32 = 32.0;

pub fn encode(glass: &Glass, clip: &ClipData, out: &mut Vec<f32>) {
    let start = out.len();
    let r = glass.rect;
    out.extend_from_slice(&[r.x, r.y, r.w, r.h]);
    out.extend_from_slice(&glass.clamped_radii());
    out.extend_from_slice(&rgba(glass.tint));
    let border = glass.border.filter(|b| b.width > 0.0);
    out.extend_from_slice(&border.map_or([0.0; 4], |b| rgba(b.color)));
    let saturation = if glass.saturation.is_finite() { glass.saturation.clamp(0.0, 3.0) } else { 1.0 };
    let opacity = if glass.opacity.is_finite() { glass.opacity.clamp(0.0, 1.0) } else { 1.0 };
    let relief = if glass.relief.is_finite() { glass.relief.clamp(0.0, 1.0) } else { 1.0 };
    out.extend_from_slice(&[border.map_or(0.0, |b| b.width), saturation, opacity, relief]);
    out.extend_from_slice(clip);
    debug_assert_eq!(out.len() - start, FLOATS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::gpu::kinds::NO_CLIP;
    use crate::geometry::Rect;
    use crate::paint::Color;

    #[test]
    fn le_verre_tient_dans_son_instance() {
        let mut out = Vec::new();
        encode(&Glass::new(Rect::new(0.0, 0.0, 8.0, 8.0)).border(1.0, Color::argb(0x40FFFFFF)), &NO_CLIP, &mut out);
        assert_eq!(out.len(), FLOATS);
        assert_eq!(out[16], 1.0);
    }
}
