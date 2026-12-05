//! Le quad : rectangle à quatre rayons, contour, ombre, dégradé jusqu'à 8 arrêts (`quad.wgsl`).

use super::{rgba, ClipData};
use crate::paint::{Fill, MAX_STOPS};
use crate::scene::Quad;

pub const SHADER: &str = include_str!("quad.wgsl");

/// Les `f32` d'une instance de quad, alignés comme `Quad` dans `quad.wgsl` (288 octets).
pub const FLOATS: usize = 72;

/// Les `f32` d'un quad, dans l'ordre de `Quad` dans `quad.wgsl`.
pub fn encode(quad: &Quad, clip: &ClipData, out: &mut Vec<f32>) {
    let start = out.len();
    let r = quad.rect;
    out.extend_from_slice(&[r.x, r.y, r.w, r.h]);
    out.extend_from_slice(&quad.clamped_radii());
    let border = quad.border.filter(|b| b.width > 0.0);
    out.extend_from_slice(&border.map_or([0.0; 4], |b| rgba(b.color)));
    let shadow = quad.shadow.filter(|s| s.color.a > 0.0);
    out.extend_from_slice(&shadow.map_or([0.0; 4], |s| rgba(s.color)));
    let stops = quad.fill.stops();
    out.extend_from_slice(&[
        border.map_or(0.0, |b| b.width),
        shadow.map_or(0.0, |s| s.blur),
        shadow.map_or(0.0, |s| s.spread),
        stops.len() as f32,
    ]);
    let (radial, angle) = match &quad.fill {
        Fill::Radial { .. } => (1.0, 0.0),
        Fill::Linear { angle, .. } => (0.0, *angle),
        Fill::Solid(_) => (0.0, 0.0),
    };
    let offset = shadow.map_or([0.0; 2], |s| s.offset);
    out.extend_from_slice(&[offset[0], offset[1], radial, angle]);
    let mut offsets = [0.0f32; MAX_STOPS];
    let mut colors = [[0.0f32; 4]; MAX_STOPS];
    for (k, (o, c)) in stops.iter().enumerate() {
        offsets[k] = *o;
        colors[k] = rgba(*c);
    }
    out.extend_from_slice(&offsets);
    for c in colors {
        out.extend_from_slice(&c);
    }
    out.extend_from_slice(clip);
    debug_assert_eq!(out.len() - start, FLOATS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::gpu::kinds::NO_CLIP;
    use crate::geometry::Rect;
    use crate::paint::{Color, Shadow};

    #[test]
    fn un_quad_tient_dans_son_instance() {
        let mut out = Vec::new();
        let fill = Fill::Linear { angle: 1.0, stops: (0..10).map(|i| (i as f32 / 10.0, Color::argb(0xFF000000 | i))).collect() };
        let quad = Quad::new(Rect::new(1.0, 2.0, 3.0, 4.0), fill)
            .radius(1.0)
            .border(1.0, Color::argb(0xFFFFFFFF))
            .shadow(Shadow { offset: [1.0, 2.0], blur: 4.0, spread: 1.0, color: Color::argb(0x80000000) });
        encode(&quad, &NO_CLIP, &mut out);
        assert_eq!(out.len(), FLOATS);
        assert_eq!(&out[0..4], &[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(out[19], MAX_STOPS as f32, "arrêts limités");
        assert_eq!(&out[20..24], &[1.0, 2.0, 0.0, 1.0]);
        assert_eq!(&out[64..72], &NO_CLIP);
    }
}
