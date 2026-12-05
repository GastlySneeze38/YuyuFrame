//! La mise en page : un arbre de boîtes placées par Taffy (flexbox et grille, comme le CSS), dont
//! les feuilles de texte se mesurent avec notre mise en forme.
//!
//! C'est le pendant de `UiLayout` de l'agent Java (déjà sur Taffy, dans `content-core`) : un écran
//! décrit ses boîtes une fois, [`Layout::compute`] les place pour la taille de l'interface, puis
//! [`Layout::rect`] donne le rectangle de chacune en pixels d'interface, prêt à dessiner.
//!
//! Les styles sont ceux de Taffy (`taffy::Style`, réexporté) ; [`style`] en donne des raccourcis
//! pour les cas courants.

pub use taffy;
use taffy::prelude::*;

use crate::scene::Rect;
use crate::text::{TextCache, TextStyle};

/// Ce qu'une feuille sait mesurer.
#[derive(Clone, Debug)]
enum Leaf {
    Text { text: String, style: TextStyle },
}

/// Un arbre de boîtes.
pub struct Layout {
    tree: TaffyTree<Leaf>,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new()
    }
}

impl Layout {
    pub fn new() -> Self {
        Self { tree: TaffyTree::new() }
    }

    /// Une boîte et ses enfants.
    pub fn node(&mut self, style: Style, children: &[NodeId]) -> NodeId {
        self.tree.new_with_children(style, children).expect("boîte de mise en page")
    }

    /// Une boîte sans enfant, de la taille que son style lui donne.
    pub fn leaf(&mut self, style: Style) -> NodeId {
        self.tree.new_leaf(style).expect("boîte de mise en page")
    }

    /// Une boîte de texte : sa taille est celle du texte mis en forme dans la largeur qu'on lui
    /// laisse (il revient à la ligne).
    pub fn text(&mut self, style: Style, text: &str, text_style: TextStyle) -> NodeId {
        self.tree.new_leaf_with_context(style, Leaf::Text { text: text.to_string(), style: text_style }).expect("boîte de texte")
    }

    /// Place l'arbre de `root` dans `size` (pixels d'interface). Les mises en forme de la mesure
    /// passent par `texts`, qui les garde pour le dessin.
    pub fn compute(&mut self, root: NodeId, size: [f32; 2], texts: &mut TextCache) {
        let available = Size { width: AvailableSpace::Definite(size[0]), height: AvailableSpace::Definite(size[1]) };
        let result = self.tree.compute_layout_with_measure(root, available, |input, _node, context, _style| {
            let known = input.known_dimensions;
            let Some(Leaf::Text { text, style }) = context else {
                return taffy::LayoutOutput::from_outer_size(Size { width: known.width.unwrap_or(0.0), height: known.height.unwrap_or(0.0) });
            };
            // La largeur où revenir à la ligne : celle imposée, sinon la place disponible ; pour
            // la plus petite largeur possible, un pixel (le mot le plus long, ou la lettre).
            let width = known.width.or(match input.available_space.width {
                AvailableSpace::Definite(w) => Some(w),
                AvailableSpace::MinContent => Some(1.0),
                AvailableSpace::MaxContent => None,
            });
            let laid = texts.get(text, style, width);
            taffy::LayoutOutput::from_outer_size(Size {
                width: known.width.unwrap_or(laid.size[0].ceil()),
                height: known.height.unwrap_or(laid.size[1].ceil()),
            })
        });
        if let Err(e) = result {
            debug_assert!(false, "mise en page : {e:?}");
        }
    }

    /// Le rectangle d'une boîte, en pixels d'interface depuis le coin de l'interface.
    pub fn rect(&self, node: NodeId) -> Rect {
        let mut at = [0.0f32; 2];
        let mut size = [0.0f32; 2];
        let mut current = Some(node);
        let mut first = true;
        while let Some(id) = current {
            if let Ok(layout) = self.tree.layout(id) {
                at[0] += layout.location.x;
                at[1] += layout.location.y;
                if first {
                    size = [layout.size.width, layout.size.height];
                    first = false;
                }
            }
            current = self.tree.parent(id);
        }
        Rect::new(at[0], at[1], size[0], size[1])
    }

    /// Le texte d'une boîte de texte, mis en forme dans sa largeur placée.
    pub fn text_of(&self, node: NodeId, texts: &mut TextCache) -> Option<std::sync::Arc<crate::text::TextLayout>> {
        let Some(Leaf::Text { text, style }) = self.tree.get_node_context(node) else { return None };
        let width = self.tree.layout(node).ok()?.size.width;
        Some(texts.get(text, style, Some(width.max(1.0))))
    }
}

/// Des raccourcis pour les styles de Taffy.
pub mod style {
    use taffy::prelude::*;

    /// Une colonne : enfants de haut en bas, espacés de `gap`.
    pub fn column(gap: f32) -> Style {
        Style { display: Display::Flex, flex_direction: FlexDirection::Column, gap: Size { width: length(gap), height: length(gap) }, ..Default::default() }
    }

    /// Une rangée : enfants de gauche à droite, espacés de `gap`, centrés verticalement.
    pub fn row(gap: f32) -> Style {
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::CENTER),
            gap: Size { width: length(gap), height: length(gap) },
            ..Default::default()
        }
    }

    /// Prend la place qui reste (dans le sens de son parent), sans imposer de taille minimale.
    pub fn grow(mut style: Style) -> Style {
        style.flex_grow = 1.0;
        style.flex_shrink = 1.0;
        style.flex_basis = length(0.0);
        style.min_size = Size { width: length(0.0), height: length(0.0) };
        style
    }

    pub fn padding(mut style: Style, all: f32) -> Style {
        style.padding = Rect { left: length(all), right: length(all), top: length(all), bottom: length(all) };
        style
    }

    /// Une taille fixe.
    pub fn sized(w: f32, h: f32) -> Style {
        Style { size: Size { width: length(w), height: length(h) }, flex_shrink: 0.0, ..Default::default() }
    }

    /// Une hauteur fixe, la largeur venant du parent.
    pub fn height(h: f32) -> Style {
        Style { size: Size { width: auto(), height: length(h) }, flex_shrink: 0.0, ..Default::default() }
    }

    /// Le style par défaut d'une boîte de texte qui peut rétrécir dans sa rangée.
    pub fn text() -> Style {
        Style { min_size: Size { width: length(0.0), height: auto() }, flex_shrink: 1.0, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::style::*;
    use super::*;
    use crate::text::Face;

    #[test]
    fn une_colonne_place_ses_enfants() {
        let mut layout = Layout::new();
        let mut texts = TextCache::default();
        let a = layout.leaf(sized(50.0, 10.0));
        let b = layout.leaf(sized(30.0, 20.0));
        let root = layout.node(padding(column(5.0), 4.0), &[a, b]);
        layout.compute(root, [200.0, 100.0], &mut texts);
        assert_eq!(layout.rect(a), Rect::new(4.0, 4.0, 50.0, 10.0));
        assert_eq!(layout.rect(b), Rect::new(4.0, 19.0, 30.0, 20.0));
    }

    #[test]
    fn un_texte_revient_a_la_ligne_dans_sa_colonne() {
        let mut layout = Layout::new();
        let mut texts = TextCache::default();
        let long = "Un texte assez long pour revenir à la ligne dans une colonne étroite de l'écran.";
        let text = layout.text(text(), long, TextStyle::new(10.0, Face::Body));
        let column = layout.node(Style { size: Size { width: length(90.0), height: auto() }, ..column(0.0) }, &[text]);
        let root = layout.node(row(0.0), &[column]);
        layout.compute(root, [400.0, 300.0], &mut texts);
        let rect = layout.rect(text);
        assert!(rect.w <= 90.0, "{rect:?}");
        assert!(rect.h > 3.0 * 13.0 - 0.5, "plusieurs lignes : {rect:?}");
        let laid = layout.text_of(text, &mut texts).unwrap();
        assert!(laid.lines.len() >= 3);
    }

    #[test]
    fn grow_prend_la_place_qui_reste() {
        let mut layout = Layout::new();
        let mut texts = TextCache::default();
        let fixed = layout.leaf(sized(40.0, 10.0));
        let rest = layout.leaf(grow(Style::default()));
        let root = layout.node(Style { size: Size { width: length(200.0), height: length(10.0) }, ..row(10.0) }, &[fixed, rest]);
        layout.compute(root, [300.0, 100.0], &mut texts);
        assert_eq!(layout.rect(rest).w, 150.0);
    }
}
