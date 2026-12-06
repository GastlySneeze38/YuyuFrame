//! Un texte dans la scène.

use std::sync::Arc;

use crate::paint::Color;
use crate::text::TextLayout;

/// Un texte à dessiner : sa mise en forme, son coin haut-gauche, sa couleur.
#[derive(Clone, Debug)]
pub struct TextRun {
    pub at: [f32; 2],
    pub color: Color,
    pub layout: Arc<TextLayout>,
    /// Toutes les lettres à `color`, même celles d'un morceau coloré (l'ombre d'un texte riche).
    pub single_color: bool,
}

impl TextRun {
    /// La couleur d'une lettre de ce texte.
    pub fn color_of(&self, glyph: &crate::text::PlacedGlyph) -> Color {
        if self.single_color { self.color } else { glyph.color.unwrap_or(self.color) }
    }
}
