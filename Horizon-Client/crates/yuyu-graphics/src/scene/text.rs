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
}
