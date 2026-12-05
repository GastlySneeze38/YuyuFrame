//! Ce que les pages partagent : la palette et les petites aides de dessin.

use std::sync::Arc;

use yuyu_graphics::layout::taffy;
use yuyu_graphics::layout::taffy::prelude::{length, NodeId};
use yuyu_graphics::{Color, Face, Layout, Scene, TextCache, TextLayout, TextStyle};

pub const VIOLET: Color = Color::argb(0xFF8B5CF6);
pub const PANEL: Color = Color::argb(0xF0181622);
pub const CARD: Color = Color::argb(0xFF221E33);
pub const CARD_HIGH: Color = Color::argb(0xFF2E2846);
pub const TEXT: Color = Color::argb(0xFFE8E6F0);
pub const MUTED: Color = Color::argb(0xFF8A8698);
pub const LINE: Color = Color::argb(0x30FFFFFF);
pub const GREEN: Color = Color::argb(0xFF34D399);
pub const AMBER: Color = Color::argb(0xFFFBBF24);
pub const RED: Color = Color::argb(0xFFF87171);

pub fn pad(x: f32, y: f32) -> taffy::Rect<taffy::LengthPercentage> {
    taffy::Rect { left: length(x), right: length(x), top: length(y), bottom: length(y) }
}

/// Le texte d'une boîte de texte, à sa place.
pub fn push_text(scene: &mut Scene, layout: &Layout, node: NodeId, texts: &mut TextCache, color: Color) {
    if let Some(laid) = layout.text_of(node, texts) {
        let rect = layout.rect(node);
        scene.push_text([rect.x, rect.y], &laid, color);
    }
}

pub fn label(texts: &mut TextCache, text: &str, size: f32, face: Face) -> Arc<TextLayout> {
    texts.get(text, &TextStyle::new(size, face), None)
}

/// Une ligne de texte, coin haut-gauche en `at` ; rend sa taille.
pub fn say(scene: &mut Scene, texts: &mut TextCache, at: [f32; 2], text: &str, size: f32, face: Face, color: Color) -> [f32; 2] {
    let laid = label(texts, text, size, face);
    scene.push_text(at, &laid, color);
    laid.size
}

/// Un nombre sans zéros inutiles, virgule décimale.
pub fn trim(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}
