//! Le quad : la primitive de base de l'interface. Un rectangle à coins arrondis d'ordinaire, ou une
//! des formes que le même shader sait dessiner par leur distance ([`Shape`]) : arc et anneau,
//! losange, segment. Toutes ont le même remplissage, le même contour, la même ombre.

use std::f32::consts::TAU;

use crate::geometry::{clamp_radii, Rect};
use crate::paint::{Blend, Border, Color, Fill, Shadow};

/// La forme d'un quad. Le client Java les cuisait en images (`MissionShapes`, spinner, onde) ;
/// ici elles sont calculées au pixel, nettes à toute taille et animables sans coût.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Shape {
    /// Le rectangle du quad, à coins arrondis.
    #[default]
    Rect,
    /// Un arc d'anneau inscrit dans le rectangle (cercle de diamètre le petit côté, centré) :
    /// `thickness` d'épaisseur vers l'intérieur, de `start` (radians, 0 vers la droite, sens des
    /// aiguilles d'une montre) sur `sweep` radians (un tour ou plus : l'anneau entier). Bouts
    /// arrondis ou droits.
    Arc { thickness: f32, start: f32, sweep: f32, round_caps: bool },
    /// Le losange inscrit dans le rectangle (un carré tourné de 45° si le rectangle est carré),
    /// coins arrondis par le premier rayon du quad.
    Diamond,
    /// Un trait de `from` à `to` (pixels d'interface), de `width` de large, bouts arrondis ou
    /// droits. Le rectangle du quad est celui qui l'entoure ([`Quad::segment`]).
    Segment { from: [f32; 2], to: [f32; 2], width: f32, round_caps: bool },
}

/// Une forme remplie, avec contour et ombre.
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    pub rect: Rect,
    /// Un rayon par coin : haut-gauche, haut-droite, bas-droite, bas-gauche.
    pub radii: [f32; 4],
    pub fill: Fill,
    pub border: Option<Border>,
    pub shadow: Option<Shadow>,
    pub shape: Shape,
    pub blend: Blend,
}

impl Quad {
    pub fn new(rect: Rect, fill: Fill) -> Self {
        Self { rect, radii: [0.0; 4], fill, border: None, shadow: None, shape: Shape::Rect, blend: Blend::Normal }
    }

    /// Un arc d'anneau de centre `center` et de rayon extérieur `radius` (une jauge de
    /// progression : `start` = -π/2 pour partir du haut, `sweep` = progression × 2π).
    pub fn arc(center: [f32; 2], radius: f32, thickness: f32, start: f32, sweep: f32, fill: Fill) -> Self {
        let radius = radius.max(0.0);
        let mut quad = Self::new(Rect::new(center[0] - radius, center[1] - radius, radius * 2.0, radius * 2.0), fill);
        quad.shape = Shape::Arc { thickness: thickness.clamp(0.0, radius), start, sweep: sweep.clamp(-TAU, TAU), round_caps: true };
        quad
    }

    /// Un anneau entier.
    pub fn ring(center: [f32; 2], radius: f32, thickness: f32, fill: Fill) -> Self {
        Self::arc(center, radius, thickness, 0.0, TAU, fill)
    }

    /// Le losange inscrit dans `rect`.
    pub fn diamond(rect: Rect, fill: Fill) -> Self {
        let mut quad = Self::new(rect, fill);
        quad.shape = Shape::Diamond;
        quad
    }

    /// Un trait de `from` à `to`, bouts arrondis.
    pub fn segment(from: [f32; 2], to: [f32; 2], width: f32, fill: Fill) -> Self {
        let width = width.max(0.0);
        let half = width / 2.0;
        let (x0, x1) = (from[0].min(to[0]) - half, from[0].max(to[0]) + half);
        let (y0, y1) = (from[1].min(to[1]) - half, from[1].max(to[1]) + half);
        let mut quad = Self::new(Rect::new(x0, y0, x1 - x0, y1 - y0), fill);
        quad.shape = Shape::Segment { from, to, width, round_caps: true };
        quad
    }

    /// Des bouts droits pour un arc ou un trait.
    pub fn butt_caps(mut self) -> Self {
        match &mut self.shape {
            Shape::Arc { round_caps, .. } | Shape::Segment { round_caps, .. } => *round_caps = false,
            _ => {}
        }
        self
    }

    /// Multiplier ou écran plutôt que par-dessus (le moteur de repli pose toujours par-dessus).
    pub fn blend(mut self, blend: Blend) -> Self {
        self.blend = blend;
        self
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

    #[test]
    fn un_trait_et_un_arc_ont_le_rectangle_qui_les_entoure() {
        let fill = Fill::Solid(Color::TRANSPARENT);
        let seg = Quad::segment([10.0, 20.0], [30.0, 5.0], 4.0, fill.clone());
        assert_eq!(seg.rect, Rect::new(8.0, 3.0, 24.0, 19.0));
        let arc = Quad::arc([50.0, 50.0], 10.0, 30.0, 0.0, 99.0, fill);
        assert_eq!(arc.rect, Rect::new(40.0, 40.0, 20.0, 20.0));
        assert_eq!(arc.shape, Shape::Arc { thickness: 10.0, start: 0.0, sweep: TAU, round_caps: true }, "épaisseur et tour bornés");
    }
}
