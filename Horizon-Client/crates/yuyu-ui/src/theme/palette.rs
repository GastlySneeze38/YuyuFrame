//! Les couleurs : la palette (sombre et claire), celles qui ne changent pas avec le mode, et la
//! couleur d'un statut d'ami.
//!
//! [`Palette::DARK`] et [`Palette::LIGHT`] sont **neutres** (accent bleu) : ce sont les couleurs
//! par défaut de la bibliothèque. Une interface pose les siennes, entières ou en partant de
//! celles-ci (`Palette { accent: …, ..Palette::DARK }`, [`Palette::with_accent`]).

use yuyu_graphics::Color;

pub(crate) const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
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
    /// Le voile sous une modale (`UiOverlay.DEFAULT_SCRIM`).
    pub scrim: Color,
}

impl Palette {
    pub const DARK: Palette = Palette {
        overlay_bg: rgba(8, 8, 12, 235),
        sidebar_bg: rgba(14, 14, 18, 255),
        sidebar_hover: rgba(255, 255, 255, 16),
        sidebar_active: rgba(70, 130, 220, 34),
        panel_bg: rgba(22, 22, 28, 255),
        panel_bg_alt: rgba(28, 28, 36, 255),
        card_bg: rgba(25, 25, 32, 255),
        card_hover: rgba(33, 33, 42, 255),
        accent: rgba(70, 130, 220, 255),
        accent_dim: rgba(70, 130, 220, 70),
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
        scrim: rgba(0, 0, 0, 120),
    };

    pub const LIGHT: Palette = Palette {
        overlay_bg: rgba(250, 250, 252, 235),
        sidebar_bg: rgba(242, 241, 247, 255),
        sidebar_hover: rgba(20, 18, 30, 18),
        sidebar_active: rgba(40, 110, 215, 40),
        panel_bg: rgba(255, 255, 255, 255),
        panel_bg_alt: rgba(246, 245, 250, 255),
        card_bg: rgba(255, 255, 255, 255),
        card_hover: rgba(238, 236, 246, 255),
        accent: rgba(40, 110, 215, 255),
        accent_dim: rgba(40, 110, 215, 55),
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
        scrim: rgba(0, 0, 0, 120),
    };

    /// L'accent éclairci (survol) et assombri (appui).
    pub fn accent_light(&self) -> Color {
        self.accent.mix(rgba(255, 255, 255, 255), 0.16)
    }

    pub fn accent_dark(&self) -> Color {
        self.accent.mix(rgba(0, 0, 0, 255), 0.35)
    }

    /// La même palette avec un autre accent (l'accent atténué et la ligne active de la barre
    /// latérale suivent, à leur opacité).
    pub fn with_accent(mut self, accent: Color) -> Self {
        self.accent_dim = accent.with_alpha(self.accent_dim.a);
        self.sidebar_active = accent.with_alpha(self.sidebar_active.a);
        self.accent = accent;
        self
    }
}

/// Les couleurs qui ne changent pas avec le mode.
pub mod fixed {
    use super::rgba;
    use yuyu_graphics::Color;

    pub const SUCCESS: Color = rgba(92, 196, 128, 255);
    pub const STATUS_ONLINE: Color = rgba(59, 165, 93, 255);
    pub const STATUS_AWAY: Color = rgba(250, 166, 26, 255);
    pub const STATUS_DND: Color = rgba(237, 66, 69, 255);
    pub const STATUS_OFFLINE: Color = rgba(128, 132, 142, 255);
    /// L'opacité des icônes.
    pub const ICON_ALPHA: f32 = 0.78;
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
