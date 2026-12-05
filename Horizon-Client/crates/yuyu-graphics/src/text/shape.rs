//! La mise en forme : un texte et un style → les lettres placées, ligne par ligne (`cosmic-text`).

use cosmic_text::{Align, Attrs, Buffer, Family, Metrics, Shaping, Wrap};

use super::fonts::{fonts, Fonts};
use super::{PlacedGlyph, TextAlign, TextLayout, TextLine, TextStyle};

/// Met `text` en forme. `max_width` : largeur où revenir à la ligne (et où aligner) ; `None` = une
/// ligne par paragraphe, aussi longue qu'il faut.
pub fn layout(text: &str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
    let size = if style.size.is_finite() && style.size > 0.0 { style.size } else { 1.0 };
    let line_height = size * if style.line_height.is_finite() && style.line_height > 0.0 { style.line_height } else { 1.3 };
    let max_width = max_width.filter(|w| w.is_finite() && *w > 0.0);

    let mut fonts = fonts();
    let (family, weight) = fonts.face(style.face).clone();
    let Fonts { system, .. } = &mut *fonts;
    let attrs = Attrs::new().family(Family::Name(&family)).weight(weight);
    let align = match style.align {
        TextAlign::Left => None,
        TextAlign::Center => Some(Align::Center),
        TextAlign::Right => Some(Align::Right),
    };
    let mut buffer = Buffer::new(system, Metrics::new(size, line_height));
    let mut buffer = buffer.borrow_with(system);
    buffer.set_wrap(if max_width.is_some() { Wrap::WordOrGlyph } else { Wrap::None });
    buffer.set_size(max_width, None);
    buffer.set_text(text, &attrs, Shaping::Advanced, align);

    let mut glyphs = Vec::new();
    let mut lines = Vec::new();
    let (mut width, mut height) = (0.0f32, 0.0f32);
    for run in buffer.layout_runs() {
        let left = run.glyphs.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
        let left = if left.is_finite() { left } else { 0.0 };
        width = width.max(run.line_w);
        height = height.max(run.line_top + run.line_height);
        // `run.text` est le paragraphe entier : la ligne visuelle n'en est qu'une partie, celle
        // de ses lettres (indices d'octets dans le paragraphe).
        let start = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
        let end = run.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
        let text = run.text.get(start..end).unwrap_or_default();
        lines.push(TextLine { text: text.to_string(), x: left, top: run.line_top, width: run.line_w, height: run.line_height });
        glyphs.extend(run.glyphs.iter().map(|glyph| PlacedGlyph { glyph: glyph.clone(), baseline: run.line_y }));
    }
    // Aligné à gauche, la boîte est la largeur du texte ; centré ou à droite, c'est la largeur donnée
    // (les lettres y sont placées).
    let width = match (style.align, max_width) {
        (TextAlign::Left, Some(max)) => width.min(max),
        (_, Some(max)) => max,
        (_, None) => width,
    };
    TextLayout { size: [width, height], glyphs, lines, style: *style }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Face;

    #[test]
    fn une_ligne_a_une_taille() {
        let layout = layout("Bonjour", &TextStyle::new(12.0, Face::Body), None);
        assert_eq!(layout.lines.len(), 1);
        assert!(layout.size[0] > 20.0 && layout.size[0] < 80.0, "{:?}", layout.size);
        assert!((layout.size[1] - 12.0 * 1.3).abs() < 0.01, "{:?}", layout.size);
        assert_eq!(layout.glyphs.len(), 7);
    }

    #[test]
    fn le_texte_revient_a_la_ligne_dans_sa_largeur() {
        let text = "Une phrase assez longue pour ne pas tenir sur une seule ligne de quatre-vingts pixels.";
        let layout = layout(text, &TextStyle::new(10.0, Face::Body), Some(80.0));
        assert!(layout.lines.len() > 3, "{}", layout.lines.len());
        assert!(layout.lines.iter().all(|l| l.width <= 80.0 + 0.5), "{:?}", layout.lines);
        assert!(layout.size[0] <= 80.0);
        // Chaque ligne porte son seul morceau du texte, et les morceaux le refont en entier (l'espace
        // où la ligne se coupe n'est à aucune des deux ; une ligne peut aussi se couper après un
        // trait d'union).
        let squeeze = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        let joined: String = layout.lines.iter().map(|l| squeeze(&l.text)).collect();
        assert_eq!(joined, squeeze(text));
    }

    #[test]
    fn accents_et_cyrillique_ont_des_lettres() {
        for text in ["Été, çà et là : œuvre", "Привет, мир", "Zażółć gęślą jaźń"] {
            let layout = layout(text, &TextStyle::new(12.0, Face::Body), None);
            // Une lettre sans police trouvée a l'identifiant 0 (la lettre « manquante »).
            assert!(layout.glyphs.iter().all(|g| g.glyph.glyph_id != 0), "{text}");
        }
    }
}
