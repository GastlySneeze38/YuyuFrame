//! L'identité visuelle de YuyuFrame : un thème de `yuyuframe-gui` comme un autre. La bibliothèque est
//! neutre ; c'est ici, et seulement ici, que l'interface devient celle de YuyuFrame (couleurs et
//! verre du client Java, `UiTheme`).
//!
//! Les mesures et le mouvement sont ceux du Java, qui sont aussi les défauts de la bibliothèque ;
//! ce qui fait YuyuFrame, c'est l'accent violet et le verre (flou, liseré, halo, onde du clic).

use yuyuframe_gui::Color;
use yuyuframe_gui::ui::theme::{Effects, Palette, Theme};

/// Le violet de YuyuFrame, en sombre.
pub const ACCENT_DARK: Color = Color::rgba(104, 90, 214, 255);
/// Le violet de YuyuFrame, en clair (plus vif, pour tenir sur du blanc).
pub const ACCENT_LIGHT: Color = Color::rgba(112, 94, 240, 255);

/// La palette sombre du client Java.
pub const DARK: Palette = Palette {
    sidebar_active: Color::rgba(104, 90, 214, 34),
    accent: ACCENT_DARK,
    accent_dim: Color::rgba(104, 90, 214, 70),
    ..Palette::DARK
};

/// La palette claire du client Java.
pub const LIGHT: Palette = Palette {
    sidebar_active: Color::rgba(139, 124, 255, 40),
    accent: ACCENT_LIGHT,
    accent_dim: Color::rgba(112, 94, 240, 55),
    ..Palette::LIGHT
};

/// Le thème de YuyuFrame : ses deux palettes, le verre du client Java, les mesures et le
/// mouvement du Java (les défauts de la bibliothèque).
pub fn yuyuframe() -> Theme {
    Theme::with_palettes(DARK, LIGHT).effects(Effects::GLASS)
}

/// Les thèmes à essayer dans l'écran de tests : YuyuFrame (le premier, celui du jeu) et le thème
/// neutre de la bibliothèque, pour voir ce qui vient d'elle. Pas le mode clair : le cadre de
/// l'écran de tests est sombre en dur, ses libellés foncés y seraient illisibles.
pub fn choices() -> Vec<(&'static str, Theme)> {
    vec![("YuyuFrame", yuyuframe()), ("Neutre (bibliothèque)", Theme::default())]
}

#[cfg(test)]
mod tests {
    use super::*;
    use yuyuframe_gui::ui::theme::Mode;

    #[test]
    fn le_theme_de_yuyuframe() {
        let mut theme = yuyuframe();
        assert_eq!(theme.palette.accent, ACCENT_DARK);
        assert!(theme.effects.glass && theme.effects.ripple && theme.effects.hover_glow);
        theme.set_mode(Mode::Light);
        assert_eq!(theme.palette.accent, ACCENT_LIGHT);
        assert_ne!(Theme::default().palette.accent, ACCENT_DARK, "la bibliothèque reste neutre");
        assert_eq!(DARK.panel_bg, Palette::DARK.panel_bg, "seul l'accent change, le reste est celui du Java");
    }
}
