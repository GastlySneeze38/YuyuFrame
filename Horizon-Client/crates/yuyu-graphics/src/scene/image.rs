//! Une image dans la scène.

use super::Quad;
use crate::geometry::{clamp_radii, Rect};
use crate::image::Image;
use crate::paint::{Color, Fill};

/// Une image dans un rectangle, étirée à sa taille, coins arrondis possibles.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageQuad {
    pub rect: Rect,
    pub image: Image,
    pub radii: [f32; 4],
    /// Couleur multipliée à l'image : blanc opaque pour l'image telle quelle, une couleur pour
    /// teinter une icône d'une seule couleur, un alpha pour l'estomper.
    pub tint: Color,
}

impl ImageQuad {
    pub fn new(rect: Rect, image: &Image) -> Self {
        Self { rect, image: image.clone(), radii: [0.0; 4], tint: Color::rgba(255, 255, 255, 255) }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radii = [radius; 4];
        self
    }

    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }

    pub fn clamped_radii(&self) -> [f32; 4] {
        clamp_radii(self.radii, self.rect)
    }

    /// Ce qu'un moteur qui ne sait pas dessiner d'image montre à sa place : sa couleur moyenne.
    pub fn placeholder(&self) -> Quad {
        let average = self.image.average();
        let color = Color { r: average.r * self.tint.r, g: average.g * self.tint.g, b: average.b * self.tint.b, a: average.a * self.tint.a };
        Quad::new(self.rect, Fill::Solid(color)).radii(self.radii)
    }
}
