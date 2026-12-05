//! La couleur.

/// Une couleur sRGB, alpha non prémultiplié, chaque composante de 0 à 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: a as f32 / 255.0 }
    }

    /// Depuis `0xAARRGGBB`, la forme du `DrawContext` du jeu.
    pub const fn argb(argb: u32) -> Self {
        Self::rgba((argb >> 16) as u8, (argb >> 8) as u8, argb as u8, (argb >> 24) as u8)
    }

    /// Vers `0xAARRGGBB`, composantes arrondies et bornées.
    pub fn to_argb(self) -> u32 {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        (c(self.a) << 24) | (c(self.r) << 16) | (c(self.g) << 8) | c(self.b)
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// Mélange linéaire (dans l'espace sRGB, comme l'interface du jeu), alpha prémultiplié pour ne
    /// pas noircir le passage vers une couleur transparente.
    pub fn mix(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let a = self.a + (other.a - self.a) * t;
        if a <= 0.0 {
            return Color::TRANSPARENT;
        }
        let channel = |x: f32, y: f32| (x * self.a + (y * other.a - x * self.a) * t) / a;
        Color { r: channel(self.r, other.r), g: channel(self.g, other.g), b: channel(self.b, other.b), a }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argb_aller_retour() {
        for argb in [0xFF8B5CF6u32, 0x00000000, 0x80FFFFFF, 0xF0181622] {
            assert_eq!(Color::argb(argb).to_argb(), argb);
        }
    }

    #[test]
    fn le_melange_ne_noircit_pas_vers_le_transparent() {
        let violet = Color::argb(0xFF8B5CF6);
        let mid = violet.mix(Color::TRANSPARENT, 0.5);
        assert!((mid.a - 0.5).abs() < 1e-6);
        assert!((mid.r - violet.r).abs() < 1e-6 && (mid.b - violet.b).abs() < 1e-6);
    }
}
