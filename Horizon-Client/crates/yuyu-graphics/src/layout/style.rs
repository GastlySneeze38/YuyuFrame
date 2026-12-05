//! Des raccourcis pour les styles de Taffy.

use taffy::prelude::*;

/// Une colonne : enfants de haut en bas, espacés de `gap`.
pub fn column(gap: f32) -> Style {
    Style { display: Display::Flex, flex_direction: FlexDirection::Column, gap: Size { width: length(gap), height: length(gap) }, ..Default::default() }
}

/// Une rangée : enfants de gauche à droite, espacés de `gap`, centrés verticalement.
pub fn row(gap: f32) -> Style {
    Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        align_items: Some(AlignItems::CENTER),
        gap: Size { width: length(gap), height: length(gap) },
        ..Default::default()
    }
}

/// Prend la place qui reste (dans le sens de son parent), sans imposer de taille minimale.
pub fn grow(mut style: Style) -> Style {
    style.flex_grow = 1.0;
    style.flex_shrink = 1.0;
    style.flex_basis = length(0.0);
    style.min_size = Size { width: length(0.0), height: length(0.0) };
    style
}

pub fn padding(mut style: Style, all: f32) -> Style {
    style.padding = Rect { left: length(all), right: length(all), top: length(all), bottom: length(all) };
    style
}

/// Une taille fixe.
pub fn sized(w: f32, h: f32) -> Style {
    Style { size: Size { width: length(w), height: length(h) }, flex_shrink: 0.0, ..Default::default() }
}

/// Une hauteur fixe, la largeur venant du parent.
pub fn height(h: f32) -> Style {
    Style { size: Size { width: auto(), height: length(h) }, flex_shrink: 0.0, ..Default::default() }
}

/// Le style par défaut d'une boîte de texte qui peut rétrécir dans sa rangée.
pub fn text() -> Style {
    Style { min_size: Size { width: length(0.0), height: auto() }, flex_shrink: 1.0, ..Default::default() }
}
