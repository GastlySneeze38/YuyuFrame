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
//! Une primitive par fichier (`primitive.rs` en tient la liste). Ce que portent les calques
//! (opacité, zoom, décalage) est dans `layer.rs` ([`LayerStyle`]), le cache des vues qui ne changent
//! pas dans `cache.rs` ([`SceneCache`]).

mod cache;
mod clip;
mod glass;
mod image;
mod layer;
mod path;
mod primitive;
mod quad;
mod text;

pub use cache::SceneCache;
pub use clip::Clip;
pub use glass::Glass;
pub use image::{ImageQuad, NineSlice};
pub use layer::{Composed, LayerStack, LayerStyle};
pub use path::{Cap, Join, Path, PathCmd, PathRun, PathStyle};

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
    /// Les zones de clic, dans l'ordre où elles ont été posées ([`Scene::push_hit`]).
    hits: Vec<Hit>,
    /// Pendant le remplissage : les découpes et les calques ouverts, pour placer les zones de clic
    /// comme le moteur placera ce qu'elles couvrent.
    open_clips: Vec<Rect>,
    open_layers: LayerStack,
}

/// Une zone de clic : un numéro choisi par le client, et ce qu'elle couvre à l'écran (découpe et
/// calque déjà appliqués).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub id: u64,
    pub rect: Rect,
}

impl Scene {
    pub fn new(size: [f32; 2]) -> Self {
        Self { size, ..Self::default() }
    }

    pub fn size(&self) -> [f32; 2] {
        self.size
    }

    /// Vide la scène pour une nouvelle image, en gardant sa mémoire.
    pub fn reset(&mut self, size: [f32; 2]) {
        self.size = size;
        self.items.clear();
        self.hits.clear();
        self.open_clips.clear();
        self.open_layers.clear();
    }

    /// Une zone de clic `id` sur `rect`, posée **dans l'ordre du dessin** : à un point, c'est la
    /// dernière posée qui l'emporte ([`Scene::hit_at`]), exactement comme le dernier dessiné est
    /// au-dessus. La découpe et le calque en cours s'y appliquent (une ligne d'une liste qui
    /// défile n'est cliquable que dans la liste, une modale qui entre est cliquable où on la voit).
    /// Plus besoin de tenir à part qui est au-dessus de qui (`UiHitTest`, `UiOverlayStack`).
    pub fn push_hit(&mut self, id: u64, rect: Rect) {
        let mut rect = self.open_layers.current().transform.rect(rect);
        if let Some(clip) = self.open_clips.last() {
            rect = rect.intersect(clip);
        }
        if rect.w > 0.0 && rect.h > 0.0 {
            self.hits.push(Hit { id, rect });
        }
    }

    /// La zone de clic au-dessus de toutes sous le point `at` (pixels d'interface).
    pub fn hit_at(&self, at: [f32; 2]) -> Option<u64> {
        self.hits.iter().rev().find(|h| h.rect.contains(at)).map(|h| h.id)
    }

    pub fn hits(&self) -> &[Hit] {
        &self.hits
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

    /// Un texte avec un contour (le titre « doublé » du client Java, `DisplayTitle`) : le tour de
    /// ses lettres tracé à `outline`, de `width` pixels d'interface, puis le texte par-dessus. Le
    /// contour est donné par [`crate::text::outline`] (à garder tant que le texte ne change pas).
    pub fn push_text_outlined(&mut self, at: [f32; 2], layout: &Arc<TextLayout>, color: Color, outline: &Arc<Path>, outline_color: Color, width: f32) {
        self.push_path(at, outline, PathStyle::stroke(width * 2.0).round(), outline_color);
        self.push_text(at, layout, color);
    }

    /// Un chemin, décalé de `at`, rempli ou tracé ([`PathStyle`]).
    pub fn push_path(&mut self, at: [f32; 2], path: &Arc<Path>, style: PathStyle, color: Color) {
        if path.commands().is_empty() || !at[0].is_finite() || !at[1].is_finite() || color.a <= 0.0 {
            return;
        }
        self.items.push(Primitive::Path(PathRun { path: path.clone(), at, style, color }));
    }

    fn push_run(&mut self, at: [f32; 2], layout: &Arc<TextLayout>, color: Color, single_color: bool) {
        if layout.glyphs.is_empty() || !at[0].is_finite() || !at[1].is_finite() || color.a <= 0.0 {
            return;
        }
        let run = TextRun { at, color, layout: layout.clone(), single_color };
        match &layout.bitmap {
            // Une police en image : des morceaux d'image, pas des lettres rendues.
            Some(font) => font.push_layout(self, at, layout, |g| run.color_of(g)),
            None => self.items.push(Primitive::Text(run)),
        }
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
        let clip = Clip { rect, radii: clamp_radii([radius; 4], rect) };
        let placed = self.open_layers.current().clip(&clip).rect;
        let placed = self.open_clips.last().map_or(placed, |outer| outer.intersect(&placed));
        self.open_clips.push(placed);
        self.items.push(Primitive::ClipPush(clip));
    }

    pub fn pop_clip(&mut self) {
        self.open_clips.pop();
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
        self.push_layer_styled(LayerStyle::default());
    }

    /// Un calque avec une opacité et une transformation ([`LayerStyle`]) : tout ce qu'il contient
    /// est estompé, zoomé et décalé avec lui (une modale qui entre, une bulle qui apparaît). Même
    /// règle d'ordre que [`Scene::push_layer`] ; les calques imbriqués composent leurs effets.
    ///
    /// Un texte zoomé est dessiné avec ses lettres à leur taille de repos, agrandies : un peu doux
    /// le temps de l'animation, net dès que le zoom revient à 1. Un zoom qui doit **durer** se fait
    /// en mettant le texte en forme à la bonne taille, pas par un calque.
    pub fn push_layer_styled(&mut self, style: LayerStyle) {
        self.open_layers.push(&style);
        self.items.push(Primitive::LayerPush(style));
    }

    pub fn pop_layer(&mut self) {
        self.open_layers.pop();
        self.items.push(Primitive::LayerPop);
    }

    /// Ce qui a été poussé jusqu'ici est **le monde** : un fond posé par le client (le panorama
    /// de l'écran-titre derrière un écran ouvert hors d'une partie, le `WorldBackdrop` du client
    /// Java), que le verre voit flouté derrière lui comme l'image du jeu. Le moteur GPU le dessine
    /// avant de flouter, puis le reste par-dessus. Une fois par scène, au début ; un second appel
    /// est sans effet. La porte doit donner pour fond la texture où elle dessine (c'est le cas de
    /// toutes les nôtres) ; le moteur de repli dessine le monde comme le reste.
    pub fn end_world(&mut self) {
        if !self.items.iter().any(|i| matches!(i, Primitive::WorldEnd)) {
            self.items.push(Primitive::WorldEnd);
        }
    }

    /// La place du marqueur du monde, s'il y en a un.
    pub fn world_end(&self) -> Option<usize> {
        self.items.iter().position(|i| matches!(i, Primitive::WorldEnd))
    }

    /// Ajoute par-dessus les primitives d'une autre scène (de même taille d'interface).
    pub fn extend(&mut self, other: &Scene) {
        self.items.extend_from_slice(&other.items);
        // Ses zones de clic, placées dans la découpe et le calque ouverts ici.
        for hit in &other.hits {
            self.push_hit(hit.id, hit.rect);
        }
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
    fn la_zone_de_clic_au_dessus_l_emporte() {
        let mut scene = Scene::new([320.0, 240.0]);
        scene.push_hit(1, Rect::new(0.0, 0.0, 200.0, 200.0));
        // Une liste découpée : sa ligne déborde, mais n'est cliquable que dans la liste.
        scene.push_clip(Rect::new(10.0, 10.0, 50.0, 50.0));
        scene.push_hit(2, Rect::new(10.0, 40.0, 50.0, 40.0));
        scene.pop_clip();
        // Une modale qui entre en glissant de 100 vers la droite.
        scene.push_layer_styled(LayerStyle::new().offset(100.0, 0.0));
        scene.push_hit(3, Rect::new(0.0, 100.0, 40.0, 40.0));
        scene.pop_layer();
        assert_eq!(scene.hit_at([20.0, 50.0]), Some(2));
        assert_eq!(scene.hit_at([20.0, 70.0]), Some(1), "la ligne est coupée par sa liste");
        assert_eq!(scene.hit_at([110.0, 110.0]), Some(3), "la modale est cliquable où on la voit");
        assert_eq!(scene.hit_at([10.0, 110.0]), Some(1));
        assert_eq!(scene.hit_at([300.0, 10.0]), None);
        scene.reset([320.0, 240.0]);
        assert_eq!(scene.hit_at([20.0, 50.0]), None);
    }

    #[test]
    fn une_primitive_vide_n_entre_pas() {
        let mut scene = Scene::new([320.0, 240.0]);
        scene.push(Quad::new(Rect::new(0.0, 0.0, 0.0, 10.0), Fill::Solid(Color::TRANSPARENT)));
        scene.push(Quad::new(Rect::new(f32::NAN, 0.0, 5.0, 10.0), Fill::Solid(Color::TRANSPARENT)));
        assert!(scene.is_empty());
    }
}
