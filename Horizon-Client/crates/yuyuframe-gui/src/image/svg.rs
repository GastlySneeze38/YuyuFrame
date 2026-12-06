//! Les icônes SVG (resvg, sans texte ni images dans les SVG) : gardées en arbre, rendues à la taille
//! du dessin en pixels.

use resvg::{tiny_skia, usvg};

use super::{average, Image, ImageError, Source};
use crate::paint::Color;

impl Image {
    /// Une icône SVG, rendue à la taille où elle est dessinée (nette à toute échelle).
    pub fn svg(bytes: &[u8]) -> Result<Image, ImageError> {
        let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).map_err(|e| ImageError::Decode(e.to_string()))?;
        let size = tree.size();
        let natural = [size.width().ceil().max(1.0) as u32, size.height().ceil().max(1.0) as u32];
        // La couleur moyenne, pour le repli : l'icône rendue en petit.
        let average = render(&tree, [16, 16]).map_or(Color::TRANSPARENT, |px| average(&px));
        Ok(Image::make(natural, average, Source::Svg(Box::new(tree))))
    }
}

/// Le SVG rendu à `size` pixels, étiré pour la remplir (RGBA prémultiplié).
pub(super) fn render(tree: &usvg::Tree, size: [u32; 2]) -> Option<Vec<u8>> {
    let mut pixmap = tiny_skia::Pixmap::new(size[0], size[1])?;
    let natural = tree.size();
    let transform = tiny_skia::Transform::from_scale(size[0] as f32 / natural.width(), size[1] as f32 / natural.height());
    resvg::render(tree, transform, &mut pixmap.as_mut());
    Some(pixmap.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><circle cx="12" cy="12" r="10" fill="#8B5CF6"/></svg>"##;

    #[test]
    fn un_svg_se_rend_a_toute_taille() {
        let image = Image::decode(ICON.as_bytes()).expect("svg");
        assert!(image.is_vector());
        assert_eq!(image.size(), [24, 24]);
        assert_eq!(image.raster_size([48.4, 12.0], false), [48, 12]);
        let px = image.pixels([48, 48]).unwrap();
        assert_eq!(px.len(), 48 * 48 * 4);
        let center = (24 * 48 + 24) * 4;
        assert_eq!(px[center + 3], 255, "plein au centre");
        assert_eq!(px[3], 0, "transparent dans le coin");
        let avg = image.average();
        assert!(avg.b > avg.g && avg.a > 0.5 && avg.a < 0.9, "{avg:?}");
    }
}
