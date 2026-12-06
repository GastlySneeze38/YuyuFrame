//! Le remplissage : couleur unie ou dégradé.
//!
//! Les positions (`from`, `to`, `center`, `radius`) sont en **fractions du rectangle** de la forme
//! (0,0 en haut à gauche, 1,1 en bas à droite) : un dégradé suit sa forme quand elle bouge ou
//! grandit. Les couleurs se mélangent en sRGB, comme l'interface du client Java, et le moteur GPU
//! trame les dégradés d'un demi-niveau contre les paliers (`Dither` du client Java).

use super::Color;

/// Le nombre maximal d'arrêts d'un dégradé ; au-delà, les suivants sont ignorés.
pub const MAX_STOPS: usize = 8;

/// Le remplissage d'une forme.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Solid(Color),
    /// Dégradé linéaire : `angle` en radians, 0 de gauche à droite, π/2 de haut en bas. Les
    /// arrêts vont de 0 à 1, dans l'ordre.
    Linear { angle: f32, stops: Vec<(f32, Color)> },
    /// Dégradé linéaire d'un point à un autre (fractions du rectangle).
    LinearBetween { from: [f32; 2], to: [f32; 2], stops: Vec<(f32, Color)> },
    /// Dégradé radial, du centre (0) aux bords (1).
    Radial { stops: Vec<(f32, Color)> },
    /// Dégradé radial d'un centre et de rayons choisis (fractions du rectangle) : un halo placé
    /// dans un coin.
    RadialAt { center: [f32; 2], radius: [f32; 2], stops: Vec<(f32, Color)> },
    /// Dégradé conique (balayage) autour de `center`, qui part de `angle` (radians, 0 vers la
    /// droite, sens des aiguilles d'une montre) et fait un tour.
    Conic { center: [f32; 2], angle: f32, stops: Vec<(f32, Color)> },
    /// Une couleur par coin (haut-gauche, haut-droite, bas-droite, bas-gauche), mélangées entre
    /// elles (`drawGradientRect2D` du client Java).
    Corners([Color; 4]),
    /// Dégradé des bords vers l'intérieur : 0 dans le rectangle intérieur, 1 sur les bords, sur une
    /// bande de `band` (fractions de la largeur et de la hauteur, au plus 0,5), coins arrondis par
    /// la longueur. La vignette d'un écran ([`Fill::vignette`]) ; [`Fill::edges`] la donne en pixels.
    Edges { band: [f32; 2], stops: Vec<(f32, Color)> },
}

/// Le genre de dégradé, tel que le lit le shader des quads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
pub(crate) enum Mode {
    Linear = 0,
    Radial = 1,
    LinearBetween = 2,
    RadialAt = 3,
    Conic = 4,
    Corners = 5,
    Edges = 6,
}

impl Fill {
    /// Les arrêts, ramenés à au plus [`MAX_STOPS`], positions bornées et croissantes. Une couleur
    /// unie est un arrêt unique ; les quatre coins, quatre arrêts.
    pub fn stops(&self) -> Vec<(f32, Color)> {
        let raw: Vec<(f32, Color)> = match self {
            Fill::Solid(color) => vec![(0.0, *color)],
            Fill::Corners(colors) => return colors.iter().enumerate().map(|(i, c)| (i as f32 / 3.0, *c)).collect(),
            Fill::Linear { stops, .. } | Fill::LinearBetween { stops, .. } | Fill::Radial { stops } | Fill::RadialAt { stops, .. } | Fill::Conic { stops, .. } | Fill::Edges { stops, .. } => stops.clone(),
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

    /// Le genre et sa géométrie (quatre nombres : points, centre et rayons, ou angle).
    #[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
    pub(crate) fn geometry(&self) -> (Mode, [f32; 4]) {
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        match self {
            Fill::Solid(_) => (Mode::Linear, [0.0; 4]),
            Fill::Linear { angle, .. } => (Mode::Linear, [finite(*angle), 0.0, 0.0, 0.0]),
            Fill::Radial { .. } => (Mode::Radial, [0.0; 4]),
            Fill::LinearBetween { from, to, .. } => (Mode::LinearBetween, [from[0], from[1], to[0], to[1]].map(finite)),
            Fill::RadialAt { center, radius, .. } => (Mode::RadialAt, [center[0], center[1], radius[0].max(0.0001), radius[1].max(0.0001)].map(finite)),
            Fill::Conic { center, angle, .. } => (Mode::Conic, [center[0], center[1], *angle, 0.0].map(finite)),
            Fill::Corners(_) => (Mode::Corners, [0.0; 4]),
            Fill::Edges { band, .. } => (Mode::Edges, [band[0].clamp(0.0001, 0.5), band[1].clamp(0.0001, 0.5), 0.0, 0.0].map(finite)),
        }
    }

    /// Le dégradé des bords d'un rectangle de `size` sur `band` pixels (le même sur les deux axes,
    /// borné à la moitié de chacun).
    pub fn edges(size: [f32; 2], band: f32, stops: Vec<(f32, Color)>) -> Fill {
        let frac = |side: f32| if side > 0.0 { (band / side).clamp(0.0001, 0.5) } else { 0.5 };
        Fill::Edges { band: [frac(size[0]), frac(size[1])], stops }
    }

    /// La vignette d'un écran de `size` : transparente au centre, `edge` sur les bords, sur `band`
    /// pixels, en courbe douce (`smootherstep`, comme `drawEdgeVignette` du client Java).
    pub fn vignette(size: [f32; 2], band: f32, edge: Color) -> Fill {
        let stops = (0..MAX_STOPS)
            .map(|i| {
                let t = i as f32 / (MAX_STOPS - 1) as f32;
                // `t` va de l'intérieur (0) au bord (1) ; l'opacité suit 1 - smootherstep(1 - t).
                let s = 1.0 - t;
                let eased = s * s * s * (s * (s * 6.0 - 15.0) + 10.0);
                (t, edge.with_alpha(edge.a * (1.0 - eased)))
            })
            .collect();
        Fill::edges(size, band, stops)
    }

    /// Le même remplissage, chaque couleur estompée de `opacity` (un calque qui s'efface).
    pub fn faded(&self, opacity: f32) -> Fill {
        let mut out = self.clone();
        out.for_each_color(|c| c.a *= opacity);
        out
    }

    /// Chaque couleur du remplissage.
    pub(crate) fn for_each_color(&mut self, mut f: impl FnMut(&mut Color)) {
        match self {
            Fill::Solid(color) => f(color),
            Fill::Corners(colors) => colors.iter_mut().for_each(f),
            Fill::Linear { stops, .. } | Fill::LinearBetween { stops, .. } | Fill::Radial { stops } | Fill::RadialAt { stops, .. } | Fill::Conic { stops, .. } | Fill::Edges { stops, .. } => {
                stops.iter_mut().for_each(|(_, c)| f(c))
            }
        }
    }

    /// La couleur qui représente le remplissage quand le moteur ne sait pas dessiner de dégradé.
    pub fn average(&self) -> Color {
        if let Fill::Corners([a, b, c, d]) = self {
            return a.mix(*c, 0.5).mix(b.mix(*d, 0.5), 0.5);
        }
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

    #[test]
    fn les_quatre_coins_sont_quatre_arrets_et_s_estompent() {
        let fill = Fill::Corners([Color::argb(0xFFFF0000), Color::argb(0xFF00FF00), Color::argb(0xFF0000FF), Color::argb(0xFFFFFFFF)]);
        assert_eq!(fill.stops().len(), 4);
        let Fill::Corners(faded) = fill.faded(0.5) else { panic!() };
        assert!(faded.iter().all(|c| c.a == 0.5));
        assert_eq!(fill.geometry().0, Mode::Corners);
    }

    #[test]
    fn la_vignette_est_transparente_dedans_et_pleine_au_bord() {
        let edge = Color::argb(0xC0000000);
        let fill = Fill::vignette([400.0, 200.0], 50.0, edge);
        let stops = fill.stops();
        assert_eq!(stops.len(), MAX_STOPS);
        assert!(stops[0].1.a < 0.001);
        assert!((stops[MAX_STOPS - 1].1.a - edge.a).abs() < 0.001);
        let (mode, g) = fill.geometry();
        assert_eq!(mode, Mode::Edges);
        assert!((g[0] - 0.125).abs() < 1e-6 && (g[1] - 0.25).abs() < 1e-6, "{g:?}");
        // Bande plus large que la moitié : bornée.
        let Fill::Edges { band, .. } = Fill::edges([100.0, 10.0], 50.0, vec![]) else { panic!() };
        assert_eq!(band, [0.5, 0.5]);
    }
}
