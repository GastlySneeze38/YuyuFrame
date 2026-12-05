//! Le remplissage : couleur unie ou dégradé.

use super::Color;

/// Le nombre maximal d'arrêts d'un dégradé ; au-delà, les suivants sont ignorés.
pub const MAX_STOPS: usize = 8;

/// Le remplissage d'un rectangle.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Solid(Color),
    /// Dégradé linéaire : `angle` en radians, 0 de gauche à droite, π/2 de haut en bas. Les
    /// arrêts vont de 0 à 1, dans l'ordre.
    Linear { angle: f32, stops: Vec<(f32, Color)> },
    /// Dégradé radial, du centre (0) aux bords (1).
    Radial { stops: Vec<(f32, Color)> },
}

impl Fill {
    /// Les arrêts, ramenés à au plus [`MAX_STOPS`], positions bornées et croissantes. Une couleur
    /// unie est un arrêt unique.
    pub fn stops(&self) -> Vec<(f32, Color)> {
        let raw: Vec<(f32, Color)> = match self {
            Fill::Solid(color) => vec![(0.0, *color)],
            Fill::Linear { stops, .. } | Fill::Radial { stops } => stops.clone(),
        };
        let mut out: Vec<(f32, Color)> = Vec::with_capacity(raw.len().min(MAX_STOPS));
        let mut last = 0.0f32;
        for (offset, color) in raw.into_iter().take(MAX_STOPS) {
            let offset = if offset.is_finite() { offset.clamp(last, 1.0) } else { last };
            out.push((offset, color));
            last = offset;
        }
        out
    }

    /// La couleur qui représente le remplissage quand le moteur ne sait pas dessiner de dégradé.
    pub fn average(&self) -> Color {
        let stops = self.stops();
        match stops.as_slice() {
            [] => Color::TRANSPARENT,
            [(_, only)] => *only,
            [(_, first), .., (_, last)] => first.mix(*last, 0.5),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrets_bornes_croissants_et_limites() {
        let stops: Vec<(f32, Color)> = (0..12).map(|i| (1.0 - i as f32 * 0.1, Color::argb(0xFF000000 | i))).collect();
        let fill = Fill::Linear { angle: 0.0, stops };
        let out = fill.stops();
        assert_eq!(out.len(), MAX_STOPS);
        assert!(out.windows(2).all(|w| w[0].0 <= w[1].0), "{out:?}");
        assert_eq!(Fill::Solid(Color::argb(0xFF123456)).stops().len(), 1);
    }
}
