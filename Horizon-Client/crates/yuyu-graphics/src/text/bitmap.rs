//! Les polices en image : celle de Minecraft (réglage « Police » du client Java, `MinecraftFont`).
//!
//! Elle n'est pas embarquée : le client la lit dans les ressources du jeu (le pack actif) et la
//! donne ici, une planche à la fois, au format des fournisseurs `bitmap` des polices du jeu
//! (`font/include/default.json` : une image, ses lignes de caractères, `height`, `ascent`). La
//! largeur de chaque lettre se lit dans ses pixels, comme le fait le jeu : la dernière colonne non
//! transparente de sa case, plus un pixel d'espace. Les lettres sont dessinées comme des morceaux
//! d'image au plus proche, nets à toute taille.

use std::collections::HashMap;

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
}
