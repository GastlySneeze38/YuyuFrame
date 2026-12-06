//! Le texte : mise en forme par `cosmic-text`, lettres rendues par `swash`
//! (bibliotheque-graphique.md § Le texte).
//!
//! - **Les polices** (`fonts.rs`) sont les nôtres, embarquées (`fonts/`, licence OFL) : Geist pour
//!   le texte, Unbounded ExtraBold pour les grands titres (celle de l'agent Java). Une lettre
//!   qu'elles n'ont pas (chinois, japonais, coréen, émoji) est prise dans quelques polices du
//!   système, chargées seulement la première fois qu'il en faut une (`fallback.rs`).
//! - **La mise en forme** ([`layout`], [`layout_rich`], `shape.rs`) se fait en pixels d'interface et
//!   rend un [`TextLayout`] : les lettres placées, ligne par ligne, les traits (soulignés, barrés),
//!   les liens. Elle coûte (forme des mots, retour à la ligne) : un écran garde ses `TextLayout`
//!   ([`TextCache`]) tant que le texte ne change pas, la scène n'en prend qu'un `Arc`.
//! - **Le rendu des lettres** (`raster.rs`) se fait à la taille réelle en pixels de la cible, par
//!   le moteur GPU, qui les range dans son atlas ; une lettre en couleur (émoji) passe par l'atlas
//!   des images. Le texte n'étant pas aligné sur une grille (pas de hinting), mettre en forme à une
//!   taille puis tout multiplier par l'échelle donne le même placement que mettre en forme à la
//!   taille finale.

mod bitmap;
mod cache;
mod fallback;
mod fit;
mod outline;
mod fonts;
mod raster;
mod shape;

pub use bitmap::BitmapFont;
pub use cache::TextCache;
pub use fit::fit;
pub use outline::outline;
#[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(unused_imports))]
pub(crate) use raster::{rasterize, rasterize_many};
pub use shape::{layout, layout_rich};

pub use fonts::FontError;

/// Charge les polices maintenant (elles le sont sinon au premier texte mis en forme) : la porte qui
/// prépare le moteur à l'avance n'en laisse pas le coût à la première image.
pub fn warm_up() {
    drop(fonts::fonts());
}

/// Prend `data` (un fichier TTF ou OTF) comme police du rôle `face`, pour tout le processus : tous
/// les composants qui écrivent dans ce rôle la prennent à la mise en forme suivante. Par défaut, les
/// polices embarquées (Geist, Unbounded) ; [`reset_fonts`] y revient.
pub fn set_font(face: Face, data: Vec<u8>) -> Result<(), FontError> {
    fonts::fonts().set(face, data)?;
    fonts::changed();
    Ok(())
}

/// Revient aux polices embarquées pour les trois rôles (la police en image reste).
pub fn reset_fonts() {
    fonts::fonts().reset();
    fonts::changed();
}

/// Une police en image ([`BitmapFont`], celle du jeu) pour le texte courant : [`Face::Body`] et
/// [`Face::Strong`] (celle-ci en gras à la façon du jeu, la lettre redessinée une unité à droite) ;
/// les grands titres ([`Face::Display`]) gardent leur police. `None` : revenir aux polices
/// vectorielles. Le réglage « Police : Minecraft » du client Java (`UiFont.use`).
pub fn set_bitmap_font(font: Option<Arc<BitmapFont>>) {
    fonts::fonts().bitmap = font;
    fonts::changed();
}

/// La police en image du texte courant, s'il y en a une.
pub fn bitmap_font() -> Option<Arc<BitmapFont>> {
    fonts::fonts().bitmap.clone()
}

/// Un nombre qui change à chaque changement de police : une mise en forme gardée d'une génération
/// plus ancienne est à refaire ([`TextCache`] le fait seul).
pub fn fonts_generation() -> u64 {
    fonts::GENERATION.load(std::sync::atomic::Ordering::Relaxed)
}

use std::sync::Arc;

use cosmic_text::LayoutGlyph;

use crate::geometry::Rect;
use crate::paint::Color;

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

/// Un trait sur le texte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Decoration {
    #[default]
    None,
    Underline,
    Strikethrough,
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
    /// Au plus ce nombre de lignes, la dernière finie par « … » si le texte ne tient pas (0 : pas
    /// de limite). Ne sert qu'avec une largeur ; sans retour à la ligne, une seule ligne.
    pub max_lines: u16,
    /// Chiffres de même largeur (comptes à rebours, compteurs : rien ne tremble quand ils changent).
    pub tabular: bool,
    /// Espace ajoutée entre les lettres, en fraction de la taille (0,05 = 5 %).
    pub letter_spacing: f32,
    pub decoration: Decoration,
}

impl TextStyle {
    pub const fn new(size: f32, face: Face) -> Self {
        Self { size, line_height: 1.3, face, align: TextAlign::Left, max_lines: 0, tabular: false, letter_spacing: 0.0, decoration: Decoration::None }
    }

    pub const fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    pub const fn line_height(mut self, line_height: f32) -> Self {
        self.line_height = line_height;
        self
    }

    /// Au plus `lines` lignes, la dernière finie par « … » (`truncate` du client Java avec 1).
    pub const fn max_lines(mut self, lines: u16) -> Self {
        self.max_lines = lines;
        self
    }

    pub const fn tabular(mut self) -> Self {
        self.tabular = true;
        self
    }

    pub const fn letter_spacing(mut self, em: f32) -> Self {
        self.letter_spacing = em;
        self
    }

    pub const fn decoration(mut self, decoration: Decoration) -> Self {
        self.decoration = decoration;
        self
    }

    pub const fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

/// Un morceau de texte riche : son texte et ce qui le distingue du style de base.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Span {
    pub text: String,
    pub face: Option<Face>,
    pub color: Option<Color>,
    pub decoration: Option<Decoration>,
    /// Un lien : son numéro, rendu par [`TextLayout::link_at`] quand on clique dessus.
    pub link: Option<u32>,
}

impl Span {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }

    pub fn face(mut self, face: Face) -> Self {
        self.face = Some(face);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn decoration(mut self, decoration: Decoration) -> Self {
        self.decoration = Some(decoration);
        self
    }

    pub fn link(mut self, link: u32) -> Self {
        self.link = Some(link);
        self
    }
}

/// Une lettre placée : la lettre de `cosmic-text` et la ligne de base de sa ligne.
#[derive(Clone, Debug)]
pub struct PlacedGlyph {
    pub glyph: LayoutGlyph,
    /// Position verticale de la ligne de base, depuis le haut du texte.
    pub baseline: f32,
    /// La ligne de la lettre (dans [`TextLayout::lines`]).
    pub line: u32,
    /// Sa couleur à elle (texte riche) ; sinon celle du texte.
    pub color: Option<Color>,
    /// Le lien dont elle fait partie (texte riche).
    pub link: Option<u32>,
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

/// Un trait (souligné, barré), en pixels d'interface depuis le coin du texte. Il est poussé dans la
/// scène comme un rectangle, à la couleur du texte ou de son morceau.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStroke {
    pub rect: Rect,
    pub color: Option<Color>,
}

/// Un texte mis en forme, en pixels d'interface, origine en haut à gauche de sa boîte.
#[derive(Clone, Debug)]
pub struct TextLayout {
    /// Largeur et hauteur occupées.
    pub size: [f32; 2],
    pub glyphs: Vec<PlacedGlyph>,
    pub lines: Vec<TextLine>,
    pub strokes: Vec<TextStroke>,
    pub style: TextStyle,
    /// Le texte a été coupé (« … ») : il ne tenait pas dans ses lignes.
    pub truncated: bool,
    /// Mis en forme avec une police en image : la scène le pose en morceaux d'image
    /// ([`BitmapFont`]), pas en lettres rendues ; une lettre en gras a le poids `BOLD`.
    pub bitmap: Option<Arc<BitmapFont>>,
}

impl TextLayout {
    /// La lettre sous le point `at` (pixels d'interface depuis le coin du texte) : celle de la ligne
    /// sous le point dont la boîte le contient, sinon la plus proche de cette ligne.
    pub fn glyph_at(&self, at: [f32; 2]) -> Option<usize> {
        let line = self.lines.iter().position(|l| at[1] >= l.top && at[1] < l.top + l.height)? as u32;
        let mut best: Option<(usize, f32)> = None;
        for (i, g) in self.glyphs.iter().enumerate().filter(|(_, g)| g.line == line) {
            let (x0, x1) = (g.glyph.x, g.glyph.x + g.glyph.w);
            let distance = if at[0] < x0 { x0 - at[0] } else if at[0] > x1 { at[0] - x1 } else { 0.0 };
            if best.is_none_or(|(_, d)| distance < d) {
                best = Some((i, distance));
            }
        }
        best.map(|(i, _)| i)
    }

    /// Le lien sous le point `at` (pixels d'interface depuis le coin du texte), s'il y en a un.
    pub fn link_at(&self, at: [f32; 2]) -> Option<u32> {
        let line = self.lines.iter().position(|l| at[1] >= l.top && at[1] < l.top + l.height)? as u32;
        self.glyphs.iter().find(|g| g.line == line && at[0] >= g.glyph.x && at[0] < g.glyph.x + g.glyph.w).and_then(|g| g.link)
    }
}
