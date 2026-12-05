//! `UiTheme` du client Java, porté réglage pour réglage : la palette (sombre et claire), les
//! niveaux de verre, les espacements, les rayons, les tailles de texte, le mouvement, et l'échelle
//! de l'interface (réglage du joueur × taille de la fenêtre).
//!
//! **Tout réglage visuel vit ici** (règle du client Java depuis le 2026-11-17) : un écran ne
//! choisit jamais une couleur, un rayon ou une durée en dur.
//!
//! **Les unités.** Le client Java comptait en pixels de l'écran, déjà multipliés par son échelle
//! (`UiTheme.px`). Notre scène compte en pixels d'interface du jeu : [`Theme::px`] fait la
//! conversion (valeur du Java × échelle de l'interface ÷ échelle du jeu), si bien que les valeurs
//! ci-dessous sont **celles du Java**, recopiées telles quelles.

use yuyu_graphics::{Color, Glass, Rect, Shadow, TextStyle};

/// Sombre ou clair.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::rgba(r, g, b, a)
}

/// Les couleurs de l'interface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub overlay_bg: Color,
    pub sidebar_bg: Color,
    pub sidebar_hover: Color,
    pub sidebar_active: Color,
    pub panel_bg: Color,
    pub panel_bg_alt: Color,
    pub card_bg: Color,
    pub card_hover: Color,
    pub accent: Color,
    pub accent_dim: Color,
    pub danger: Color,
    pub track_off: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_shadow: Color,
    pub text_on_accent: Color,
    pub glass_tint: Color,
    pub glass_hairline: Color,
    pub glass_scrim: Color,
    pub glass_border: Color,
    pub glass_border_hover: Color,
    pub divider: Color,
    pub divider_strong: Color,
    pub dimmer: Color,
    pub shadow_soft: Color,
    pub shadow_card: Color,
    pub shadow_panel: Color,
    pub shadow_floating: Color,
    pub warning: Color,
    pub warning_soft: Color,
}

impl Palette {
    pub const DARK: Palette = Palette {
        overlay_bg: rgba(8, 8, 12, 235),
        sidebar_bg: rgba(14, 14, 18, 255),
        sidebar_hover: rgba(255, 255, 255, 16),
        sidebar_active: rgba(104, 90, 214, 34),
        panel_bg: rgba(22, 22, 28, 255),
        panel_bg_alt: rgba(28, 28, 36, 255),
        card_bg: rgba(25, 25, 32, 255),
        card_hover: rgba(33, 33, 42, 255),
        accent: rgba(104, 90, 214, 255),
        accent_dim: rgba(104, 90, 214, 70),
        danger: rgba(200, 82, 82, 255),
        track_off: rgba(44, 44, 53, 255),
        text_primary: rgba(204, 204, 212, 255),
        text_secondary: rgba(156, 156, 168, 255),
        text_muted: rgba(122, 122, 134, 255),
        text_shadow: rgba(0, 0, 0, 150),
        text_on_accent: rgba(214, 214, 224, 255),
        glass_tint: rgba(13, 13, 19, 255),
        glass_hairline: rgba(255, 255, 255, 16),
        glass_scrim: rgba(6, 6, 10, 176),
        glass_border: rgba(255, 255, 255, 30),
        glass_border_hover: rgba(255, 255, 255, 64),
        divider: rgba(255, 255, 255, 13),
        divider_strong: rgba(255, 255, 255, 22),
        dimmer: rgba(10, 10, 14, 120),
        shadow_soft: rgba(0, 0, 0, 70),
        shadow_card: rgba(0, 0, 0, 170),
        shadow_panel: rgba(0, 0, 0, 110),
        shadow_floating: rgba(0, 0, 0, 150),
        warning: rgba(255, 204, 64, 255),
        warning_soft: rgba(232, 196, 110, 255),
    };

    pub const LIGHT: Palette = Palette {
        overlay_bg: rgba(250, 250, 252, 235),
        sidebar_bg: rgba(242, 241, 247, 255),
        sidebar_hover: rgba(20, 18, 30, 18),
        sidebar_active: rgba(139, 124, 255, 40),
        panel_bg: rgba(255, 255, 255, 255),
        panel_bg_alt: rgba(246, 245, 250, 255),
        card_bg: rgba(255, 255, 255, 255),
        card_hover: rgba(238, 236, 246, 255),
        accent: rgba(112, 94, 240, 255),
        accent_dim: rgba(112, 94, 240, 55),
        danger: rgba(205, 60, 60, 255),
        track_off: rgba(214, 212, 222, 255),
        text_primary: rgba(24, 22, 32, 255),
        text_secondary: rgba(90, 87, 102, 255),
        text_muted: rgba(140, 137, 150, 255),
        text_shadow: rgba(255, 255, 255, 150),
        text_on_accent: rgba(250, 250, 255, 255),
        glass_tint: rgba(250, 250, 253, 255),
        glass_hairline: rgba(255, 255, 255, 120),
        glass_scrim: rgba(245, 245, 250, 130),
        glass_border: rgba(20, 18, 30, 45),
        glass_border_hover: rgba(20, 18, 30, 95),
        divider: rgba(20, 18, 30, 18),
        divider_strong: rgba(20, 18, 30, 30),
        dimmer: rgba(255, 255, 255, 120),
        shadow_soft: rgba(0, 0, 0, 40),
        shadow_card: rgba(0, 0, 0, 70),
        shadow_panel: rgba(0, 0, 0, 50),
        shadow_floating: rgba(0, 0, 0, 70),
        warning: rgba(168, 112, 0, 255),
        warning_soft: rgba(140, 100, 20, 255),
    };

    /// L'accent éclairci (survol) et assombri (appui).
    pub fn accent_light(&self) -> Color {
        self.accent.mix(rgba(255, 255, 255, 255), 0.16)
    }

    pub fn accent_dark(&self) -> Color {
        self.accent.mix(rgba(0, 0, 0, 255), 0.35)
    }
}

/// Les couleurs qui ne changent pas avec le mode.
pub mod fixed {
    use super::{rgba, Color};
    pub const SUCCESS: Color = rgba(92, 196, 128, 255);
    pub const STATUS_ONLINE: Color = rgba(59, 165, 93, 255);
    pub const STATUS_AWAY: Color = rgba(250, 166, 26, 255);
    pub const STATUS_DND: Color = rgba(237, 66, 69, 255);
    pub const STATUS_OFFLINE: Color = rgba(128, 132, 142, 255);
    /// L'opacité des icônes.
    pub const ICON_ALPHA: f32 = 0.78;
    /// Le voile sous une modale (`UiOverlay.DEFAULT_SCRIM`).
    pub const SCRIM: Color = rgba(0, 0, 0, 120);
}

/// La couleur d'un statut d'ami.
pub fn status_color(state: &str) -> Color {
    match state {
        "online" => fixed::STATUS_ONLINE,
        "away" => fixed::STATUS_AWAY,
        "dnd" => fixed::STATUS_DND,
        _ => fixed::STATUS_OFFLINE,
    }
}

/// Les niveaux de verre : combien le voile couvre le flou.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassLevel {
    Sidebar,
    Card,
    Field,
    Panel,
    Modal,
}

impl GlassLevel {
    pub fn strength(self) -> f32 {
        match self {
            GlassLevel::Sidebar => 0.78,
            GlassLevel::Card => 0.72,
            GlassLevel::Field => 0.66,
            GlassLevel::Panel => 0.80,
            GlassLevel::Modal => 0.88,
        }
    }
}

/// Les espacements (`UiTheme.Space`), en pixels du client Java.
pub mod space {
    pub const S1: f32 = 1.0;
    pub const S2: f32 = 2.0;
    pub const S3: f32 = 3.0;
    pub const S4: f32 = 4.0;
    pub const S5: f32 = 5.0;
    pub const S6: f32 = 6.0;
    pub const S8: f32 = 8.0;
    pub const S10: f32 = 10.0;
    pub const S12: f32 = 12.0;
    pub const S14: f32 = 14.0;
    pub const S16: f32 = 16.0;
    pub const S18: f32 = 18.0;
    pub const S20: f32 = 20.0;
    pub const S24: f32 = 24.0;
    pub const S28: f32 = 28.0;
    pub const S32: f32 = 32.0;
    pub const S36: f32 = 36.0;
    pub const S40: f32 = 40.0;
    pub const S48: f32 = 48.0;
    pub const S64: f32 = 64.0;
}

/// Les rayons (`UiTheme.Radius`).
pub mod radius {
    pub const XS: f32 = 1.5;
    pub const SM: f32 = 6.0;
    pub const MD: f32 = 10.0;
    pub const LG: f32 = 16.0;
}

/// Les tailles de texte (`UiTheme.Text`) : un facteur de la taille de référence de la police du
/// client Java (32 pixels).
pub mod text {
    pub const XS: f32 = 0.36;
    pub const SM: f32 = 0.40;
    pub const MD: f32 = 0.42;
    pub const LG: f32 = 0.48;
    pub const XL: f32 = 0.56;
    pub const XXL: f32 = 0.68;
    pub const CAPTION: f32 = XS;
    pub const SMALL: f32 = SM;
    pub const BODY: f32 = MD;
    pub const BUTTON: f32 = LG;
    pub const LABEL: f32 = LG;
    pub const VALUE: f32 = LG;
    pub const ITEM: f32 = LG;
    pub const NAME: f32 = LG;
    pub const HEADING: f32 = XL;
    pub const CARD_TITLE: f32 = XL;
    pub const SUBTITLE: f32 = XL;
    pub const TITLE: f32 = XXL;
    /// La taille de référence de la police du client Java, en pixels.
    pub const REFERENCE_PX: f32 = 32.0;
}

/// Le mouvement (`UiTheme.Motion`) : vitesses des valeurs qui suivent ([`super::anim::Follow`]),
/// durées en secondes.
pub mod motion {
    pub const HOVER: f32 = 16.0;
    pub const PRESS: f32 = 36.0;
    pub const RELEASE: f32 = 20.0;
    pub const UNFOLD: f32 = 18.0;
    pub const OVERLAY: f32 = 18.0;
    pub const CLICK_PULSE_S: f32 = 0.18;
    pub const MOVE_S: f32 = 0.28;
    pub const ENTER_S: f32 = 0.22;
    pub const STAGGER_S: f32 = 0.03;
    pub const STAGGER_MAX_S: f32 = 0.15;
    pub const SCREEN_OPEN_S: f32 = 0.18;
    pub const SCREEN_NAV_S: f32 = 0.24;
    pub const SCREEN_CLOSE_S: f32 = 0.16;
    pub const MODAL_IN_S: f32 = 0.22;
    pub const MODAL_OUT_S: f32 = 0.15;
    pub const BUBBLE_GRACE_S: f32 = 0.16;
}

/// Le flou du verre du client Java : 4 passes de Kawase, soit environ 24 pixels de l'écran.
pub const GLASS_BLUR_PX: f32 = 24.0;

const REF_WIDTH: f32 = 1920.0;
const REF_HEIGHT: f32 = 1080.0;
const VIEWPORT_MIN: f32 = 0.65;
const VIEWPORT_MAX: f32 = 1.6;
const VIEWPORT_GROWTH: f32 = 0.5;

/// Le thème en cours : mode, palette, échelles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub mode: Mode,
    pub palette: Palette,
    /// Le réglage « taille de l'interface » du joueur (1,18 par défaut, comme le client Java).
    user_scale: f32,
    /// Ce que la taille de la fenêtre y ajoute (0,65 à 1,6).
    viewport: f32,
    /// Pixels de l'écran par pixel d'interface du jeu.
    gui_scale: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self { mode: Mode::Dark, palette: Palette::DARK, user_scale: 1.18, viewport: 1.0, gui_scale: 1.0 }
    }
}

impl Theme {
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.palette = if mode == Mode::Light { Palette::LIGHT } else { Palette::DARK };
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
}
