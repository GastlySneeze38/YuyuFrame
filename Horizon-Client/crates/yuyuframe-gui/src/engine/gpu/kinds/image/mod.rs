//! Les images : un rectangle arrondi qui lit sa zone de l'atlas des images (sa page), filtrée ou au
//! plus proche (pixel art), entière ou en neuf morceaux, teintée (`image.wgsl`).

use super::{rgba, ClipData};
use crate::engine::gpu::atlas::pages::Place;
use crate::scene::ImageQuad;

pub const SHADER: &str = include_str!("image.wgsl");

/// Les `f32` d'une image, alignés comme `Img` dans `image.wgsl` (144 octets).
pub const FLOATS: usize = 36;

/// Une image, rangée dans l'atlas à `place`.
pub fn encode(image: &ImageQuad, place: Place, clip: &ClipData, out: &mut Vec<f32>) {
    let start = out.len();
    let r = image.rect;
    out.extend_from_slice(&[r.x, r.y, r.w, r.h]);
    // La zone lue : toute la place de l'image, ou la partie demandée (bornée à l'image), en texels
    // de la place (qui peut ne pas être à la taille naturelle).
    let native = image.image.size().map(|v| v.max(1) as f32);
    let ratio = [place.size[0] as f32 / native[0], place.size[1] as f32 / native[1]];
    let [ox, oy] = place.origin.map(|v| v as f32);
    let uv = match image.source {
        Some(s) => {
            let x0 = s.x.clamp(0.0, native[0]);
            let y0 = s.y.clamp(0.0, native[1]);
            let x1 = (s.x + s.w).clamp(x0, native[0]);
            let y1 = (s.y + s.h).clamp(y0, native[1]);
            [ox + x0 * ratio[0], oy + y0 * ratio[1], (x1 - x0) * ratio[0], (y1 - y0) * ratio[1]]
        }
        None => [ox, oy, place.size[0] as f32, place.size[1] as f32],
    };
    out.extend_from_slice(&uv);
    out.extend_from_slice(&rgba(image.tint));
    out.extend_from_slice(&image.clamped_radii());
    let flag = |b: bool| if b { 1.0 } else { 0.0 };
    out.extend_from_slice(&[place.layer as f32, flag(image.pixelated), flag(image.slice.is_some()), 0.0]);
    match image.slice {
        Some(slice) => {
            // Les bords de l'image, en texels de la zone rangée (qui peut ne pas être à la taille
            // naturelle).
            let native = image.image.size();
            let sx = place.size[0] as f32 / native[0].max(1) as f32;
            let sy = place.size[1] as f32 / native[1].max(1) as f32;
            let [l, t, rr, b] = slice.insets;
            out.extend_from_slice(&[l * sx, t * sy, rr * sx, b * sy]);
            // Des bords dessinés plus larges que le rectangle sont réduits ensemble.
            let [bl, bt, br, bb] = slice.border;
            let fx = if bl + br > r.w { r.w / (bl + br) } else { 1.0 };
            let fy = if bt + bb > r.h { r.h / (bt + bb) } else { 1.0 };
            out.extend_from_slice(&[bl * fx, bt * fy, br * fx, bb * fy]);
        }
        None => out.extend_from_slice(&[0.0; 8]),
    }
    out.extend_from_slice(clip);
    debug_assert_eq!(out.len() - start, FLOATS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::gpu::kinds::NO_CLIP;
    use crate::geometry::Rect;
    use crate::image::Image;

    #[test]
    fn une_image_tient_dans_son_instance() {
        let image = Image::from_rgba(2, 2, vec![255; 16]).unwrap();
        let mut out = Vec::new();
        let place = Place { layer: 2, origin: [3, 4], size: [2, 2] };
        encode(&ImageQuad::new(Rect::new(0.0, 0.0, 8.0, 8.0), &image).radius(2.0), place, &NO_CLIP, &mut out);
        assert_eq!(out.len(), FLOATS);
        assert_eq!(&out[4..8], &[3.0, 4.0, 2.0, 2.0]);
        assert_eq!(out[16], 2.0, "page");
    }

    #[test]
    fn des_bords_trop_larges_sont_reduits() {
        let image = Image::from_rgba(16, 16, vec![255; 16 * 16 * 4]).unwrap();
        let mut out = Vec::new();
        let place = Place { layer: 0, origin: [0, 0], size: [16, 16] };
        encode(&ImageQuad::new(Rect::new(0.0, 0.0, 10.0, 40.0), &image).nine_slice([4.0; 4], [8.0; 4]), place, &NO_CLIP, &mut out);
        assert_eq!(&out[20..24], &[4.0; 4]);
        assert_eq!(&out[24..28], &[5.0, 8.0, 5.0, 8.0]);
    }
}
