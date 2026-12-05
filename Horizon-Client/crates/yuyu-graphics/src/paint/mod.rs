//! La peinture : couleurs, remplissages, contours, ombres. Sans géométrie ni moteur : ce que
//! portent les primitives de la scène.
//!
//! Les modes de fusion ([`Blend`]) : multiplier et écran. « Overlay » n'y est pas : il demande de
//! lire la couleur déjà dessinée, ce qu'un état de fusion du GPU ne sait pas faire.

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

/// Comment une forme se pose sur ce qui est dessous (`drawBlendRect` du client Java).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Blend {
    /// Par-dessus, selon son alpha.
    #[default]
    Normal,
    /// Multiplie : assombrit (une ombre colorée, un voile qui teinte).
    Multiply,
    /// Écran : éclaircit (un reflet, une lueur).
    Screen,
}
