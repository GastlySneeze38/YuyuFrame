//! Le rendu des lettres par `swash`, à la taille réelle en pixels de la cible (celle de la clé).
//! Seul le moteur GPU s'en sert, pour son atlas.

use cosmic_text::{CacheKey, SwashImage};

use super::fonts::{fonts, Fonts};

/// Une lettre rendue par `swash` à sa taille en pixels (celle de sa clé).
#[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
pub(crate) fn rasterize(key: CacheKey) -> Option<SwashImage> {
    let mut fonts = fonts();
    let Fonts { system, swash, .. } = &mut *fonts;
    swash.get_image_uncached(system, key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{layout, Face, TextStyle};

    #[test]
    fn une_lettre_se_rend() {
        let layout = layout("A", &TextStyle::new(16.0, Face::Strong), None);
        let physical = layout.glyphs[0].glyph.physical((0.0, layout.glyphs[0].baseline * 2.0), 2.0);
        let image = rasterize(physical.cache_key).expect("lettre rendue");
        assert!(image.placement.width > 10 && image.placement.height > 10, "{:?}", image.placement);
    }
}
