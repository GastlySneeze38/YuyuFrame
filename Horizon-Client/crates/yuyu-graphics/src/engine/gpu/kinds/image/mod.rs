//! Les images : un rectangle arrondi qui lit sa zone de l'atlas des images (sa page), filtrée,
//! teintée (`image.wgsl`).

use super::{rgba, ClipData};
use crate::engine::gpu::atlas::pages::Place;
use crate::scene::ImageQuad;

pub const SHADER: &str = include_str!("image.wgsl");

/// Les `f32` d'une image, alignés comme `Img` dans `image.wgsl` (112 octets).
pub const FLOATS: usize = 28;

/// Une image, rangée dans l'atlas à `place`.
pub fn encode(image: &ImageQuad, place: Place, clip: &ClipData, out: &mut Vec<f32>) {
    let start = out.len();
    let r = image.rect;
    out.extend_from_slice(&[r.x, r.y, r.w, r.h]);
    out.extend_from_slice(&[place.origin[0] as f32, place.origin[1] as f32, place.size[0] as f32, place.size[1] as f32]);
    out.extend_from_slice(&rgba(image.tint));
    out.extend_from_slice(&image.clamped_radii());
    out.extend_from_slice(&[place.layer as f32, 0.0, 0.0, 0.0]);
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
}
