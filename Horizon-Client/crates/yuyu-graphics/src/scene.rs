//! La scène : ce que le client veut voir à l'écran pour une image, indépendamment du moteur qui
//! le dessinera.
//!
//! Les coordonnées sont en **pixels d'interface** (ceux du `DrawContext` du jeu), origine en haut à
//! gauche ; la scène retient la taille de l'interface au moment où elle a été remplie, et chaque
//! moteur en déduit son échelle. Les primitives sont dessinées dans l'ordre où elles ont été
//! poussées : c'est l'ordre des calques.

use std::sync::Arc;

use crate::image::Image;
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
        clamp_radii(self.radii, self.rect)
    }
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
}

impl ImageQuad {
    pub fn new(rect: Rect, image: &Image) -> Self {
        Self { rect, image: image.clone(), radii: [0.0; 4], tint: Color::rgba(255, 255, 255, 255) }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radii = [radius; 4];
        self
    }

    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = tint;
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

/// Un panneau de verre dépoli : l'image du jeu derrière lui, floutée, teintée.
///
/// Le flou est **partagé** par tous les panneaux de l'image (une seule chaîne de flou, la plus
/// forte demandée) et ne voit que **l'image du jeu** : ce que la scène a dessiné avant le panneau
/// n'est pas flouté dessous (bibliotheque-graphique.md § Le verre). Sans fond lisible (porte qui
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
}

impl Glass {
    pub fn new(rect: Rect) -> Self {
        Self { rect, radii: [0.0; 4], tint: Color::argb(0x66181622), blur: 12.0, saturation: 1.25, border: None }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radii = [radius; 4];
        self
    }

    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = tint;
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
        let color = Color { r: over(self.tint.r, BASE.r), g: over(self.tint.g, BASE.g), b: over(self.tint.b, BASE.b), a: 0.94 };
        let quad = Quad::new(self.rect, Fill::Solid(color)).radii(self.radii);
        match self.border {
            Some(border) => quad.border(border.width, border.color),
            None => quad,
        }
    }
}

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

fn clamp_radii(radii: [f32; 4], rect: Rect) -> [f32; 4] {
    let max = (rect.w.min(rect.h) / 2.0).max(0.0);
    radii.map(|r| if r.is_finite() { r.clamp(0.0, max) } else { 0.0 })
}

/// Une primitive de la scène.
#[derive(Clone, Debug)]
pub enum Primitive {
    Quad(Quad),
    Text(TextRun),
    Image(ImageQuad),
    Glass(Glass),
    /// Ce qui suit, jusqu'au [`Primitive::ClipPop`] correspondant, est découpé à cette découpe
    /// (posée dans la découpe en cours, [`Clip::within`]).
    ClipPush(Clip),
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

    /// Une image ([`ImageQuad`]).
    pub fn push_image(&mut self, image: ImageQuad) {
        let r = image.rect;
        if r.w > 0.0 && r.h > 0.0 && r.x.is_finite() && r.y.is_finite() && image.tint.a > 0.0 {
            self.items.push(Primitive::Image(image));
        }
    }

    /// Un panneau de verre ([`Glass`]).
    pub fn push_glass(&mut self, glass: Glass) {
        let r = glass.rect;
        if r.w > 0.0 && r.h > 0.0 && r.x.is_finite() && r.y.is_finite() {
            self.items.push(Primitive::Glass(glass));
        }
    }

    /// Découpe ce qui suit à `rect`, jusqu'au [`Scene::pop_clip`] correspondant.
    pub fn push_clip(&mut self, rect: Rect) {
        self.push_clip_rounded(rect, 0.0);
    }

    /// Découpe ce qui suit à `rect` aux coins arrondis de `radius` (le moteur de repli découpe au
    /// rectangle, sans les coins).
    pub fn push_clip_rounded(&mut self, rect: Rect, radius: f32) {
        let rect = if rect.x.is_finite() && rect.y.is_finite() && rect.w.is_finite() && rect.h.is_finite() {
            Rect::new(rect.x, rect.y, rect.w.max(0.0), rect.h.max(0.0))
        } else {
            Rect::new(0.0, 0.0, 0.0, 0.0)
        };
        self.items.push(Primitive::ClipPush(Clip { rect, radii: clamp_radii([radius; 4], rect) }));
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

    #[test]
    fn une_decoupe_dans_une_autre() {
        let outer = Clip { rect: Rect::new(0.0, 0.0, 100.0, 100.0), radii: [10.0; 4] };
        let inner = Clip { rect: Rect::new(50.0, 50.0, 100.0, 20.0), radii: [30.0; 4] };
        let both = outer.within(&inner);
        assert_eq!(both.rect, Rect::new(50.0, 50.0, 50.0, 20.0));
        assert_eq!(both.radii, [10.0; 4], "coins de l'intérieure, bornés à la nouvelle taille");
        assert!(!Clip { rect: both.rect, radii: [0.0; 4] }.is_rounded());
    }

    #[test]
    fn le_verre_sans_fond_reste_lisible() {
        let glass = Glass::new(Rect::new(0.0, 0.0, 10.0, 10.0)).tint(Color::argb(0x20FFFFFF));
        let Fill::Solid(color) = glass.opaque().fill else { panic!() };
        assert!(color.a >= 0.9);
        assert!(color.r < 0.3 && color.g < 0.3, "un voile blanc léger reste un panneau sombre : {color:?}");
    }
}
