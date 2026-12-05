//! Ce que le jeu sait dessiner : le seul lien du moteur de repli avec le jeu.

use crate::image::Image;

/// Ce que le jeu sait dessiner, en pixels d'interface. Côté mod, c'est le `DrawContext`.
pub trait Canvas {
    fn fill(&mut self, rect: [f32; 4], argb: u32);
    /// Un quadrilatère quelconque, coins dans l'ordre ; un triangle répète son dernier coin.
    fn quad(&mut self, points: [[f32; 2]; 4], argb: u32);
    /// Un dégradé vertical, de `top` en haut à `bottom` en bas.
    fn fill_gradient(&mut self, rect: [f32; 4], top: u32, bottom: u32);
    /// Une ligne de texte avec la police du jeu, coin haut-gauche en `at`.
    fn text(&mut self, text: &str, at: [f32; 2], argb: u32) {
        let _ = (text, at, argb);
    }
    /// La largeur d'une ligne avec la police du jeu.
    fn text_width(&mut self, text: &str) -> f32 {
        text.chars().count() as f32 * 6.0
    }
    /// La hauteur des lettres de la police du jeu.
    fn text_height(&self) -> f32 {
        8.0
    }
    /// Découpe ce qui suit à `rect` (déjà intersecté avec la découpe en cours).
    fn push_clip(&mut self, rect: [f32; 4]) {
        let _ = rect;
    }
    fn pop_clip(&mut self) {}
    /// Une image, si le jeu sait la dessiner ; faux sinon (sa couleur moyenne est dessinée à sa
    /// place).
    fn image(&mut self, rect: [f32; 4], image: &Image, tint: u32) -> bool {
        let _ = (rect, image, tint);
        false
    }
}
