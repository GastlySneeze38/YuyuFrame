//! La géométrie : rectangles et rayons de coins, en pixels d'interface (origine en haut à gauche).
//!
//! C'est ici que viendront les points, tailles, marges et la transformation 2D (échelle, rotation)
//! des primitives.

/// Un rectangle : coin haut-gauche, largeur, hauteur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// L'intersection de deux rectangles (vide si elles ne se touchent pas).
    pub fn intersect(&self, other: &Rect) -> Rect {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = (self.x + self.w).min(other.x + other.w);
        let y1 = (self.y + self.h).min(other.y + other.h);
        Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
    }

    /// Le rectangle réduit de `by` de chaque côté.
    pub fn inset(&self, by: f32) -> Rect {
        Rect::new(self.x + by, self.y + by, (self.w - 2.0 * by).max(0.0), (self.h - 2.0 * by).max(0.0))
    }

    pub fn contains(&self, at: [f32; 2]) -> bool {
        at[0] >= self.x && at[1] >= self.y && at[0] < self.x + self.w && at[1] < self.y + self.h
    }
}

/// Des rayons de coins (haut-gauche, haut-droite, bas-droite, bas-gauche) bornés à la moitié du
/// petit côté de `rect` ; un rayon négatif ou non fini vaut zéro.
pub fn clamp_radii(radii: [f32; 4], rect: Rect) -> [f32; 4] {
    let max = (rect.w.min(rect.h) / 2.0).max(0.0);
    radii.map(|r| if r.is_finite() { r.clamp(0.0, max) } else { 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rayons_bornes_au_demi_petit_cote() {
        assert_eq!(clamp_radii([3.0, 50.0, -2.0, f32::NAN], Rect::new(0.0, 0.0, 40.0, 10.0)), [3.0, 5.0, 0.0, 0.0]);
    }

    #[test]
    fn intersection_vide_sans_contact() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert_eq!(a.intersect(&Rect::new(20.0, 0.0, 5.0, 5.0)).w, 0.0);
        assert_eq!(a.intersect(&Rect::new(5.0, 5.0, 10.0, 10.0)), Rect::new(5.0, 5.0, 5.0, 5.0));
    }
}
