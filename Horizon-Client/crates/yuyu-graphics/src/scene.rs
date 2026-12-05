//! La scène : ce que le client veut voir à l'écran pour une image, indépendamment du moteur qui
//! le dessinera.
//!
//! Les coordonnées sont en **pixels d'interface** (ceux du `DrawContext` du jeu), origine en haut à
//! gauche ; la scène retient la taille de l'interface au moment où elle a été remplie, et chaque
//! moteur en déduit son échelle. Les primitives sont dessinées dans l'ordre où elles ont été
//! poussées : c'est l'ordre des calques.

use std::sync::Arc;

use crate::text::{TextLayout, TextRun};

/// Le nombre maximal d'arrêts d'un dégradé ; au-delà, les suivants sont ignorés.
pub const MAX_STOPS: usize = 8;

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

/// Un contour, dessiné à l'intérieur du rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub width: f32,
    pub color: Color,
}

/// Une ombre portée, comme `box-shadow` : décalage, flou, étalement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub offset: [f32; 2],
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
}

/// Un rectangle à coins arrondis : la primitive de base de l'interface.
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    pub rect: Rect,
    /// Un rayon par coin : haut-gauche, haut-droite, bas-droite, bas-gauche.
    pub radii: [f32; 4],
    pub fill: Fill,
    pub border: Option<Border>,
    pub shadow: Option<Shadow>,
}

impl Quad {
    pub fn new(rect: Rect, fill: Fill) -> Self {
        Self { rect, radii: [0.0; 4], fill, border: None, shadow: None }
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
        let max = (self.rect.w.min(self.rect.h) / 2.0).max(0.0);
        self.radii.map(|r| if r.is_finite() { r.clamp(0.0, max) } else { 0.0 })
    }
}

/// Une primitive de la scène.
#[derive(Clone, Debug)]
pub enum Primitive {
    Quad(Quad),
    Text(TextRun),
    /// Ce qui suit, jusqu'au [`Primitive::ClipPop`] correspondant, est découpé à ce rectangle
    /// (intersecté avec la découpe en cours).
    ClipPush(Rect),
    ClipPop,
}

/// Ce que le client veut voir pour une image.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    /// La taille de l'interface, en pixels d'interface, quand la scène a été remplie.
    size: [f32; 2],
    items: Vec<Primitive>,
}

impl Scene {
    pub fn new(size: [f32; 2]) -> Self {
        Self { size, items: Vec::new() }
    }

    pub fn size(&self) -> [f32; 2] {
        self.size
    }

    /// Vide la scène pour une nouvelle image, en gardant sa mémoire.
    pub fn reset(&mut self, size: [f32; 2]) {
        self.size = size;
        self.items.clear();
    }

    pub fn push(&mut self, quad: Quad) {
        if quad.rect.w > 0.0 && quad.rect.h > 0.0 && quad.rect.x.is_finite() && quad.rect.y.is_finite() {
            self.items.push(Primitive::Quad(quad));
        }
    }

    /// Un texte déjà mis en forme ([`crate::text::layout`]), son coin haut-gauche en `at`.
    pub fn push_text(&mut self, at: [f32; 2], layout: &Arc<TextLayout>, color: Color) {
        if !layout.glyphs.is_empty() && at[0].is_finite() && at[1].is_finite() && color.a > 0.0 {
            self.items.push(Primitive::Text(TextRun { at, color, layout: layout.clone() }));
        }
    }

    /// Découpe ce qui suit à `rect`, jusqu'au [`Scene::pop_clip`] correspondant.
    pub fn push_clip(&mut self, rect: Rect) {
        let rect = if rect.x.is_finite() && rect.y.is_finite() && rect.w.is_finite() && rect.h.is_finite() {
            Rect::new(rect.x, rect.y, rect.w.max(0.0), rect.h.max(0.0))
        } else {
            Rect::new(0.0, 0.0, 0.0, 0.0)
        };
        self.items.push(Primitive::ClipPush(rect));
    }

    pub fn pop_clip(&mut self) {
        self.items.push(Primitive::ClipPop);
    }

    /// Ajoute par-dessus les primitives d'une autre scène (de même taille d'interface).
    pub fn extend(&mut self, other: &Scene) {
        self.items.extend_from_slice(&other.items);
    }

    pub fn items(&self) -> &[Primitive] {
        &self.items
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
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
    fn arrets_bornes_croissants_et_limites() {
        let stops: Vec<(f32, Color)> = (0..12).map(|i| (1.0 - i as f32 * 0.1, Color::argb(0xFF000000 | i))).collect();
        let fill = Fill::Linear { angle: 0.0, stops };
        let out = fill.stops();
        assert_eq!(out.len(), MAX_STOPS);
        assert!(out.windows(2).all(|w| w[0].0 <= w[1].0), "{out:?}");
        assert_eq!(Fill::Solid(Color::argb(0xFF123456)).stops().len(), 1);
    }

    #[test]
    fn le_melange_ne_noircit_pas_vers_le_transparent() {
        let violet = Color::argb(0xFF8B5CF6);
        let mid = violet.mix(Color::TRANSPARENT, 0.5);
        assert!((mid.a - 0.5).abs() < 1e-6);
        assert!((mid.r - violet.r).abs() < 1e-6 && (mid.b - violet.b).abs() < 1e-6);
    }

    #[test]
    fn rayons_bornes_au_demi_petit_cote() {
        let quad = Quad::new(Rect::new(0.0, 0.0, 40.0, 10.0), Fill::Solid(Color::TRANSPARENT)).radii([3.0, 50.0, -2.0, f32::NAN]);
        assert_eq!(quad.clamped_radii(), [3.0, 5.0, 0.0, 0.0]);
    }

    #[test]
    fn une_primitive_vide_n_entre_pas() {
        let mut scene = Scene::new([320.0, 240.0]);
        scene.push(Quad::new(Rect::new(0.0, 0.0, 0.0, 10.0), Fill::Solid(Color::TRANSPARENT)));
        scene.push(Quad::new(Rect::new(f32::NAN, 0.0, 5.0, 10.0), Fill::Solid(Color::TRANSPARENT)));
        assert!(scene.is_empty());
    }
}
