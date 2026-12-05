//! La géométrie : rectangles et rayons de coins, en pixels d'interface (origine en haut à gauche).
//!
//! C'est ici que viendront les points, tailles, marges et la transformation 2D (échelle, rotation)
//! des primitives.

/// Un rectangle : coin haut-gauche, largeur, hauteur.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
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

/// Une transformation d'interface : un zoom uniforme puis un décalage, `p' = scale·p + offset`
/// (pixels d'interface). C'est ce que portent les calques ([`crate::scene::LayerStyle`]) : de quoi
/// faire entrer une modale, une bulle, une liste en zoomant et en glissant. Pas de rotation : aucun
/// écran de l'interface n'en a besoin, et un rectangle tourné ne serait plus un rectangle pour la
/// découpe et le regroupement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub scale: f32,
    pub offset: [f32; 2],
}

impl Transform {
    pub const IDENTITY: Transform = Transform { scale: 1.0, offset: [0.0, 0.0] };

    /// Un zoom de `scale` autour de `pivot`, puis un décalage de `offset`.
    pub fn zoom_around(scale: f32, pivot: [f32; 2], offset: [f32; 2]) -> Transform {
        let scale = if scale.is_finite() { scale.max(0.0) } else { 1.0 };
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        Transform {
            scale,
            offset: [finite(pivot[0] * (1.0 - scale) + offset[0]), finite(pivot[1] * (1.0 - scale) + offset[1])],
        }
    }

    /// Cette transformation, puis `outer` : celle d'un calque posé dans un autre.
    pub fn then(self, outer: Transform) -> Transform {
        Transform {
            scale: self.scale * outer.scale,
            offset: [self.offset[0] * outer.scale + outer.offset[0], self.offset[1] * outer.scale + outer.offset[1]],
        }
    }

    pub fn is_identity(&self) -> bool {
        self.scale == 1.0 && self.offset == [0.0, 0.0]
    }

    /// Le zoom est-il de 1 (seulement un décalage) ?
    pub fn is_translation(&self) -> bool {
        (self.scale - 1.0).abs() < 1e-5
    }

    pub fn point(&self, p: [f32; 2]) -> [f32; 2] {
        [p[0] * self.scale + self.offset[0], p[1] * self.scale + self.offset[1]]
    }

    pub fn rect(&self, r: Rect) -> Rect {
        let [x, y] = self.point([r.x, r.y]);
        Rect::new(x, y, r.w * self.scale, r.h * self.scale)
    }

    /// Une longueur (rayon, épaisseur, flou).
    pub fn length(&self, v: f32) -> f32 {
        v * self.scale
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
    fn un_zoom_autour_du_centre_garde_le_centre() {
        let t = Transform::zoom_around(0.5, [50.0, 50.0], [0.0, 10.0]);
        assert_eq!(t.point([50.0, 50.0]), [50.0, 60.0]);
        assert_eq!(t.rect(Rect::new(0.0, 0.0, 100.0, 100.0)), Rect::new(25.0, 35.0, 50.0, 50.0));
    }

    #[test]
    fn deux_calques_se_composent() {
        let inner = Transform::zoom_around(2.0, [0.0, 0.0], [1.0, 0.0]);
        let outer = Transform::zoom_around(0.5, [0.0, 0.0], [0.0, 4.0]);
        let p = [3.0, 5.0];
        assert_eq!(inner.then(outer).point(p), outer.point(inner.point(p)));
    }

    #[test]
    fn intersection_vide_sans_contact() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert_eq!(a.intersect(&Rect::new(20.0, 0.0, 5.0, 5.0)).w, 0.0);
        assert_eq!(a.intersect(&Rect::new(5.0, 5.0, 10.0, 10.0)), Rect::new(5.0, 5.0, 5.0, 5.0));
    }
}
