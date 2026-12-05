//! Le quad : un rectangle à coins arrondis, la primitive de base de l'interface.

use crate::geometry::{clamp_radii, Rect};
use crate::paint::{Border, Color, Fill, Shadow};

/// Un rectangle à coins arrondis, avec remplissage, contour et ombre.
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    pub rect: Rect,
    /// Un rayon par coin : haut-gauche, haut-droite, bas-droite, bas-gauche.
    pub radii: [f32; 4],
    pub fill: Fill,
    pub border: Option<Border>,
    pub shadow: Option<Shadow>,
}

impl Quad {
    pub fn new(rect: Rect, fill: Fill) -> Self {
        Self { rect, radii: [0.0; 4], fill, border: None, shadow: None }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radii = [radius; 4];
        self
    }

    pub fn radii(mut self, radii: [f32; 4]) -> Self {
        self.radii = radii;
        self
    }

    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.border = Some(Border { width, color });
        self
    }

    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.shadow = Some(shadow);
        self
    }

    /// Les rayons, bornés à la moitié du petit côté (un rayon plus grand n'a pas de sens).
    pub fn clamped_radii(&self) -> [f32; 4] {
        clamp_radii(self.radii, self.rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rayons_bornes_au_demi_petit_cote() {
        let quad = Quad::new(Rect::new(0.0, 0.0, 40.0, 10.0), Fill::Solid(Color::TRANSPARENT)).radii([3.0, 50.0, -2.0, f32::NAN]);
        assert_eq!(quad.clamped_radii(), [3.0, 5.0, 0.0, 0.0]);
    }
}
