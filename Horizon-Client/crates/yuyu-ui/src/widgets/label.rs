//! Le texte de l'interface (`UiText`, `UiLabel`) : une ligne coupée avec « … » si elle ne tient
//! pas, alignée dans un rectangle, centrée verticalement.

use std::sync::Arc;

use yuyu_graphics::{Color, Rect, TextLayout, TextStyle};

use crate::context::Ui;

/// L'alignement horizontal dans le rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Une ligne de texte dans `rect` : coupée avec « … » à sa largeur, centrée verticalement. Rend la
/// mise en forme (dont `truncated`, pour mettre le texte entier dans une bulle).
pub fn line(ui: &mut Ui<'_>, rect: Rect, text: &str, style: TextStyle, color: Color, align: Align) -> Arc<TextLayout> {
    let laid = ui.text(text, &style.max_lines(1), Some(rect.w.max(1.0)));
    let x = match align {
        Align::Left => rect.x,
        Align::Center => rect.x + (rect.w - laid.size[0]) / 2.0,
        Align::Right => rect.x + rect.w - laid.size[0],
    };
    let y = rect.y + (rect.h - laid.size[1]) / 2.0;
    ui.scene.push_text([x, y], &laid, color);
    laid
}

/// Un texte posé tel quel en `at` (coin haut-gauche), retour à la ligne à `max_width` ; rend sa
/// taille.
pub fn text(ui: &mut Ui<'_>, at: [f32; 2], text: &str, style: TextStyle, color: Color, max_width: Option<f32>) -> [f32; 2] {
    let laid = ui.text(text, &style, max_width);
    ui.scene.push_text(at, &laid, color);
    laid.size
}

/// La largeur d'une ligne de texte.
pub fn width(ui: &mut Ui<'_>, text: &str, style: TextStyle) -> f32 {
    ui.text(text, &style, None).size[0]
}
