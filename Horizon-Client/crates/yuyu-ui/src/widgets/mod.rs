//! Les composants de l'interface, portés du client Java (`ingameui/component/`). Chacun est une
//! fonction qui **dessine et réagit dans la même image** : elle pose sa zone de clic
//! ([`Ui::interact`]), lit ce qui lui arrive, se dessine, et rend ce qui a changé. L'état qui doit
//! durer (animations, texte d'un champ, liste ouverte) est gardé par le contexte sous l'identifiant
//! du composant ; l'écran ne garde que ses valeurs (un `bool`, un nombre, un texte).
//!
//! | Composant | Java | Fichier |
//! |---|---|---|
//! | Surface de verre, voile de survol, contour de focus | `UiSurface` | [`surface`] |
//! | Texte coupé, centré, libellé | `UiText`, `UiLabel` | [`label`] |
//! | Icônes en traits | `UiIcon` | [`icons`] |
//! | Bouton (principal, secondaire, danger) | `UiButton` | [`button`] |
//! | Bouton à icône, croix de fermeture | `UiIconButton`, `UiCloseButton` | [`icon_button`] |
//! | Interrupteur | `UiToggle` | [`toggle`] |
//! | Case à cocher | — | [`checkbox`] |
//! | Curseur | `UiSlider` | [`slider`] |
//! | Champ de texte | `UiTextField` | [`text_field`] |
//! | Liste déroulante | `UiDropdown` | [`dropdown`] |
//! | Onglets (barre, colonne) | `UiTabItem` | [`tabs`] |
//! | Zone qui défile | `UiScrollContainer` | [`scroll_area`] |
//! | Bulle d'aide | `UiTooltip` | [`tooltip`] |
//! | Fenêtre de dialogue | `UiModalForm` | [`dialog`] |
//! | Barre de titre d'un écran | `UiScreenHeader` | [`header`] |
//! | Panneau titré, séparateur | `UiPanel`, `DividerWidget` | [`panel`] |
//! | Choix d'un raccourci | `UiKeybindButton` | [`keybind`] |
//! | Choix d'une couleur | `UiColorPicker` | [`color_picker`] |
//! | Barre et anneau de progression, attente | — | [`progress`] |
//! | Pastille | — | [`badge`] |
//!
//! Toutes les tailles sont celles du client Java, converties par [`crate::Theme::px`].

pub mod badge;
pub mod button;
pub mod checkbox;
pub mod color_picker;
pub mod dialog;
pub mod dropdown;
pub mod header;
pub mod icon_button;
pub mod icons;
pub mod keybind;
pub mod label;
pub mod panel;
pub mod progress;
pub mod scroll_area;
pub mod slider;
pub mod surface;
pub mod tabs;
pub mod text_field;
pub mod toggle;
pub mod tooltip;

use yuyu_graphics::Color;

/// La couleur, son opacité multipliée par `a`.
pub fn fade(c: Color, a: f32) -> Color {
    c.with_alpha(c.a * a.clamp(0.0, 1.0))
}

/// Un rectangle agrandi de `by` de chaque côté (rétréci si négatif).
pub fn grow(r: yuyu_graphics::Rect, by: f32) -> yuyu_graphics::Rect {
    yuyu_graphics::Rect::new(r.x - by, r.y - by, (r.w + 2.0 * by).max(0.0), (r.h + 2.0 * by).max(0.0))
}
