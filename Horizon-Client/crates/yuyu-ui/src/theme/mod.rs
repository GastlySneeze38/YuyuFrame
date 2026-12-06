//! `UiTheme` du client Java, porté réglage pour réglage, et l'échelle de l'interface (réglage du
//! joueur × taille de la fenêtre).
//!
//! - [`palette`] : les couleurs (sombre et claire), celles qui ne changent pas, les statuts ;
//! - [`tokens`] : niveaux de verre, espacements, rayons, tailles de texte, mouvement ;
//! - [`tooltip`] : la bulle d'aide du thème (le contexte la dessine par
//!   [`crate::UiState::tooltip_painter`], qu'un écran peut remplacer).
//!
//! **Tout réglage visuel vit ici** (règle du client Java depuis le 2026-11-17) : un écran ne
//! choisit jamais une couleur, un rayon ou une durée en dur. Un écran qui veut ses propres
//! couleurs passe ses palettes au thème ([`Theme::with_palettes`]).
//!
//! **Les unités.** Le client Java comptait en pixels de l'écran, déjà multipliés par son échelle
//! (`UiTheme.px`). Notre scène compte en pixels d'interface du jeu : [`Theme::px`] fait la
//! conversion (valeur du Java × échelle de l'interface ÷ échelle du jeu), si bien que les valeurs
//! du thème sont **celles du Java**, recopiées telles quelles.

pub mod palette;
pub mod tokens;
pub mod tooltip;

use yuyu_graphics::{Color, Glass, Rect, Shadow, TextStyle};

pub use palette::{fixed, status_color, Palette};
pub use tokens::{motion, radius, space, text, GlassLevel, GLASS_BLUR_PX};

/// Sombre ou clair.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

const REF_WIDTH: f32 = 1920.0;
const REF_HEIGHT: f32 = 1080.0;
const VIEWPORT_MIN: f32 = 0.65;
const VIEWPORT_MAX: f32 = 1.6;
const VIEWPORT_GROWTH: f32 = 0.5;

/// Le thème en cours : mode, palette, échelles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub mode: Mode,
    /// La palette du mode en cours (celle que lisent les composants).
    pub palette: Palette,
    /// Les palettes des deux modes, entre lesquelles [`Theme::set_mode`] choisit.
    dark: Palette,
    light: Palette,
    /// Le réglage « taille de l'interface » du joueur (1,18 par défaut, comme le client Java).
    user_scale: f32,
    /// Ce que la taille de la fenêtre y ajoute (0,65 à 1,6).
    viewport: f32,
    /// Pixels de l'écran par pixel d'interface du jeu.
    gui_scale: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::with_palettes(Palette::DARK, Palette::LIGHT)
    }
}

impl Theme {
    /// Un thème à ses propres couleurs, une palette par mode (sombre d'abord).
    pub fn with_palettes(dark: Palette, light: Palette) -> Self {
        Self { mode: Mode::Dark, palette: dark, dark, light, user_scale: 1.18, viewport: 1.0, gui_scale: 1.0 }
    }

    /// Un thème à une seule palette, la même dans les deux modes.
    pub fn with_palette(palette: Palette) -> Self {
        Self::with_palettes(palette, palette)
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.palette = if mode == Mode::Light { self.light } else { self.dark };
    }

    /// La palette d'un mode.
    pub fn palette_of(&self, mode: Mode) -> &Palette {
        if mode == Mode::Light { &self.light } else { &self.dark }
    }

    pub fn set_user_scale(&mut self, scale: f32) {
        if scale.is_finite() && scale > 0.0 {
            self.user_scale = scale;
        }
    }

    pub fn user_scale(&self) -> f32 {
        self.user_scale
    }

    /// La fenêtre : sa taille en pixels de l'écran, et l'échelle de l'interface du jeu (pixels de
    /// l'écran par pixel d'interface). Une fenêtre plus petite que 1920 × 1080 réduit l'interface
    /// d'autant ; plus grande, elle ne l'agrandit que de moitié (`UiTheme.setViewport`).
    pub fn set_viewport(&mut self, width: f32, height: f32, gui_scale: f32) {
        if gui_scale.is_finite() && gui_scale > 0.0 {
            self.gui_scale = gui_scale;
        }
        if !(width > 0.0 && height > 0.0) {
            return;
        }
        let ratio = (width / REF_WIDTH).min(height / REF_HEIGHT);
        let f = if ratio <= 1.0 { ratio } else { 1.0 + (ratio - 1.0) * VIEWPORT_GROWTH };
        self.viewport = (f.clamp(VIEWPORT_MIN, VIEWPORT_MAX) * 100.0).round() / 100.0;
    }

    /// L'échelle de l'interface du client (`UiTheme.UI_SCALE`).
    pub fn ui_scale(&self) -> f32 {
        self.user_scale * self.viewport
    }

    /// Une valeur du client Java (espacement, rayon, taille) en pixels d'interface de la scène.
    pub fn px(&self, v: f32) -> f32 {
        v * self.ui_scale() / self.gui_scale
    }

    /// Pixels de l'écran par pixel d'interface du jeu.
    pub fn gui_scale(&self) -> f32 {
        self.gui_scale
    }

    /// Un trait d'un pixel de l'écran (liserés, contours), en pixels d'interface.
    pub fn hairline(&self) -> f32 {
        1.0 / self.gui_scale
    }

    /// Une taille de texte du thème ([`text`]) en style de texte.
    pub fn text(&self, size: f32, face: yuyu_graphics::Face) -> TextStyle {
        TextStyle::new(self.px(size * text::REFERENCE_PX), face)
    }

    /// Un panneau de verre du niveau voulu, comme ceux du client Java : le voile du thème à la
    /// force du niveau, le flou du client, le relief.
    pub fn glass(&self, level: GlassLevel, rect: Rect) -> Glass {
        Glass::new(rect).tint(self.palette.glass_tint.with_alpha(level.strength())).blur(GLASS_BLUR_PX / self.gui_scale).relief(1.0)
    }

    /// Une ombre du thème : `color` (une des `shadow_*`), décalage et flou en pixels du Java.
    pub fn shadow(&self, color: Color, offset_y: f32, blur: f32) -> Shadow {
        Shadow { offset: [0.0, self.px(offset_y)], blur: self.px(blur), spread: 0.0, color }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_echelle_suit_la_fenetre_comme_en_java() {
        let mut theme = Theme::default();
        theme.set_viewport(1920.0, 1080.0, 2.0);
        assert!((theme.ui_scale() - 1.18).abs() < 1e-6);
        assert!((theme.px(10.0) - 5.9).abs() < 1e-5, "10 pixels du Java à l'échelle 1,18, interface du jeu à 2");
        theme.set_viewport(1280.0, 720.0, 2.0);
        assert!((theme.ui_scale() - 1.18 * 0.67).abs() < 1e-5);
        theme.set_viewport(3840.0, 2160.0, 2.0);
        assert!((theme.ui_scale() - 1.18 * 1.5).abs() < 1e-5, "plus grand : la moitié de l'écart");
        theme.set_viewport(800.0, 400.0, 2.0);
        assert!((theme.ui_scale() - 1.18 * 0.65).abs() < 1e-5, "jamais sous 0,65");
    }

    #[test]
    fn les_deux_palettes() {
        let mut theme = Theme::default();
        assert_eq!(theme.palette.accent, Color::rgba(104, 90, 214, 255));
        theme.set_mode(Mode::Light);
        assert_eq!(theme.palette.accent, Color::rgba(112, 94, 240, 255));
        assert_eq!(status_color("dnd"), fixed::STATUS_DND);
        assert_eq!(status_color("?"), fixed::STATUS_OFFLINE);
    }

    #[test]
    fn un_theme_a_ses_couleurs() {
        let vert = Color::rgba(40, 180, 90, 255);
        let mut theme = Theme::with_palettes(Palette::DARK.with_accent(vert), Palette::LIGHT);
        assert_eq!(theme.palette.accent, vert);
        assert_eq!(theme.palette.accent_dim.a, Palette::DARK.accent_dim.a, "l'atténué garde son opacité");
        theme.set_mode(Mode::Light);
        assert_eq!(theme.palette, Palette::LIGHT);
        theme.set_mode(Mode::Dark);
        assert_eq!(theme.palette.accent, vert, "on retrouve la palette sombre choisie");
        let seule = Theme::with_palette(Palette::LIGHT);
        assert_eq!(seule.palette_of(Mode::Dark), seule.palette_of(Mode::Light));
    }
}
