//! La peinture : couleurs, remplissages, contours, ombres. Sans géométrie ni moteur : ce que
//! portent les primitives de la scène.
//!
//! C'est ici que viendront le dégradé conique et les modes de fusion.

mod color;
mod fill;

pub use color::Color;
pub use fill::{Fill, MAX_STOPS};

/// Un contour, dessiné à l'intérieur du rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub width: f32,
    pub color: Color,
}

/// Une ombre portée, comme `box-shadow` : décalage, flou, étalement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub offset: [f32; 2],
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
}
