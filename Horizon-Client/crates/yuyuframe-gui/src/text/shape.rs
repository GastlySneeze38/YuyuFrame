//! La mise en forme : un texte (ou des morceaux de texte riche) et un style → les lettres placées,
//! ligne par ligne, et leurs traits (`cosmic-text`).

use std::sync::OnceLock;

use cosmic_text::{Align, Attrs, Buffer, Ellipsize, EllipsizeHeightLimit, Family, FeatureTag, FontFeatures, LayoutGlyph, Metrics, Shaping, UnderlineStyle, Wrap};

use super::fonts::{fonts, Fonts};
use super::{Decoration, PlacedGlyph, Span, TextAlign, TextLayout, TextLine, TextStroke, TextStyle};
use crate::geometry::Rect;

/// Met `text` en forme. `max_width` : largeur où revenir à la ligne (et où aligner) ; `None` = une
/// ligne par paragraphe, aussi longue qu'il faut.
pub fn layout(text: &str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
    layout_spans(&[], text, style, max_width)
}

/// Met en forme un texte riche : des morceaux qui changent de police, de couleur, de trait, ou qui
/// sont des liens, posés à la suite dans le style de base `style`.
pub fn layout_rich(spans: &[Span], style: &TextStyle, max_width: Option<f32>) -> TextLayout {
    layout_spans(spans, "", style, max_width)
}

fn layout_spans(spans: &[Span], plain: &str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
    let size = if style.size.is_finite() && style.size > 0.0 { style.size } else { 1.0 };
    let line_height = size * if style.line_height.is_finite() && style.line_height > 0.0 { style.line_height } else { 1.3 };
    let max_width = max_width.filter(|w| w.is_finite() && *w > 0.0);

    let mut fonts = fonts();
    // La police en image, pour le texte courant : mise en forme à part, posée en images.
    if style.face != super::Face::Display
        && let Some(bitmap) = fonts.bitmap.clone()
        && let Some(template) = template(&mut fonts)
    {
        drop(fonts);
        return bitmap.layout(&bitmap, spans, plain, style, max_width, &template);
    }
    let mut laid = shape(&mut fonts, spans, plain, style, size, line_height, max_width);
    // Une lettre qu'aucune de nos polices n'a : on charge celles du système qui la couvrent, une
    // fois pour toutes, et on recommence.
    if laid.glyphs.iter().any(|g| g.glyph.glyph_id == 0) && super::fallback::load(&mut fonts.system) {
        laid = shape(&mut fonts, spans, plain, style, size, line_height, max_width);
    }
    laid
}

/// Une lettre mise en forme par `cosmic-text`, modèle des lettres d'une police en image (qui n'ont
/// ni police ni numéro de lettre à elles : la mise en forme en image en change les champs).
#[cfg(test)]
pub(super) fn template_glyph() -> Option<LayoutGlyph> {
    template(&mut fonts())
}

fn template(fonts: &mut Fonts) -> Option<LayoutGlyph> {
    static TEMPLATE: OnceLock<Option<LayoutGlyph>> = OnceLock::new();
    TEMPLATE
        .get_or_init(|| {
            let style = TextStyle::new(10.0, super::Face::Body);
            let laid = shape(fonts, &[], "x", &style, 10.0, 13.0, None);
            laid.glyphs.into_iter().next().map(|g| g.glyph)
        })
        .clone()
}

fn decoration_attrs(attrs: Attrs<'_>, decoration: Decoration) -> Attrs<'_> {
    match decoration {
        Decoration::None => attrs,
        Decoration::Underline => attrs.underline(UnderlineStyle::Single),
        Decoration::Strikethrough => attrs.strikethrough(),
    }
}

fn shape(fonts: &mut Fonts, spans: &[Span], plain: &str, style: &TextStyle, size: f32, line_height: f32, max_width: Option<f32>) -> TextLayout {
    let Fonts { system, faces, .. } = fonts;
    let face = |f: super::Face| faces[f as usize].clone();
    let (family, weight) = face(style.face);
    let mut features = FontFeatures::new();
    if style.tabular {
        features.enable(FeatureTag::new(b"tnum"));
    }
    let spacing = if style.letter_spacing.is_finite() { style.letter_spacing } else { 0.0 };
    let base = Attrs::new().family(Family::Name(&family)).weight(weight).font_features(features).letter_spacing(spacing);
    let base = decoration_attrs(base, style.decoration);
    let align = match style.align {
        TextAlign::Left => None,
        TextAlign::Center => Some(Align::Center),
        TextAlign::Right => Some(Align::Right),
    };
    let mut buffer = Buffer::new(system, Metrics::new(size, line_height));
    let mut buffer = buffer.borrow_with(system);
    buffer.set_wrap(if max_width.is_some() { Wrap::WordOrGlyph } else { Wrap::None });
    if style.max_lines > 0 && max_width.is_some() {
        buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(usize::from(style.max_lines))));
    }
    buffer.set_size(max_width, None);
    let source: String = if spans.is_empty() {
        buffer.set_text(plain, &base, Shaping::Advanced, align);
        plain.to_string()
    } else {
        // Le numéro du morceau (plus un) voyage dans les lettres : couleur et lien se relisent dans
        // nos morceaux, aux valeurs exactes.
        let span_faces: Vec<_> = spans.iter().map(|s| s.face.map(face)).collect();
        let rich = spans.iter().zip(&span_faces).enumerate().map(|(i, (span, f))| {
            let mut attrs = base.clone().metadata(i + 1);
            if let Some((family, weight)) = f {
                attrs = attrs.family(Family::Name(family)).weight(*weight);
            }
            if let Some(decoration) = span.decoration {
                attrs.text_decoration = Default::default();
                attrs = decoration_attrs(attrs, decoration);
            }
            (span.text.as_str(), attrs)
        });
        buffer.set_rich_text(rich, &base, Shaping::Advanced, align);
        spans.iter().map(|s| s.text.as_str()).collect()
    };

    let span_of = |metadata: usize| metadata.checked_sub(1).and_then(|i| spans.get(i));
    let mut glyphs = Vec::new();
    let mut lines = Vec::new();
    let mut strokes = Vec::new();
    let mut last_end = 0usize;
    let (mut width, mut height) = (0.0f32, 0.0f32);
    for run in buffer.layout_runs() {
        let line = lines.len() as u32;
        let left = run.glyphs.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
        let left = if left.is_finite() { left } else { 0.0 };
        width = width.max(run.line_w);
        height = height.max(run.line_top + run.line_height);
        // `run.text` est le paragraphe entier : la ligne visuelle n'en est qu'une partie, celle
        // de ses lettres (indices d'octets dans le paragraphe).
        let start = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
        let end = run.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
        last_end = last_end.max(source.find(run.text).map_or(0, |p| p + end));
        let text = run.text.get(start..end).unwrap_or_default();
        lines.push(TextLine { text: text.to_string(), x: left, top: run.line_top, width: run.line_w, height: run.line_height });
        glyphs.extend(run.glyphs.iter().map(|glyph| {
            let span = span_of(glyph.metadata);
            PlacedGlyph { glyph: glyph.clone(), baseline: run.line_y, line, color: span.and_then(|s| s.color), link: span.and_then(|s| s.link) }
        }));
        for deco in run.decorations {
            let covered = &run.glyphs[deco.glyph_range.clone()];
            let x0 = covered.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
            let x1 = covered.iter().map(|g| g.x + g.w).fold(f32::NEG_INFINITY, f32::max);
            if x1.is_nan() || x0.is_nan() || x1 <= x0 {
                continue;
            }
            let color = covered.first().and_then(|g| span_of(g.metadata)).and_then(|s| s.color);
            let td = &deco.data.text_decoration;
            let mut push = |metrics: &cosmic_text::DecorationMetrics| {
                let thickness = (metrics.thickness * deco.font_size).max(0.75);
                let y = run.line_y - metrics.offset * deco.font_size;
                strokes.push(TextStroke { rect: Rect::new(x0, y, x1 - x0, thickness), color });
            };
            if !matches!(td.underline, UnderlineStyle::None) {
                push(&deco.data.underline_metrics);
            }
            if td.strikethrough {
                push(&deco.data.strikethrough_metrics);
            }
        }
    }
    // Coupé : ce qui est montré s'arrête avant la fin du texte (les espaces de fin ne comptent pas).
    let truncated = style.max_lines > 0 && last_end < source.trim_end().len();
    if truncated && let Some(last) = lines.last_mut() && !last.text.ends_with('…') {
        last.text.push('…');
    }
    // Aligné à gauche, la boîte est la largeur du texte ; centré ou à droite, c'est la largeur donnée
    // (les lettres y sont placées).
    let width = match (style.align, max_width) {
        (TextAlign::Left, Some(max)) => width.min(max),
        (_, Some(max)) => max,
        (_, None) => width,
    };
    TextLayout { size: [width, height], glyphs, lines, strokes, style: *style, truncated, bitmap: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::Color;
    use crate::text::Face;

    #[test]
    fn une_ligne_a_une_taille() {
        let layout = layout("Bonjour", &TextStyle::new(12.0, Face::Body), None);
        assert_eq!(layout.lines.len(), 1);
        assert!(layout.size[0] > 20.0 && layout.size[0] < 80.0, "{:?}", layout.size);
        assert!((layout.size[1] - 12.0 * 1.3).abs() < 0.01, "{:?}", layout.size);
        assert_eq!(layout.glyphs.len(), 7);
        assert!(!layout.truncated);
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

    #[test]
    fn trop_long_finit_par_des_points_de_suspension() {
        let text = "Un pseudo beaucoup trop long pour sa colonne";
        let one = layout(text, &TextStyle::new(12.0, Face::Body).max_lines(1), Some(90.0));
        assert_eq!(one.lines.len(), 1);
        assert!(one.truncated);
        assert!(one.size[0] <= 90.0 + 0.5, "{:?}", one.size);
        assert!(one.lines[0].text.ends_with('…'), "{:?}", one.lines[0].text);
        let two = layout(text, &TextStyle::new(12.0, Face::Body).max_lines(2), Some(90.0));
        assert_eq!(two.lines.len(), 2);
        assert!(two.truncated);
        let fits = layout("Court", &TextStyle::new(12.0, Face::Body).max_lines(1), Some(90.0));
        assert!(!fits.truncated);
        assert_eq!(fits.lines[0].text, "Court");
    }

    #[test]
    fn les_chiffres_tabulaires_ont_tous_la_meme_largeur() {
        let style = TextStyle::new(14.0, Face::Body).tabular();
        let ones = layout("1111", &style, None).size[0];
        let eights = layout("8888", &style, None).size[0];
        assert!((ones - eights).abs() < 0.01, "{ones} / {eights}");
        let plain = TextStyle::new(14.0, Face::Body);
        assert!(layout("1111", &plain, None).size[0] < layout("8888", &plain, None).size[0], "sans tnum, le 1 est plus étroit");
    }

    #[test]
    fn l_espacement_elargit() {
        let tight = layout("ESPACE", &TextStyle::new(14.0, Face::Strong), None).size[0];
        let wide = layout("ESPACE", &TextStyle::new(14.0, Face::Strong).letter_spacing(0.1), None).size[0];
        assert!(wide > tight + 6.0 * 14.0 * 0.1 * 0.8, "{tight} → {wide}");
    }

    #[test]
    fn souligne_et_barre_donnent_un_trait() {
        let under = layout("souligné", &TextStyle::new(14.0, Face::Body).decoration(Decoration::Underline), None);
        assert_eq!(under.strokes.len(), 1);
        let s = under.strokes[0].rect;
        assert!(s.y > under.glyphs[0].baseline - 1.0 && s.w > 40.0, "{s:?}");
        let strike = layout("barré", &TextStyle::new(14.0, Face::Body).decoration(Decoration::Strikethrough), None);
        assert!(strike.strokes[0].rect.y < strike.glyphs[0].baseline, "le barré passe au-dessus de la ligne de base");
    }

    #[test]
    fn le_texte_riche_garde_couleurs_et_liens() {
        let violet = Color::argb(0xFF8B5CF6);
        let spans = [Span::new("Lire la "), Span::new("politique").color(violet).decoration(Decoration::Underline).link(7), Span::new(" avant.")];
        let laid = layout_rich(&spans, &TextStyle::new(14.0, Face::Body), None);
        let link: Vec<_> = laid.glyphs.iter().filter(|g| g.link == Some(7)).collect();
        assert_eq!(link.len(), "politique".len());
        assert!(link.iter().all(|g| g.color == Some(violet)));
        assert_eq!(laid.strokes.len(), 1, "seul le lien est souligné");
        assert_eq!(laid.strokes[0].color, Some(violet));
        let g = link[2];
        let at = [g.glyph.x + g.glyph.w / 2.0, laid.lines[0].top + 2.0];
        assert_eq!(laid.link_at(at), Some(7));
        assert_eq!(laid.link_at([1.0, at[1]]), None);
    }

    #[test]
    fn un_morceau_peut_changer_de_police() {
        let spans = [Span::new("Rang "), Span::new("DIAMANT").face(Face::Display)];
        let laid = layout_rich(&spans, &TextStyle::new(14.0, Face::Body), None);
        let ids: std::collections::HashSet<_> = laid.glyphs.iter().map(|g| g.glyph.font_id).collect();
        assert_eq!(ids.len(), 2);
    }
}
