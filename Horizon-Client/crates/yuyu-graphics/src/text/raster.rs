//! Le rendu des lettres par `swash`, à la taille réelle en pixels de la cible (celle de la clé).
//! Seul le moteur GPU s'en sert, pour son atlas.
//!
//! Rendre une lettre de Geist coûte une trentaine de microsecondes, presque tout dans ses
//! instructions de hinting (mesuré : garder le même scaler pour toute une taille n'y change rien) :
//! la première image d'un écran en demande des centaines. [`rasterize_many`] les rend donc sur
//! plusieurs fils, avec **le code de rendu de cosmic-text** recopié ([`render`]), pour que l'image
//! d'une lettre soit la même octet pour octet, quel que soit le chemin.

use std::collections::HashMap;
use std::sync::Arc;

use cosmic_text::{CacheKey, CacheKeyFlags, Font, SwashImage};
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::{Angle, Format, Transform, Vector};

use super::fonts::{fonts, Fonts};

/// En dessous, un seul fil : lancer des fils coûterait plus que ce qu'il y a à rendre.
const PARALLEL_FROM: usize = 24;

/// Une lettre rendue par `swash` à sa taille en pixels (celle de sa clé).
#[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
pub(crate) fn rasterize(key: CacheKey) -> Option<SwashImage> {
    let mut fonts = fonts();
    let Fonts { system, swash, .. } = &mut *fonts;
    swash.get_image_uncached(system, key)
}

/// Les lettres `keys` rendues, dans le même ordre, sur plusieurs fils quand il y en a beaucoup.
/// Le verrou des polices n'est tenu que le temps de retrouver les polices.
#[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
pub(crate) fn rasterize_many(keys: &[CacheKey]) -> Vec<Option<SwashImage>> {
    if keys.len() < PARALLEL_FROM {
        return keys.iter().map(|k| rasterize(*k)).collect();
    }
    let mut found = HashMap::new();
    {
        let mut fonts = fonts();
        for key in keys {
            found.entry((key.font_id, key.font_weight)).or_insert_with(|| fonts.system.get_font(key.font_id, key.font_weight));
        }
    }
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8).min(keys.len() / (PARALLEL_FROM / 2));
    let chunk = keys.len().div_ceil(threads);
    let font_of = |key: &CacheKey| found.get(&(key.font_id, key.font_weight)).cloned().flatten();
    std::thread::scope(|scope| {
        let handles: Vec<_> = keys
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    let mut context = ScaleContext::new();
                    part.iter().map(|key| font_of(key).and_then(|font| render(&font, &mut context, *key))).collect::<Vec<_>>()
                })
            })
            .collect();
        // Un fil qui panique ne fait perdre que ses lettres : elles seront rendues une à une.
        handles.into_iter().zip(keys.chunks(chunk)).flat_map(|(h, part)| h.join().unwrap_or_else(|_| part.iter().map(|k| rasterize(*k)).collect())).collect()
    })
}

/// Le rendu d'une lettre par `swash`, recopié de `swash_image` de cosmic-text 0.19
/// (`src/swash.rs`, MIT / Apache-2.0) : mêmes réglages, donc la même image que
/// `SwashCache::get_image_uncached`. À relire quand cosmic-text change de version.
fn render(font: &Arc<Font>, context: &mut ScaleContext, key: CacheKey) -> Option<SwashImage> {
    let weight_axis = font.as_swash().variations().find_by_tag(swash::Tag::from_be_bytes(*b"wght"));
    let mut scaler = context.builder(font.as_swash()).size(f32::from_bits(key.font_size_bits)).hint(!key.flags.contains(CacheKeyFlags::DISABLE_HINTING));
    if let Some(axis) = weight_axis {
        scaler = scaler.normalized_coords(
            font.as_swash()
                .variations()
                .normalized_coords([(swash::Tag::from_be_bytes(*b"wght"), f32::from(key.font_weight.0).clamp(axis.min_value(), axis.max_value()))]),
        );
    }
    let mut scaler = scaler.build();
    let offset = if key.flags.contains(CacheKeyFlags::PIXEL_FONT) {
        Vector::new(key.x_bin.as_float().round(), key.y_bin.as_float().round())
    } else {
        Vector::new(key.x_bin.as_float(), key.y_bin.as_float())
    };
    Render::new(&[Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline])
        .format(Format::Alpha)
        .offset(offset)
        .transform(key.flags.contains(CacheKeyFlags::FAKE_ITALIC).then(|| Transform::skew(Angle::from_degrees(14.0), Angle::from_degrees(0.0))))
        .render(&mut scaler, key.glyph_id)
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

    #[test]
    fn plusieurs_fils_rendent_les_memes_lettres() {
        let text = "Portez ce vieux whisky au juge blond qui fume — ÀÉÈÇ 0123456789 Zażółć gęślą jaźń Съешь же ещё";
        let mut keys = Vec::new();
        for (size, face) in [(7.0, Face::Body), (8.5, Face::Strong), (10.0, Face::Display)] {
            let laid = layout(text, &TextStyle::new(size, face), None);
            for (i, g) in laid.glyphs.iter().enumerate() {
                // Des positions qui tombent dans toutes les cases de sous-pixel.
                keys.push(g.glyph.physical((i as f32 * 0.37, g.baseline * 2.0), 2.0).cache_key);
            }
        }
        assert!(keys.len() >= PARALLEL_FROM);
        let many = rasterize_many(&keys);
        assert_eq!(many.len(), keys.len());
        for (key, image) in keys.iter().zip(&many) {
            let one = rasterize(*key);
            let shape = |i: &SwashImage| (i.data.clone(), [i.placement.left, i.placement.top], [i.placement.width, i.placement.height], i.content);
            assert_eq!(one.as_ref().map(shape), image.as_ref().map(shape), "{key:?}");
        }
    }

    #[test]
    #[ignore = "mesure"]
    fn mesure_du_rendu_des_lettres() {
        let text = "Portez ce vieux whisky au juge blond qui fume ÀÉÈÇ 0123456789 Zażółć gęślą jaźń Съешь же ещё";
        let mut keys = Vec::new();
        for (size, face) in [(7.0, Face::Body), (8.0, Face::Strong), (10.0, Face::Display), (16.0, Face::Body)] {
            let laid = layout(text, &TextStyle::new(size, face), None);
            keys.extend(laid.glyphs.iter().map(|g| g.glyph.physical((0.0, g.baseline * 2.0), 2.0).cache_key));
        }
        let started = std::time::Instant::now();
        let one: usize = keys.iter().filter(|k| rasterize(**k).is_some()).count();
        let serial = started.elapsed().as_secs_f64() * 1000.0;
        let started = std::time::Instant::now();
        let many = rasterize_many(&keys).iter().filter(|i| i.is_some()).count();
        let parallel = started.elapsed().as_secs_f64() * 1000.0;
        eprintln!("{one} lettres : {serial:.2} ms sur un fil, {many} en {parallel:.2} ms sur plusieurs");
    }

    /// Les émojis du système sortent en couleur, alpha **déjà prémultiplié** (mesuré sur Segoe UI
    /// Emoji : un bord jaune à alpha 196 vaut 196, 135, 35) : l'atlas les range tels quels
    /// (`Image::from_premultiplied_rgba`), sans les prémultiplier une seconde fois.
    #[test]
    fn un_emoji_sort_en_couleur_premultipliee() {
        let laid = layout("😀", &TextStyle::new(32.0, Face::Body), None);
        let Some(g) = laid.glyphs.first().filter(|g| g.glyph.glyph_id != 0) else {
            return; // pas de police d'émojis sur cette machine
        };
        let image = rasterize(g.glyph.physical((0.0, g.baseline), 1.0).cache_key).expect("émoji rendu");
        assert_eq!(image.content, cosmic_text::SwashContent::Color);
        let px = image.data.as_chunks::<4>().0;
        assert!(px.iter().all(|p| p[..3].iter().all(|c| *c <= p[3])), "aucune composante au-dessus de son alpha");
        assert!(px.iter().any(|p| p[0] != p[2]), "de la couleur");
    }
}
