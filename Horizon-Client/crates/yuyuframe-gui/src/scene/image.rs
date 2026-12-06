//! Une image dans la scène.

use super::Quad;
use crate::geometry::{clamp_radii, Rect};
use crate::image::Image;
use crate::paint::{Color, Fill};

/// Une image découpée en neuf morceaux : les coins gardent leur taille, les bords s'étirent dans
/// un sens, le milieu dans les deux (les textures de fenêtre du jeu, une bordure dessinée).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NineSlice {
    /// Les bords de l'image, en pixels de l'image : gauche, haut, droite, bas.
    pub insets: [f32; 4],
    /// La taille où ces bords sont dessinés, en pixels d'interface : gauche, haut, droite, bas.
    pub border: [f32; 4],
}

/// Une image dans un rectangle, étirée à sa taille, coins arrondis possibles.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageQuad {
    pub rect: Rect,
    pub image: Image,
    pub radii: [f32; 4],
    /// Couleur multipliée à l'image : blanc opaque pour l'image telle quelle, une couleur pour
    /// teinter une icône d'une seule couleur, un alpha pour l'estomper.
    pub tint: Color,
    /// Du pixel art (objets, tête du skin, textures du jeu) : agrandi au plus proche, chaque
    /// pixel net, jamais réduit d'avance.
    pub pixelated: bool,
    pub slice: Option<NineSlice>,
    /// La partie de l'image à dessiner, en pixels de l'image (un sprite d'une planche, une lettre
    /// d'une police en image) ; `None` : toute l'image.
    pub source: Option<Rect>,
}

impl ImageQuad {
    pub fn new(rect: Rect, image: &Image) -> Self {
        Self { rect, image: image.clone(), radii: [0.0; 4], tint: Color::rgba(255, 255, 255, 255), pixelated: false, slice: None, source: None }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radii = [radius; 4];
        self
    }

    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }

    /// Seulement la partie `source` de l'image (pixels de l'image).
    pub fn source(mut self, source: Rect) -> Self {
        self.source = Some(source);
        self
    }

    pub fn pixelated(mut self) -> Self {
        self.pixelated = true;
        self
    }

    /// En neuf morceaux : `insets` en pixels de l'image, dessinés sur `border` pixels d'interface.
    pub fn nine_slice(mut self, insets: [f32; 4], border: [f32; 4]) -> Self {
        let clean = |v: [f32; 4]| v.map(|x| if x.is_finite() { x.max(0.0) } else { 0.0 });
        self.slice = Some(NineSlice { insets: clean(insets), border: clean(border) });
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
