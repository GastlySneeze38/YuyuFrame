//! Le verre dépoli.

use super::Quad;
use crate::geometry::{clamp_radii, Rect};
use crate::paint::{Border, Color, Fill};

/// Un panneau de verre dépoli : l'image du jeu derrière lui, floutée, teintée.
///
/// Le flou est **partagé** par tous les panneaux de l'image (une seule chaîne de flou, la plus
/// forte demandée) et ne voit que **l'image du jeu** : ce que la scène a dessiné avant le panneau
/// n'est pas flouté dessous (bibliotheque-graphique.md § Le verre), sauf le « monde » de la scène
/// ([`super::Scene::end_world`]). Sans fond lisible (porte qui
/// ne le permet pas, moteur de repli), le panneau est dessiné opaque ([`Glass::opaque`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Glass {
    pub rect: Rect,
    pub radii: [f32; 4],
    /// Le voile posé sur le flou ; son alpha dit combien il couvre.
    pub tint: Color,
    /// Le flou voulu, en pixels d'interface (le plus fort de l'image l'emporte).
    pub blur: f32,
    /// Saturation du fond flouté (1 : telle quelle ; un peu plus fait « verre d'Apple »).
    pub saturation: f32,
    pub border: Option<Border>,
    /// L'opacité du panneau entier (fondu d'un calque) : 1 sauf pendant une transition.
    pub opacity: f32,
    /// Le relief du verre (réfraction du bord, liseré de lumière, ombre du biseau), de 0 (plat) à 1
    /// (celui du client Java, par défaut).
    pub relief: f32,
}

impl Glass {
    pub fn new(rect: Rect) -> Self {
        Self { rect, radii: [0.0; 4], tint: Color::argb(0x66181622), blur: 12.0, saturation: 1.25, border: None, opacity: 1.0, relief: 1.0 }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radii = [radius; 4];
        self
    }

    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }

    pub fn relief(mut self, relief: f32) -> Self {
        self.relief = relief;
        self
    }

    pub fn blur(mut self, blur: f32) -> Self {
        self.blur = blur;
        self
    }

    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.border = Some(Border { width, color });
        self
    }

    pub fn clamped_radii(&self) -> [f32; 4] {
        clamp_radii(self.radii, self.rect)
    }

    /// Le panneau quand le fond ne peut pas être lu : la teinte posée sur un fond sombre (ce que le
    /// flou d'un monde montre en moyenne sous un voile), presque opaque, pour que le texte clair
    /// posé dessus reste lisible sur n'importe quel monde et avec n'importe quelle teinte (une
    /// teinte blanche légère rendue opaque donnerait un panneau blanc).
    pub fn opaque(&self) -> Quad {
        const BASE: Color = Color::argb(0xFF16141F);
        let a = self.tint.a.clamp(0.0, 1.0);
        let over = |t: f32, b: f32| t * a + b * (1.0 - a);
        let opacity = self.opacity.clamp(0.0, 1.0);
        let color = Color { r: over(self.tint.r, BASE.r), g: over(self.tint.g, BASE.g), b: over(self.tint.b, BASE.b), a: 0.94 * opacity };
        let quad = Quad::new(self.rect, Fill::Solid(color)).radii(self.radii);
        match self.border {
            Some(border) => quad.border(border.width, border.color.with_alpha(border.color.a * opacity)),
            None => quad,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_verre_sans_fond_reste_lisible() {
        let glass = Glass::new(Rect::new(0.0, 0.0, 10.0, 10.0)).tint(Color::argb(0x20FFFFFF));
        let Fill::Solid(color) = glass.opaque().fill else { panic!() };
        assert!(color.a >= 0.9);
        assert!(color.r < 0.3 && color.g < 0.3, "un voile blanc léger reste un panneau sombre : {color:?}");
    }
}
