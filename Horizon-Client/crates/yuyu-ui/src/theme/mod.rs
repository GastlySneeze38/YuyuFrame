//! Le thème : **tout** ce qui fait l'aspect de l'interface, et rien que ça. Les composants n'ont
//! aucune couleur, mesure, durée ni effet en dur : ils lisent le thème. Une interface a son
//! identité en se donnant un thème ; la bibliothèque n'en impose pas.
//!
//! - [`palette`] : les couleurs (sombre et claire), celles qui ne changent pas, les statuts ;
//! - [`tokens`] : les mesures ([`Metrics`] : rayons, tailles de texte, densité), le mouvement
//!   ([`Motion`]), les effets ([`Effects`] : verre ou aplat, liseré, ombres, halo, onde) ;
//! - [`tooltip`] : la bulle d'aide par défaut (le contexte la dessine par
//!   [`crate::UiState::tooltip_painter`], qu'un écran peut remplacer).
//!
//! Le thème par défaut est **neutre** : palette à l'accent bleu, aplats ([`Effects::FLAT`]),
//! mesures et mouvement du client Java. Un thème se compose :
//!
//! ```text
//! Theme::with_palettes(sombre, claire).effects(Effects::GLASS).metrics(Metrics { density: 0.9, ..Default::default() })
//! ```
//!
//! **Les unités.** Les mesures sont en pixels du client Java, qui comptait en pixels de l'écran
//! déjà multipliés par son échelle (`UiTheme.px`). Notre scène compte en pixels d'interface du
//! jeu : [`Theme::px`] fait la conversion (valeur × échelle de l'interface ÷ échelle du jeu).

pub mod palette;
pub mod tokens;
pub mod tooltip;

use yuyu_graphics::{Color, Face, Glass, Rect, Shadow, TextStyle};

pub use palette::{fixed, status_color, Palette};
pub use tokens::{motion, radius, space, text, Effects, GlassLevel, GlassStrengths, Metrics, Motion, Radii, Radius, Text, TextSizes};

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

/// Le thème en cours : mode, palette, mesures, mouvement, effets, échelles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub mode: Mode,
    /// La palette du mode en cours (celle que lisent les composants).
    pub palette: Palette,
    /// Les palettes des deux modes, entre lesquelles [`Theme::set_mode`] choisit.
    dark: Palette,
    light: Palette,
    pub metrics: Metrics,
    pub motion: Motion,
    pub effects: Effects,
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
    /// Un thème à ses propres couleurs, une palette par mode (sombre d'abord) ; le reste par
    /// défaut.
    pub fn with_palettes(dark: Palette, light: Palette) -> Self {
        Self {
            mode: Mode::Dark,
            palette: dark,
            dark,
            light,
            metrics: Metrics::default(),
            motion: Motion::default(),
            effects: Effects::default(),
            user_scale: 1.18,
            viewport: 1.0,
            gui_scale: 1.0,
        }
    }

    /// Un thème à une seule palette, la même dans les deux modes.
    pub fn with_palette(palette: Palette) -> Self {
        Self::with_palettes(palette, palette)
    }

    pub fn metrics(mut self, metrics: Metrics) -> Self {
        self.metrics = metrics;
        self
    }

    pub fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }

    pub fn effects(mut self, effects: Effects) -> Self {
        self.effects = effects;
        self
    }

    /// Le même thème, avec l'échelle et la fenêtre de `other` (pour changer de thème sans que
    /// l'interface change de taille).
    pub fn with_scale_of(mut self, other: &Theme) -> Self {
        self.user_scale = other.user_scale;
        self.viewport = other.viewport;
        self.gui_scale = other.gui_scale;
        self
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

    /// Une taille en pixels du client Java, en pixels d'interface de la scène.
    pub fn px(&self, v: f32) -> f32 {
        v * self.ui_scale() / self.gui_scale
    }

    /// Un espacement de l'échelle ([`space`]), à la densité du thème, en pixels de la scène.
    pub fn space(&self, v: f32) -> f32 {
        self.px(v * self.metrics.density)
    }

    /// Un rayon du thème, en pixels de la scène.
    pub fn radius(&self, r: Radius) -> f32 {
        self.px(self.metrics.radius.get(r))
    }

    /// Pixels de l'écran par pixel d'interface du jeu.
    pub fn gui_scale(&self) -> f32 {
        self.gui_scale
    }

    /// Un trait d'un pixel de l'écran (liserés, contours), en pixels d'interface.
    pub fn hairline(&self) -> f32 {
        1.0 / self.gui_scale
    }

    /// Le style d'un texte d'un rôle donné.
    pub fn text(&self, role: Text, face: Face) -> TextStyle {
        self.text_sized(self.text_size(role), face)
    }

    /// La taille d'un rôle de texte (un facteur de la taille de référence) : pour en dériver une
    /// autre (`theme.text_sized(theme.text_size(Text::Title) * 0.8, …)`).
    pub fn text_size(&self, role: Text) -> f32 {
        self.metrics.text.get(role)
    }

    /// Le style d'un texte d'une taille donnée (facteur de la taille de référence).
    pub fn text_sized(&self, size: f32, face: Face) -> TextStyle {
        TextStyle::new(self.px(size * self.metrics.text.reference_px), face)
    }

    /// La force du voile d'une sorte de surface (0 : flou pur, 1 : aplat). Toujours 1 sans verre.
    pub fn strength(&self, level: GlassLevel) -> f32 {
        if self.effects.glass { self.effects.strength.get(level) } else { 1.0 }
    }

    /// Un panneau de verre de la sorte voulue : le voile du thème à sa force, le flou et le relief
    /// du thème. Sans verre ([`Effects::glass`] faux), un aplat opaque, sans flou.
    pub fn glass(&self, level: GlassLevel, rect: Rect) -> Glass {
        let e = &self.effects;
        let tint = self.palette.glass_tint.with_alpha(self.strength(level));
        let blur = if e.glass { e.blur_px / self.gui_scale } else { 0.0 };
        let relief = if e.glass && e.light_edge { 1.0 } else { 0.0 };
        Glass::new(rect).tint(tint).blur(blur).relief(relief)
    }

    /// Une ombre du thème : `color` (une des `shadow_*`), décalage et flou en pixels du Java.
    /// Transparente si le thème n'a pas d'ombres.
    pub fn shadow(&self, color: Color, offset_y: f32, blur: f32) -> Shadow {
        let color = if self.effects.shadows { color } else { Color::TRANSPARENT };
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
        assert_eq!(theme.palette, Palette::DARK);
        theme.set_mode(Mode::Light);
        assert_eq!(theme.palette, Palette::LIGHT);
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

    #[test]
    fn mesures_et_effets_viennent_du_theme() {
        let mut theme = Theme::default().metrics(Metrics { density: 0.5, radius: Radii { sm: 3.0, ..Radii::default() }, ..Metrics::default() });
        theme.set_viewport(1920.0, 1080.0, 1.18);
        assert!((theme.space(space::S8) - 4.0).abs() < 1e-5, "densité 0,5");
        assert!((theme.radius(Radius::Sm) - 3.0).abs() < 1e-5);
        assert!((theme.radius(Radius::Md) - radius::MD).abs() < 1e-5, "le reste par défaut");
        let flat = theme.glass(GlassLevel::Card, Rect::new(0.0, 0.0, 10.0, 10.0));
        assert_eq!((flat.blur, flat.tint.a), (0.0, 1.0), "sans verre : un aplat opaque, sans flou");
        assert_eq!(theme.shadow(Color::rgba(0, 0, 0, 200), 2.0, 4.0).color.a, 200.0 / 255.0);
        let glass = theme.effects(Effects::GLASS).glass(GlassLevel::Card, Rect::new(0.0, 0.0, 10.0, 10.0));
        assert!(glass.blur > 0.0 && glass.tint.a < 1.0);
        let no_shadow = Theme::default().effects(Effects { shadows: false, ..Effects::FLAT });
        assert_eq!(no_shadow.shadow(Color::rgba(0, 0, 0, 200), 2.0, 4.0).color.a, 0.0);
    }
}
