//! Le texte : mise en forme par `cosmic-text`, lettres rendues par `swash`
//! (bibliotheque-graphique.md § Le texte).
//!
//! - **Les polices** sont les nôtres, embarquées (`fonts/`, licence OFL) : Geist pour le texte,
//!   Unbounded ExtraBold pour les grands titres (celle de l'agent Java). Aucune police du système :
//!   le rendu est le même partout, et rien n'est lu sur le disque du joueur.
//! - **La mise en forme** ([`layout`]) se fait en pixels d'interface et rend un [`TextLayout`] :
//!   les lettres placées, ligne par ligne. Elle coûte (forme des mots, retour à la ligne) : un
//!   écran garde ses `TextLayout` tant que le texte ne change pas, la scène n'en prend qu'un `Arc`.
//! - **Le rendu des lettres** ([`rasterize`]) se fait à la taille réelle en pixels de la cible,
//!   par le moteur GPU, qui les range dans son atlas. Le texte n'étant pas aligné sur une grille
//!   (pas de hinting), mettre en forme à une taille puis tout multiplier par l'échelle donne le même
//!   placement que mettre en forme à la taille finale.
//!
//! Les polices et le cache de `swash` sont partagés par tout le processus, derrière un verrou : la
//! mise en forme et le rendu se font sur le fil de rendu du jeu, jamais en même temps.

use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use cosmic_text::{Align, Attrs, Buffer, CacheKey, Family, FontSystem, LayoutGlyph, Metrics, Shaping, SwashCache, SwashImage, Weight, Wrap};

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

struct Fonts {
    system: FontSystem,
    // Le rendu des lettres ne sert qu'au moteur GPU, compilé seulement avec un wgpu.
    #[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
    swash: SwashCache,
    /// Le nom de famille et le poids de chaque [`Face`], lus dans les polices elles-mêmes.
    faces: [(String, Weight); 3],
}

static FONTS: LazyLock<Mutex<Fonts>> = LazyLock::new(|| Mutex::new(Fonts::load()));

const GEIST_REGULAR: &[u8] = include_bytes!("../fonts/Geist-Regular.ttf");
const GEIST_SEMIBOLD: &[u8] = include_bytes!("../fonts/Geist-SemiBold.ttf");
const UNBOUNDED_EXTRABOLD: &[u8] = include_bytes!("../fonts/Unbounded-ExtraBold.ttf");

impl Fonts {
    fn load() -> Self {
        // Une base vide : aucune police du système.
        let mut system = FontSystem::new_with_locale_and_db("fr-FR".into(), Default::default());
        let db = system.db_mut();
        for data in [GEIST_REGULAR, GEIST_SEMIBOLD, UNBOUNDED_EXTRABOLD] {
            db.load_font_data(data.to_vec());
        }
        // Le nom de famille et le poids tels que les polices les déclarent : c'est par eux que
        // `cosmic-text` les choisit.
        let find = |post_script: &str, family: &str, weight: Weight| -> (String, Weight) {
            db.faces()
                .find(|f| f.post_script_name == post_script)
                .map(|f| (f.families.first().map(|(name, _)| name.clone()).unwrap_or_else(|| family.to_string()), f.weight))
                .unwrap_or_else(|| (family.to_string(), weight))
        };
        let faces = [
            find("Geist-Regular", "Geist", Weight::NORMAL),
            find("Geist-SemiBold", "Geist", Weight::SEMIBOLD),
            find("Unbounded-ExtraBold", "Unbounded", Weight::EXTRA_BOLD),
        ];
        db.set_sans_serif_family(faces[0].0.clone());
        Self { system, swash: SwashCache::new(), faces }
    }
}

fn fonts() -> MutexGuard<'static, Fonts> {
    FONTS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Met `text` en forme. `max_width` : largeur où revenir à la ligne (et où aligner) ; `None` = une
/// ligne par paragraphe, aussi longue qu'il faut.
pub fn layout(text: &str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
    let size = if style.size.is_finite() && style.size > 0.0 { style.size } else { 1.0 };
    let line_height = size * if style.line_height.is_finite() && style.line_height > 0.0 { style.line_height } else { 1.3 };
    let max_width = max_width.filter(|w| w.is_finite() && *w > 0.0);

    let mut fonts = fonts();
    let Fonts { system, faces, .. } = &mut *fonts;
    let (family, weight) = &faces[match style.face {
        Face::Body => 0,
        Face::Strong => 1,
        Face::Display => 2,
    }];
    let attrs = Attrs::new().family(Family::Name(family)).weight(*weight);
    let align = match style.align {
        TextAlign::Left => None,
        TextAlign::Center => Some(Align::Center),
        TextAlign::Right => Some(Align::Right),
    };
    let mut buffer = Buffer::new(system, Metrics::new(size, line_height));
    let mut buffer = buffer.borrow_with(system);
    buffer.set_wrap(if max_width.is_some() { Wrap::WordOrGlyph } else { Wrap::None });
    buffer.set_size(max_width, None);
    buffer.set_text(text, &attrs, Shaping::Advanced, align);

    let mut glyphs = Vec::new();
    let mut lines = Vec::new();
    let (mut width, mut height) = (0.0f32, 0.0f32);
    for run in buffer.layout_runs() {
        let left = run.glyphs.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
        let left = if left.is_finite() { left } else { 0.0 };
        width = width.max(run.line_w);
        height = height.max(run.line_top + run.line_height);
        // `run.text` est le paragraphe entier : la ligne visuelle n'en est qu'une partie, celle
        // de ses lettres (indices d'octets dans le paragraphe).
        let start = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
        let end = run.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
        let text = run.text.get(start..end).unwrap_or_default();
        lines.push(TextLine { text: text.to_string(), x: left, top: run.line_top, width: run.line_w, height: run.line_height });
        glyphs.extend(run.glyphs.iter().map(|glyph| PlacedGlyph { glyph: glyph.clone(), baseline: run.line_y }));
    }
    // Aligné à gauche, la boîte est la largeur du texte ; centré ou à droite, c'est la largeur donnée
    // (les lettres y sont placées).
    let width = match (style.align, max_width) {
        (TextAlign::Left, Some(max)) => width.min(max),
        (_, Some(max)) => max,
        (_, None) => width,
    };
    TextLayout { size: [width, height], glyphs, lines, style: *style }
}

/// Une lettre rendue par `swash` à sa taille en pixels (celle de sa clé).
#[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
pub(crate) fn rasterize(key: CacheKey) -> Option<SwashImage> {
    let mut fonts = fonts();
    let Fonts { system, swash, .. } = &mut *fonts;
    swash.get_image_uncached(system, key)
}

/// Les mises en forme d'un écran, gardées d'une image à l'autre : un texte qui ne change pas n'est
/// mis en forme qu'une fois. Une entrée non demandée pendant [`TextCache::KEEP_FRAMES`] images est
/// oubliée ([`TextCache::end_frame`]).
#[derive(Default)]
pub struct TextCache {
    entries: std::collections::HashMap<CacheEntryKey, (Arc<TextLayout>, u64)>,
    frame: u64,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct CacheEntryKey {
    text: String,
    size: u32,
    line_height: u32,
    face: Face,
    align: TextAlign,
    width: Option<u32>,
}

impl TextCache {
    pub const KEEP_FRAMES: u64 = 120;

    pub fn get(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> Arc<TextLayout> {
        let key = CacheEntryKey {
            text: text.to_string(),
            size: style.size.to_bits(),
            line_height: style.line_height.to_bits(),
            face: style.face,
            align: style.align,
            // Au dixième de pixel : une largeur qui tremble d'un arrondi ne refait pas tout.
            width: max_width.map(|w| (w * 10.0).round() as u32),
        };
        let frame = self.frame;
        let entry = self.entries.entry(key).or_insert_with(|| (Arc::new(layout(text, style, max_width)), frame));
        entry.1 = frame;
        entry.0.clone()
    }

    /// À la fin de chaque image : oublie ce qui ne sert plus.
    pub fn end_frame(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        self.entries.retain(|_, (_, used)| frame - *used <= Self::KEEP_FRAMES);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Un texte à dessiner : sa mise en forme, son coin haut-gauche, sa couleur.
#[derive(Clone, Debug)]
pub struct TextRun {
    pub at: [f32; 2],
    pub color: crate::scene::Color,
    pub layout: Arc<TextLayout>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_polices_embarquees_sont_trouvees() {
        let fonts = fonts();
        assert_eq!(fonts.system.db().faces().count(), 3);
        assert!(fonts.faces[0].0.contains("Geist"), "{:?}", fonts.faces);
        assert!(fonts.faces[2].0.contains("Unbounded"), "{:?}", fonts.faces);
    }

    #[test]
    fn une_ligne_a_une_taille() {
        let layout = layout("Bonjour", &TextStyle::new(12.0, Face::Body), None);
        assert_eq!(layout.lines.len(), 1);
        assert!(layout.size[0] > 20.0 && layout.size[0] < 80.0, "{:?}", layout.size);
        assert!((layout.size[1] - 12.0 * 1.3).abs() < 0.01, "{:?}", layout.size);
        assert_eq!(layout.glyphs.len(), 7);
    }

    #[test]
    fn le_texte_revient_a_la_ligne_dans_sa_largeur() {
        let text = "Une phrase assez longue pour ne pas tenir sur une seule ligne de quatre-vingts pixels.";
        let layout = layout(text, &TextStyle::new(10.0, Face::Body), Some(80.0));
        assert!(layout.lines.len() > 3, "{}", layout.lines.len());
        assert!(layout.lines.iter().all(|l| l.width <= 80.0 + 0.5), "{:?}", layout.lines);
        assert!(layout.size[0] <= 80.0);
        // Chaque ligne porte son seul morceau du texte, et les morceaux le refont en entier (l'espace
        // où la ligne se coupe n'est à aucune des deux ; une ligne peut aussi se couper après un
        // trait d'union).
        let squeeze = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        let joined: String = layout.lines.iter().map(|l| squeeze(&l.text)).collect();
        assert_eq!(joined, squeeze(text));
    }

    #[test]
    fn accents_et_cyrillique_ont_des_lettres() {
        for text in ["Été, çà et là : œuvre", "Привет, мир", "Zażółć gęślą jaźń"] {
            let layout = layout(text, &TextStyle::new(12.0, Face::Body), None);
            // Une lettre sans police trouvée a l'identifiant 0 (la lettre « manquante »).
            assert!(layout.glyphs.iter().all(|g| g.glyph.glyph_id != 0), "{text}");
        }
    }

    #[test]
    fn une_lettre_se_rend() {
        let layout = layout("A", &TextStyle::new(16.0, Face::Strong), None);
        let physical = layout.glyphs[0].glyph.physical((0.0, layout.glyphs[0].baseline * 2.0), 2.0);
        let image = rasterize(physical.cache_key).expect("lettre rendue");
        assert!(image.placement.width > 10 && image.placement.height > 10, "{:?}", image.placement);
    }
}
