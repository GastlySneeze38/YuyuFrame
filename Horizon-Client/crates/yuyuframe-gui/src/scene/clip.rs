//! Les découpes.

use crate::geometry::{clamp_radii, Rect};

/// Une découpe : un rectangle, coins arrondis possibles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub rect: Rect,
    pub radii: [f32; 4],
}

impl Clip {
    /// La découpe `inner` posée dans celle-ci : rectangle intersecté ; les coins arrondis sont ceux
    /// de la découpe intérieure (l'intersection de deux rectangles arrondis n'en est pas un, et
    /// c'est presque toujours l'intérieure qui compte : une liste dans un panneau).
    pub fn within(&self, inner: &Clip) -> Clip {
        let rect = self.rect.intersect(&inner.rect);
        Clip { rect, radii: clamp_radii(inner.radii, rect) }
    }

    pub fn is_rounded(&self) -> bool {
        self.radii.iter().any(|r| *r > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_decoupe_dans_une_autre() {
        let outer = Clip { rect: Rect::new(0.0, 0.0, 100.0, 100.0), radii: [10.0; 4] };
        let inner = Clip { rect: Rect::new(50.0, 50.0, 100.0, 20.0), radii: [30.0; 4] };
        let both = outer.within(&inner);
        assert_eq!(both.rect, Rect::new(50.0, 50.0, 50.0, 20.0));
        assert_eq!(both.radii, [10.0; 4], "coins de l'intérieure, bornés à la nouvelle taille");
        assert!(!Clip { rect: both.rect, radii: [0.0; 4] }.is_rounded());
    }
}
