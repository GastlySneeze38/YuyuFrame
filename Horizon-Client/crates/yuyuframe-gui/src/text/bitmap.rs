//! Les polices en image : celle de Minecraft (réglage « Police » du client Java, `MinecraftFont`).
//!
//! Elle n'est pas embarquée : le client la lit dans les ressources du jeu (le pack actif) et la
//! donne ici, une planche à la fois, au format des fournisseurs `bitmap` des polices du jeu
//! (`font/include/default.json` : une image, ses lignes de caractères, `height`, `ascent`). La
//! largeur de chaque lettre se lit dans ses pixels, comme le fait le jeu : la dernière colonne non
//! transparente de sa case, plus un pixel d'espace. Les lettres sont dessinées comme des morceaux
//! d'image au plus proche, nets à toute taille.

use std::collections::HashMap;
use std::sync::Arc;

use cosmic_text::{LayoutGlyph, Weight};

use super::{Decoration, Face, PlacedGlyph, Span, TextAlign, TextLayout, TextLine, TextStroke, TextStyle};
use crate::geometry::Rect;
use crate::image::Image;
use crate::paint::Color;
use crate::scene::{ImageQuad, Scene};

/// Une lettre : sa planche, sa case dans la planche, son avance.
#[derive(Clone, Debug, PartialEq)]
struct Glyph {
    sheet: usize,
    source: Rect,
    /// Largeur dessinée et avance, en unités de la police (8 unités = une ligne du jeu).
    width: f32,
    advance: f32,
    /// Décalage du haut de la lettre sous le haut de la ligne, en unités.
    top: f32,
    /// Hauteur dessinée, en unités.
    height: f32,
}

/// Une police en image.
#[derive(Clone, Debug, Default)]
pub struct BitmapFont {
    sheets: Vec<Image>,
    glyphs: HashMap<char, Glyph>,
}

/// Une ligne du jeu : 8 unités de haut (la police de Minecraft fait 8 pixels, lignes de 9).
const LINE_UNITS: f32 = 8.0;
/// L'avance de l'espace dans la police du jeu.
const SPACE_ADVANCE: f32 = 4.0;

impl BitmapFont {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ajoute une planche : `rows` = ses lignes de caractères (une case par caractère, `\0` pour
    /// une case vide), `height` et `ascent` comme dans le JSON du jeu (8 et 7 pour `ascii.png`).
    /// Un caractère déjà connu garde sa première définition (le premier fournisseur l'emporte,
    /// comme dans le jeu).
    pub fn add_sheet(&mut self, image: &Image, rows: &[&str], height: f32, ascent: f32) {
        let Some(pixels) = image.pixels(image.size()) else { return };
        let [w, h] = image.size();
        let cols = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
        if cols == 0 || rows.is_empty() {
            return;
        }
        let cell_w = w as usize / cols;
        let cell_h = h as usize / rows.len();
        if cell_w == 0 || cell_h == 0 {
            return;
        }
        let scale = height / cell_h as f32;
        let sheet = self.sheets.len();
        self.sheets.push(image.clone());
        for (row, line) in rows.iter().enumerate() {
            for (col, ch) in line.chars().enumerate() {
                if ch == '\0' || self.glyphs.contains_key(&ch) {
                    continue;
                }
                let (x0, y0) = (col * cell_w, row * cell_h);
                // La dernière colonne non transparente de la case.
                let used = (0..cell_w)
                    .rev()
                    .find(|&x| (0..cell_h).any(|y| pixels[((y0 + y) * w as usize + x0 + x) * 4 + 3] > 0))
                    .map(|x| x + 1);
                let (width, advance) = match used {
                    Some(used) => (used as f32 * scale, (used as f32 + 1.0) * scale),
                    None if ch == ' ' => (0.0, SPACE_ADVANCE),
                    None => (0.0, (cell_w as f32 * scale) / 2.0),
                };
                let source = Rect::new(x0 as f32, y0 as f32, used.unwrap_or(0) as f32, cell_h as f32);
                self.glyphs.insert(ch, Glyph { sheet, source, width, advance, top: (LINE_UNITS - 1.0) - ascent, height });
            }
        }
    }

    /// La largeur de `text` à la taille `size` (pixels d'interface par ligne de 8 unités).
    pub fn width(&self, text: &str, size: f32) -> f32 {
        let unit = size / LINE_UNITS;
        let total: f32 = text.chars().map(|c| self.glyphs.get(&c).map_or(SPACE_ADVANCE, |g| g.advance)).sum();
        // La dernière lettre n'a pas besoin de son pixel d'espace.
        (total - if text.is_empty() { 0.0 } else { 1.0 }).max(0.0) * unit
    }

    /// Dessine `text`, coin haut-gauche en `at`, avec l'ombre du jeu si `shadow` (la même couleur
    /// au quart, décalée d'une unité).
    pub fn push(&self, scene: &mut Scene, at: [f32; 2], text: &str, size: f32, color: Color, shadow: bool) {
        let unit = size / LINE_UNITS;
        if shadow {
            let dark = Color { r: color.r * 0.25, g: color.g * 0.25, b: color.b * 0.25, a: color.a };
            self.push_run(scene, [at[0] + unit, at[1] + unit], text, unit, dark);
        }
        self.push_run(scene, at, text, unit, color);
    }

    fn push_run(&self, scene: &mut Scene, at: [f32; 2], text: &str, unit: f32, color: Color) {
        let mut x = at[0];
        for c in text.chars() {
            let Some(g) = self.glyphs.get(&c) else {
                x += SPACE_ADVANCE * unit;
                continue;
            };
            if g.width > 0.0 {
                let rect = Rect::new(x, at[1] + g.top * unit, g.width * unit, g.height * unit);
                scene.push_image(ImageQuad::new(rect, &self.sheets[g.sheet]).source(g.source).pixelated().tint(color));
            }
            x += g.advance * unit;
        }
    }

    pub fn has(&self, c: char) -> bool {
        self.glyphs.contains_key(&c)
    }

    /// L'avance d'une lettre, en unités (gras : une unité de plus, comme le jeu).
    fn advance(&self, c: char, strong: bool) -> f32 {
        self.glyphs.get(&c).map_or(SPACE_ADVANCE, |g| g.advance) + if strong { 1.0 } else { 0.0 }
    }

    /// La mise en forme d'un texte (ou de morceaux de texte riche) dans cette police : retour à la
    /// ligne aux espaces, alignement, « … » à la dernière ligne permise, traits, liens. Chaque lettre
    /// est une [`PlacedGlyph`] comme celles de `cosmic-text` (`template` en donne les champs
    /// qu'on ne remplit pas) : son numéro de lettre est son caractère, son poids dit le gras.
    pub(super) fn layout(&self, me: &Arc<BitmapFont>, spans: &[Span], plain: &str, style: &TextStyle, max_width: Option<f32>, template: &LayoutGlyph) -> TextLayout {
        let size = if style.size.is_finite() && style.size > 0.0 { style.size } else { 1.0 };
        let line_h = size * if style.line_height.is_finite() && style.line_height > 0.0 { style.line_height } else { 1.3 };
        let unit = size / LINE_UNITS;
        let spacing = if style.letter_spacing.is_finite() { style.letter_spacing * size } else { 0.0 };
        let max_width = max_width.filter(|w| w.is_finite() && *w > 0.0);
        let base_strong = style.face != Face::Body;

        // Les lettres, avec ce qui vient de leur morceau.
        let mut items: Vec<Item> = Vec::new();
        let mut push_text = |text: &str, offset: usize, span: Option<&Span>| {
            for (i, ch) in text.char_indices() {
                let strong = span.and_then(|s| s.face).map_or(base_strong, |f| f != Face::Body);
                items.push(Item {
                    ch,
                    start: offset + i,
                    end: offset + i + ch.len_utf8(),
                    strong,
                    color: span.and_then(|s| s.color),
                    link: span.and_then(|s| s.link),
                    decoration: span.and_then(|s| s.decoration).unwrap_or(style.decoration),
                    advance: 0.0,
                });
            }
        };
        if spans.is_empty() {
            push_text(plain, 0, None);
        } else {
            let mut offset = 0;
            for span in spans {
                push_text(&span.text, offset, Some(span));
                offset += span.text.len();
            }
        }
        for item in &mut items {
            item.advance = if item.ch == '\n' { 0.0 } else { self.advance(item.ch, item.strong) * unit + spacing };
        }

        // Les lignes : un paragraphe par `\n`, coupé aux espaces (ou au milieu d'un mot trop long).
        let mut lines: Vec<Vec<Item>> = Vec::new();
        let mut current: Vec<Item> = Vec::new();
        let mut width = 0.0f32;
        for item in items {
            if item.ch == '\n' {
                lines.push(std::mem::take(&mut current));
                width = 0.0;
                continue;
            }
            if let Some(max) = max_width
                && item.ch != ' '
                && !current.is_empty()
                && width + item.advance > max + 0.01
            {
                // Couper après le dernier espace de la ligne, sinon avant cette lettre.
                let cut = current.iter().rposition(|i| i.ch == ' ').map_or(current.len(), |p| p + 1);
                let rest = current.split_off(cut);
                lines.push(std::mem::take(&mut current));
                current = rest;
                width = current.iter().map(|i| i.advance).sum();
            }
            width += item.advance;
            current.push(item);
        }
        lines.push(current);

        // Au plus `max_lines` lignes, la dernière finie par « … ».
        let mut truncated = false;
        let limit = usize::from(style.max_lines);
        if limit > 0 && max_width.is_some() && lines.len() > limit {
            lines.truncate(limit);
            truncated = true;
        }
        if limit > 0 && let Some(max) = max_width && let Some(last) = lines.last_mut() {
            let visible = |l: &[Item]| l.iter().map(|i| i.advance).sum::<f32>();
            if truncated || visible(last) > max + 0.01 {
                truncated = true;
                let dots: Vec<char> = if self.has('…') { vec!['…'] } else { vec!['.'; 3] };
                let template_item = last.last().cloned().unwrap_or(Item::empty());
                let ellipsis: Vec<Item> = dots
                    .iter()
                    .map(|&ch| Item { ch, start: template_item.end, end: template_item.end, advance: self.advance(ch, template_item.strong) * unit + spacing, ..template_item.clone() })
                    .collect();
                let dots_w = visible(&ellipsis);
                while !last.is_empty() && visible(last) + dots_w > max + 0.01 {
                    last.pop();
                }
                while last.last().is_some_and(|i| i.ch == ' ') {
                    last.pop();
                }
                last.extend(ellipsis);
            }
        }

        // Placement.
        let mut glyphs = Vec::new();
        let mut text_lines = Vec::new();
        let mut strokes = Vec::new();
        let mut total_w = 0.0f32;
        for (index, line) in lines.iter().enumerate() {
            let top = index as f32 * line_h;
            // La largeur sans les espaces de fin, ni le pixel d'espace de la dernière lettre.
            let shown = line.iter().rposition(|i| i.ch != ' ').map_or(0, |p| p + 1);
            let line_w = (line[..shown].iter().map(|i| i.advance).sum::<f32>() - if shown > 0 { unit + spacing } else { 0.0 }).max(0.0);
            total_w = total_w.max(line_w);
            let x0 = match (style.align, max_width) {
                (TextAlign::Center, Some(max)) => (max - line_w) / 2.0,
                (TextAlign::Right, Some(max)) => max - line_w,
                _ => 0.0,
            };
            let glyph_top = top + (line_h - size) / 2.0;
            let baseline = glyph_top + (LINE_UNITS - 1.0) * unit;
            let mut x = x0;
            let mut run: Option<(Decoration, Option<Color>, f32)> = None;
            let mut close_run = |run: &mut Option<(Decoration, Option<Color>, f32)>, end: f32| {
                if let Some((decoration, color, from)) = run.take() && end > from {
                    let y = match decoration {
                        Decoration::Underline => baseline + unit,
                        _ => glyph_top + 3.5 * unit,
                    };
                    strokes.push(TextStroke { rect: Rect::new(from, y, end - from, unit.max(0.75)), color });
                }
            };
            for item in line {
                let mut glyph = template.clone();
                glyph.start = item.start;
                glyph.end = item.end;
                glyph.x = x;
                glyph.y = 0.0;
                glyph.w = item.advance;
                glyph.x_offset = 0.0;
                glyph.y_offset = 0.0;
                glyph.font_size = size;
                glyph.font_weight = if item.strong { Weight::BOLD } else { Weight::NORMAL };
                glyph.glyph_id = u16::try_from(u32::from(item.ch)).unwrap_or(0);
                glyph.metadata = 0;
                glyph.color_opt = None;
                // Les traits : un par suite de lettres au même trait et à la même couleur.
                let key = (item.decoration != Decoration::None).then_some((item.decoration, item.color));
                if run.as_ref().map(|r| (r.0, r.1)) != key {
                    close_run(&mut run, x);
                    run = key.map(|(d, c)| (d, c, x));
                }
                glyphs.push(PlacedGlyph { glyph, baseline, line: index as u32, color: item.color, link: item.link });
                x += item.advance;
            }
            close_run(&mut run, x);
            let text: String = line[..shown].iter().map(|i| i.ch).collect();
            text_lines.push(TextLine { text, x: x0, top, width: line_w, height: line_h });
        }
        let width = match (style.align, max_width) {
            (TextAlign::Left, Some(max)) => total_w.min(max),
            (_, Some(max)) => max,
            (_, None) => total_w,
        };
        TextLayout {
            size: [width, lines.len() as f32 * line_h],
            glyphs,
            lines: text_lines,
            strokes,
            style: *style,
            truncated,
            bitmap: Some(me.clone()),
        }
    }

    /// Pose dans la scène un texte mis en forme dans cette police ([`BitmapFont::layout`]), coin
    /// haut-gauche en `at` ; `color_of` donne la couleur de chaque lettre.
    pub(crate) fn push_layout(&self, scene: &mut Scene, at: [f32; 2], layout: &TextLayout, color_of: impl Fn(&PlacedGlyph) -> Color) {
        let unit = layout.style.size.max(0.0) / LINE_UNITS;
        for placed in &layout.glyphs {
            let Some(ch) = char::from_u32(u32::from(placed.glyph.glyph_id)) else { continue };
            let Some(g) = self.glyphs.get(&ch) else { continue };
            if g.width <= 0.0 {
                continue;
            }
            let cell_top = placed.baseline - (LINE_UNITS - 1.0) * unit;
            let rect = Rect::new(at[0] + placed.glyph.x, at[1] + cell_top + g.top * unit, g.width * unit, g.height * unit);
            let color = color_of(placed);
            scene.push_image(ImageQuad::new(rect, &self.sheets[g.sheet]).source(g.source).pixelated().tint(color));
            // Le gras du jeu : la même lettre une unité plus à droite.
            if placed.glyph.font_weight == Weight::BOLD {
                let bold = Rect::new(rect.x + unit, rect.y, rect.w, rect.h);
                scene.push_image(ImageQuad::new(bold, &self.sheets[g.sheet]).source(g.source).pixelated().tint(color));
            }
        }
    }
}

/// Une lettre à placer.
#[derive(Clone, Debug)]
struct Item {
    ch: char,
    start: usize,
    end: usize,
    strong: bool,
    color: Option<Color>,
    link: Option<u32>,
    decoration: Decoration,
    /// En pixels d'interface, espacement compris.
    advance: f32,
}

impl Item {
    fn empty() -> Self {
        Item { ch: ' ', start: 0, end: 0, strong: false, color: None, link: None, decoration: Decoration::None, advance: 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Primitive;

    /// Une planche de 2 × 1 cases de 8 × 8 : « I » large de 3 pixels, « M » de 5.
    fn sheet() -> Image {
        let mut px = vec![0u8; 16 * 8 * 4];
        for y in 0..8 {
            for x in 0..3 {
                px[(y * 16 + x) * 4 + 3] = 255;
            }
            for x in 8..13 {
                px[(y * 16 + x) * 4 + 3] = 255;
            }
        }
        Image::from_rgba(16, 8, px).unwrap()
    }

    #[test]
    fn la_largeur_se_lit_dans_les_pixels() {
        let mut font = BitmapFont::new();
        font.add_sheet(&sheet(), &["IM"], 8.0, 7.0);
        // I : 3 + 1, M : 5 + 1, moins le dernier espace : 9 unités ; à 16 pixels la ligne, 18.
        assert_eq!(font.width("IM", 16.0), 18.0);
        assert_eq!(font.width("I M", 8.0), 3.0 + 1.0 + 4.0 + 5.0);
        let mut scene = Scene::new([100.0, 100.0]);
        font.push(&mut scene, [0.0, 0.0], "IM", 16.0, Color::argb(0xFFFFFFFF), true);
        let images: Vec<_> = scene.items().iter().filter_map(|i| if let Primitive::Image(q) = i { Some(q) } else { None }).collect();
        assert_eq!(images.len(), 4, "deux lettres et leurs ombres");
        assert_eq!(images[3].rect, Rect::new(8.0, 0.0, 10.0, 16.0));
        assert_eq!(images[3].source, Some(Rect::new(8.0, 0.0, 5.0, 8.0)));
        assert!(images[3].pixelated);
    }

    fn laid(text: &str, style: &TextStyle, width: Option<f32>) -> TextLayout {
        let mut font = BitmapFont::new();
        font.add_sheet(&sheet(), &["IM"], 8.0, 7.0);
        let font = Arc::new(font);
        let template = crate::text::shape::template_glyph().expect("modèle");
        font.layout(&font, &[], text, style, width, &template)
    }

    #[test]
    fn la_mise_en_forme_en_image_revient_a_la_ligne_et_coupe() {
        // À 8 pixels la ligne : « IM » = 9 unités = 9 pixels (moins le dernier espace), « I M » 13.
        let style = TextStyle::new(8.0, Face::Body);
        let one = laid("IM IM", &style, None);
        assert_eq!(one.lines.len(), 1);
        // I : 4, M : 6, espace : 4, I : 4, M : 6, moins le dernier pixel d'espace.
        assert_eq!(one.size[0], 23.0);
        assert!(one.bitmap.is_some());
        // Dans 12 pixels : un « IM » par ligne.
        let wrapped = laid("IM IM IM", &style, Some(12.0));
        assert_eq!(wrapped.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["IM", "IM", "IM"]);
        assert_eq!(wrapped.glyphs.iter().filter(|g| g.line == 2).count(), 2);
        // Une ligne au plus : coupée par trois points (la police n'a pas « … »), marquée coupée.
        let cut = laid("IM IM IM", &style.max_lines(1), Some(12.0));
        assert_eq!(cut.lines.len(), 1);
        assert!(cut.truncated);
        assert!(cut.lines[0].text.ends_with("..."), "{:?}", cut.lines[0].text);
        // Le gras avance d'une unité par lettre ; les positions servent au curseur d'un champ.
        let strong = laid("IM", &TextStyle::new(8.0, Face::Strong), None);
        assert_eq!(strong.size[0], 11.0);
        assert_eq!((strong.glyphs[1].glyph.start, strong.glyphs[1].glyph.x), (1, 5.0));
        assert_eq!(strong.glyphs[0].glyph.font_weight, Weight::BOLD);
    }

    #[test]
    fn la_scene_pose_la_police_en_image_en_morceaux_d_image() {
        let layout = Arc::new(laid("IM", &TextStyle::new(8.0, Face::Strong).decoration(Decoration::Underline), None));
        let mut scene = Scene::new([100.0, 100.0]);
        scene.push_text([10.0, 0.0], &layout, Color::argb(0xFFFFFFFF));
        let images = scene.items().iter().filter(|i| matches!(i, Primitive::Image(_))).count();
        let quads = scene.items().iter().filter(|i| matches!(i, Primitive::Quad(_))).count();
        let texts = scene.items().iter().filter(|i| matches!(i, Primitive::Text(_))).count();
        assert_eq!((images, quads, texts), (4, 1, 0), "deux lettres en gras (deux images chacune) et le souligné");
        assert!(crate::text::outline(&layout).commands().is_empty());
    }
}
