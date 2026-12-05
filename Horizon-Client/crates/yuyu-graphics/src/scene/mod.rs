//! La scène : ce que le client veut voir à l'écran pour une image, indépendamment du moteur qui
//! le dessinera.
//!
//! Les coordonnées sont en **pixels d'interface** (ceux du `DrawContext` du jeu), origine en haut à
//! gauche ; la scène retient la taille de l'interface au moment où elle a été remplie, et chaque
//! moteur en déduit son échelle. Les primitives sont dessinées dans l'ordre où elles ont été
//! poussées : c'est l'ordre des calques.
//!
//! Le moteur GPU ne dessine pas forcément dans cet ordre-là : il range ensemble ce qui ne se
//! chevauche pas (bibliotheque-graphique.md § Le regroupement des dessins), et le résultat est le
//! même. Seuls les **calques** ([`Scene::push_layer`]) ont une règle à eux.
//!
//! Une primitive par fichier ([`primitive`] en tient la liste). Ce que portent les calques (opacité,
//! zoom, décalage) est dans [`layer`], le cache des vues qui ne changent pas dans [`cache`].

mod cache;
mod clip;
mod glass;
mod image;
mod layer;
mod primitive;
mod quad;
mod text;

pub use cache::SceneCache;
pub use clip::Clip;
pub use glass::Glass;
pub use image::{ImageQuad, NineSlice};
pub use layer::{Composed, LayerStack, LayerStyle};
pub use primitive::Primitive;
pub use quad::{Quad, Shape};
pub use text::TextRun;

use std::sync::Arc;

use crate::geometry::{clamp_radii, Rect};
use crate::paint::Color;
use crate::text::TextLayout;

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

    /// Un texte déjà mis en forme ([`crate::text::layout`]), son coin haut-gauche en `at`. Ses
    /// traits (soulignés, barrés) suivent, en rectangles.
    pub fn push_text(&mut self, at: [f32; 2], layout: &Arc<TextLayout>, color: Color) {
        self.push_run(at, layout, color, false);
    }

    /// Un texte avec son ombre : le même texte à `shadow`, décalé de `offset`, dessous (comme
    /// `drawTextShadowed` du client Java).
    pub fn push_text_shadowed(&mut self, at: [f32; 2], layout: &Arc<TextLayout>, color: Color, shadow: Color, offset: [f32; 2]) {
        self.push_run([at[0] + offset[0], at[1] + offset[1]], layout, shadow, true);
        self.push_run(at, layout, color, false);
    }

    fn push_run(&mut self, at: [f32; 2], layout: &Arc<TextLayout>, color: Color, single_color: bool) {
        if layout.glyphs.is_empty() || !at[0].is_finite() || !at[1].is_finite() || color.a <= 0.0 {
            return;
        }
        self.items.push(Primitive::Text(TextRun { at, color, layout: layout.clone(), single_color }));
        for stroke in &layout.strokes {
            let r = stroke.rect;
            let c = if single_color { color } else { stroke.color.unwrap_or(color) };
            self.push(Quad::new(Rect::new(at[0] + r.x, at[1] + r.y, r.w, r.h), crate::paint::Fill::Solid(c)));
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

    /// Ouvre un calque, jusqu'au [`Scene::pop_layer`] correspondant : une ligne de liste, une
    /// carte, une bulle, un menu. Le moteur GPU le place d'un bloc au-dessus de ce qu'il recouvre
    /// et le dessine en peu d'appels, quel que soit le nombre de ses éléments.
    ///
    /// **La règle d'un calque** : à l'intérieur, le verre passe en dessous, puis les quads, puis
    /// les images, et le texte au-dessus de tout ; deux éléments de même sorte gardent l'ordre où
    /// ils ont été poussés. C'est l'ordre naturel d'un élément d'interface (son fond, son icône, son
    /// libellé). Ce qui doit passer par-dessus le texte d'un calque (un surlignage posé sur un
    /// libellé) se pousse après le calque. Le moteur de repli dessine dans l'ordre poussé : un
    /// calque qui suit la règle se dessine pareil des deux côtés. Les calques imbriqués ne font
    /// qu'un avec celui qui les contient.
    pub fn push_layer(&mut self) {
        self.items.push(Primitive::LayerPush(LayerStyle::default()));
    }

    /// Un calque avec une opacité et une transformation ([`LayerStyle`]) : tout ce qu'il contient
    /// est estompé, zoomé et décalé avec lui (une modale qui entre, une bulle qui apparaît). Même
    /// règle d'ordre que [`Scene::push_layer`] ; les calques imbriqués composent leurs effets.
    ///
    /// Un texte zoomé est dessiné avec ses lettres à leur taille de repos, agrandies : un peu doux
    /// le temps de l'animation, net dès que le zoom revient à 1. Un zoom qui doit **durer** se fait
    /// en mettant le texte en forme à la bonne taille, pas par un calque.
    pub fn push_layer_styled(&mut self, style: LayerStyle) {
        self.items.push(Primitive::LayerPush(style));
    }

    pub fn pop_layer(&mut self) {
        self.items.push(Primitive::LayerPop);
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
    use crate::paint::Fill;

    #[test]
    fn une_primitive_vide_n_entre_pas() {
        let mut scene = Scene::new([320.0, 240.0]);
        scene.push(Quad::new(Rect::new(0.0, 0.0, 0.0, 10.0), Fill::Solid(Color::TRANSPARENT)));
        scene.push(Quad::new(Rect::new(f32::NAN, 0.0, 5.0, 10.0), Fill::Solid(Color::TRANSPARENT)));
        assert!(scene.is_empty());
    }
}
