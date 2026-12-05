//! Les images : un rectangle arrondi qui lit sa zone de l'atlas des images, filtrée, teintée
//! (`image.wgsl`).

use super::{rgba, ClipData};
use crate::scene::ImageQuad;

pub const SHADER: &str = include_str!("image.wgsl");

/// Les `f32` d'une image, alignés comme `Img` dans `image.wgsl` (96 octets).
pub const FLOATS: usize = 24;

/// Une image, rangée dans l'atlas en `origin` sur `size` texels.
pub fn encode(image: &ImageQuad, origin: [u32; 2], size: [u32; 2], clip: &ClipData, out: &mut Vec<f32>) {
    let start = out.len();
    let r = image.rect;
    out.extend_from_slice(&[r.x, r.y, r.w, r.h]);
    out.extend_from_slice(&[origin[0] as f32, origin[1] as f32, size[0] as f32, size[1] as f32]);
    out.extend_from_slice(&rgba(image.tint));
    out.extend_from_slice(&image.clamped_radii());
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
        encode(&ImageQuad::new(Rect::new(0.0, 0.0, 8.0, 8.0), &image).radius(2.0), [3, 4], [2, 2], &NO_CLIP, &mut out);
        assert_eq!(out.len(), FLOATS);
        assert_eq!(&out[4..8], &[3.0, 4.0, 2.0, 2.0]);
    }
}
