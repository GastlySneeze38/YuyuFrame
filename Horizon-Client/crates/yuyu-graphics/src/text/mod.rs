//! Le texte : mise en forme par `cosmic-text`, lettres rendues par `swash`
//! (bibliotheque-graphique.md § Le texte).
//!
//! - **Les polices** (`fonts.rs`) sont les nôtres, embarquées (`fonts/`, licence OFL) : Geist pour
//!   le texte, Unbounded ExtraBold pour les grands titres (celle de l'agent Java). Aucune police du
//!   système : le rendu est le même partout, et rien n'est lu sur le disque du joueur.
//! - **La mise en forme** ([`layout`], `shape.rs`) se fait en pixels d'interface et rend un
//!   [`TextLayout`] : les lettres placées, ligne par ligne. Elle coûte (forme des mots, retour à la
//!   ligne) : un écran garde ses `TextLayout` ([`TextCache`]) tant que le texte ne change pas, la
//!   scène n'en prend qu'un `Arc`.
//! - **Le rendu des lettres** (`raster.rs`) se fait à la taille réelle en pixels de la cible, par
//!   le moteur GPU, qui les range dans son atlas. Le texte n'étant pas aligné sur une grille (pas de
//!   hinting), mettre en forme à une taille puis tout multiplier par l'échelle donne le même
//!   placement que mettre en forme à la taille finale.
//!
//! C'est ici que viendront le texte riche (plusieurs styles, « … ») et les lettres en couleur.

mod cache;
mod fonts;
mod raster;
mod shape;

pub use cache::TextCache;
#[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(unused_imports))]
pub(crate) use raster::{rasterize, rasterize_many};
pub use shape::layout;

/// Charge les polices maintenant (elles le sont sinon au premier texte mis en forme) : la porte qui
/// prépare le moteur à l'avance n'en laisse pas le coût à la première image.
pub fn warm_up() {
    drop(fonts::fonts());
}

use cosmic_text::LayoutGlyph;

/// Une police de la bibliothèque.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// Geist Regular : le texte courant.
    Body,
    /// Geist SemiBold : les libellés, les boutons.
    Strong,
    /// Unbounded ExtraBold : les grands titres.
    Display,
}

/// L'alignement des lignes dans la largeur donnée à la mise en forme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Comment mettre un texte en forme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// Taille de la police, en pixels d'interface.
    pub size: f32,
    /// Hauteur de ligne, en multiple de la taille.
    pub line_height: f32,
    pub face: Face,
    pub align: TextAlign,
}

impl TextStyle {
    pub const fn new(size: f32, face: Face) -> Self {
        Self { size, line_height: 1.3, face, align: TextAlign::Left }
    }

    pub const fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    pub const fn line_height(mut self, line_height: f32) -> Self {
        self.line_height = line_height;
        self
    }
}

/// Une lettre placée : la lettre de `cosmic-text` et la ligne de base de sa ligne.
#[derive(Clone, Debug)]
pub struct PlacedGlyph {
    pub glyph: LayoutGlyph,
    /// Position verticale de la ligne de base, depuis le haut du texte.
    pub baseline: f32,
}

/// Une ligne mise en forme, pour le moteur de repli (qui redessine le texte avec la police du jeu).
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    pub text: String,
    /// Bord gauche de la ligne, depuis le bord gauche du texte (non nul quand elle est centrée).
    pub x: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

/// Un texte mis en forme, en pixels d'interface, origine en haut à gauche de sa boîte.
#[derive(Clone, Debug)]
pub struct TextLayout {
    /// Largeur et hauteur occupées.
    pub size: [f32; 2],
    pub glyphs: Vec<PlacedGlyph>,
    pub lines: Vec<TextLine>,
    pub style: TextStyle,
}
