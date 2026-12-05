//! Les calques : ce qu'ils portent (opacité, zoom, décalage) et comment chaque primitive s'en
//! trouve changée.
//!
//! Un calque ne passe **pas** par une image intermédiaire : chaque primitive qu'il contient est
//! composée avec lui (géométrie zoomée et décalée, couleurs estompées), exactement comme le faisait
//! `UiLayerBackend` du client Java. C'est gratuit et ça suffit aux transitions (une modale qui entre,
//! une liste qui se déroule). La limite connue : pendant un fondu, ce qui se superpose dans le
//! calque se voit à travers (l'ombre d'une carte à demi effacée transparaît sous la carte).
//!
//! Les deux moteurs passent par la même pile ([`LayerStack`]) : ils ne peuvent pas diverger.

use std::borrow::Cow;

use super::{Clip, Glass, ImageQuad, Quad, Shape};
use crate::geometry::{clamp_radii, Transform};
use crate::paint::Color;

/// Ce que porte un calque : une opacité et une transformation, dans le repère du calque qui le
/// contient (comme `pushLayer(opacity, scale, pivotX, pivotY, dx, dy)` du client Java).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerStyle {
    pub opacity: f32,
    pub transform: Transform,
}

impl Default for LayerStyle {
    fn default() -> Self {
        Self { opacity: 1.0, transform: Transform::IDENTITY }
    }
}

impl LayerStyle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 1.0 };
        self
    }

    /// Zoom de `scale` autour de `pivot`, puis décalage de `offset` (pixels d'interface).
    pub fn zoom(mut self, scale: f32, pivot: [f32; 2], offset: [f32; 2]) -> Self {
        self.transform = Transform::zoom_around(scale, pivot, offset);
        self
    }

    /// Un simple décalage.
    pub fn offset(self, dx: f32, dy: f32) -> Self {
        self.zoom(1.0, [0.0, 0.0], [dx, dy])
    }

    pub fn is_identity(&self) -> bool {
        self.opacity == 1.0 && self.transform.is_identity()
    }
}

/// L'effet composé de tous les calques ouverts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Composed {
    pub transform: Transform,
    pub opacity: f32,
}

impl Composed {
    pub const NONE: Composed = Composed { transform: Transform::IDENTITY, opacity: 1.0 };

    pub fn is_identity(&self) -> bool {
        self.opacity == 1.0 && self.transform.is_identity()
    }

    pub fn color(&self, c: Color) -> Color {
        if self.opacity == 1.0 { c } else { c.with_alpha(c.a * self.opacity) }
    }

    pub fn quad<'a>(&self, quad: &'a Quad) -> Cow<'a, Quad> {
        if self.is_identity() {
            return Cow::Borrowed(quad);
        }
        let t = &self.transform;
        let mut out = quad.clone();
        out.rect = t.rect(quad.rect);
        out.radii = quad.clamped_radii().map(|r| t.length(r));
        if self.opacity != 1.0 {
            out.fill = quad.fill.faded(self.opacity);
        }
        match &mut out.shape {
            Shape::Rect | Shape::Diamond => {}
            Shape::Arc { thickness, .. } => *thickness = t.length(*thickness),
            Shape::Segment { from, to, width, .. } => {
                *from = t.point(*from);
                *to = t.point(*to);
                *width = t.length(*width);
            }
        }
        if let Some(b) = &mut out.border {
            b.width = t.length(b.width);
            b.color = self.color(b.color);
        }
        if let Some(s) = &mut out.shadow {
            s.offset = s.offset.map(|v| t.length(v));
            s.blur = t.length(s.blur);
            s.spread = t.length(s.spread);
            s.color = self.color(s.color);
        }
        Cow::Owned(out)
    }

    pub fn image<'a>(&self, image: &'a ImageQuad) -> Cow<'a, ImageQuad> {
        if self.is_identity() {
            return Cow::Borrowed(image);
        }
        let t = &self.transform;
        let mut out = image.clone();
        out.rect = t.rect(image.rect);
        out.radii = image.clamped_radii().map(|r| t.length(r));
        out.tint = self.color(image.tint);
        if let Some(slice) = &mut out.slice {
            slice.border = slice.border.map(|b| t.length(b));
        }
        Cow::Owned(out)
    }

    pub fn glass<'a>(&self, glass: &'a Glass) -> Cow<'a, Glass> {
        if self.is_identity() {
            return Cow::Borrowed(glass);
        }
        let t = &self.transform;
        let mut out = glass.clone();
        out.rect = t.rect(glass.rect);
        out.radii = glass.clamped_radii().map(|r| t.length(r));
        out.opacity = glass.opacity * self.opacity;
        if let Some(b) = &mut out.border {
            b.width = t.length(b.width);
        }
        Cow::Owned(out)
    }

    pub fn clip(&self, clip: &Clip) -> Clip {
        if self.transform.is_identity() {
            return *clip;
        }
        let rect = self.transform.rect(clip.rect);
        Clip { rect, radii: clamp_radii(clip.radii.map(|r| self.transform.length(r)), rect) }
    }
}

/// La pile des calques ouverts pendant le parcours d'une scène.
#[derive(Clone, Debug, Default)]
pub struct LayerStack {
    stack: Vec<Composed>,
}

impl LayerStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.stack.clear();
    }

    pub fn push(&mut self, style: &LayerStyle) {
        let outer = self.current();
        self.stack.push(Composed { transform: style.transform.then(outer.transform), opacity: style.opacity * outer.opacity });
    }

    pub fn pop(&mut self) {
        self.stack.pop();
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn current(&self) -> Composed {
        self.stack.last().copied().unwrap_or(Composed::NONE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect;
    use crate::paint::{Fill, Shadow};

    #[test]
    fn un_calque_zoome_et_estompe_un_quad() {
        let mut stack = LayerStack::new();
        stack.push(&LayerStyle::new().opacity(0.5).zoom(2.0, [0.0, 0.0], [10.0, 0.0]));
        let quad = Quad::new(Rect::new(1.0, 1.0, 10.0, 10.0), Fill::Solid(Color::argb(0xFFFFFFFF)))
            .radius(2.0)
            .border(1.0, Color::argb(0xFF000000))
            .shadow(Shadow { offset: [0.0, 2.0], blur: 4.0, spread: 0.0, color: Color::argb(0x80000000) });
        let out = stack.current().quad(&quad);
        assert_eq!(out.rect, Rect::new(12.0, 2.0, 20.0, 20.0));
        assert_eq!(out.radii, [4.0; 4]);
        assert_eq!(out.border.unwrap().width, 2.0);
        let s = out.shadow.unwrap();
        assert_eq!((s.offset, s.blur), ([0.0, 4.0], 8.0));
        assert!((s.color.a - 0.5 * 128.0 / 255.0).abs() < 1e-6);
        assert_eq!(out.fill, Fill::Solid(Color::argb(0xFFFFFFFF).with_alpha(0.5)));
    }

    #[test]
    fn les_calques_imbriques_se_composent() {
        let mut stack = LayerStack::new();
        stack.push(&LayerStyle::new().opacity(0.5).offset(10.0, 0.0));
        stack.push(&LayerStyle::new().opacity(0.5).zoom(2.0, [0.0, 0.0], [0.0, 0.0]));
        let c = stack.current();
        assert_eq!(c.opacity, 0.25);
        assert_eq!(c.transform.point([1.0, 1.0]), [12.0, 2.0]);
        stack.pop();
        assert_eq!(stack.current().opacity, 0.5);
        stack.pop();
        stack.pop();
        assert!(stack.current().is_identity(), "un retrait de trop ne casse rien");
    }

    #[test]
    fn sans_effet_rien_n_est_copie() {
        let quad = Quad::new(Rect::new(0.0, 0.0, 1.0, 1.0), Fill::Solid(Color::TRANSPARENT));
        assert!(matches!(Composed::NONE.quad(&quad), Cow::Borrowed(_)));
    }
}
