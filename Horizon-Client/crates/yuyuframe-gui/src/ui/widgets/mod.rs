//! Les composants de l'interface, portés du client Java (`ingameui/component/`). Chacun est une
//! fonction qui **dessine et réagit dans la même image** : elle pose sa zone de clic
//! ([`Ui::interact`](crate::ui::Ui::interact)), lit ce qui lui arrive, se dessine, et rend ce qui a
//! changé. L'état qui doit durer (animations, texte d'un champ, liste ouverte) est gardé par le
//! contexte sous l'identifiant du composant ; l'écran ne garde que ses valeurs (un `bool`, un
//! nombre, un texte).
//!
//! Rangés par rôle, dans cinq dossiers ; chaque module est aussi accessible directement
//! (`widgets::button`), et les fonctions principales aussi (`widgets::button(…)`) :
//!
//! | Rôle | Composant | Java | Module |
//! |---|---|---|---|
//! | [`base`] | Surface de verre, voile de survol, contour de focus | `UiSurface` | [`surface`] |
//! | | Texte coupé, centré, libellé | `UiText`, `UiLabel` | [`label`] |
//! | | Icônes en traits | `UiIcon` | [`icons`] |
//! | | Image (déjà là ou distante) : attente, fondu, ajustement | `UiAsyncFade`, `UiRemoteImage` | [`image`](mod@image) |
//! | | Grand titre, son contour doublé | `DisplayTitle` | [`title`] |
//! | [`controls`] | Bouton (principal, secondaire, danger) | `UiButton` | [`button`](mod@button) |
//! | | Lien seul | `TextLink` | [`link`](mod@link) |
//! | | Bouton à icône, croix de fermeture | `UiIconButton`, `UiCloseButton` | [`icon_button`](mod@icon_button) |
//! | | Interrupteur | `UiToggle` | [`toggle`](mod@toggle) |
//! | | Case à cocher | — | [`checkbox`](mod@checkbox) |
//! | | Curseur | `UiSlider` | [`slider`](mod@slider) |
//! | | Champ de texte | `UiTextField` | [`text_field`](mod@text_field) |
//! | | Liste déroulante | `UiDropdown` | [`dropdown`](mod@dropdown) |
//! | | Choix d'un raccourci | `UiKeybindButton` | [`keybind`](mod@keybind) |
//! | | Choix d'une couleur | `UiColorPicker` | [`color_picker`](mod@color_picker) |
//! | | Galerie d'images | `GalleryCarousel` | [`gallery`](mod@gallery) |
//! | | Grille où l'on dessine au pixel | `UiPixelGrid` | [`pixel_grid`](mod@pixel_grid) |
//! | [`layout`] | Panneau titré, séparateur | `UiPanel`, `DividerWidget` | [`panel`](mod@panel) |
//! | | Document par blocs (titres, paragraphes, puces, images) | `ModrinthMarkdown`, `InlineIconRow`, `InlineBannerImage` | [`document`](mod@document) |
//! | | Barre de titre d'un écran | `UiScreenHeader` | [`header`](mod@header) |
//! | | Onglets (barre, colonne) | `UiTabItem` | [`tabs`](mod@tabs) |
//! | | Zone qui défile | `UiScrollContainer` | [`scroll_area`] |
//! | [`overlays`] | Fenêtre de dialogue | `UiModalForm` | [`dialog`] |
//! | [`feedback`] | Barre et anneau de progression, attente | — | [`progress`] |
//! | | Pastille, point de statut | — | [`badge`](mod@badge) |
//! | | Place d'un contenu qui se charge, son reflet | `UiShapes.skeletonShimmer` | [`skeleton`](mod@skeleton) |
//!
//! La bulle d'aide est au thème ([`crate::ui::theme::tooltip`]) : le contexte la dessine.
//!
//! Toutes les tailles sont celles du client Java, converties par [`crate::ui::Theme::px`]. Pour tout
//! avoir sous la main : `use yuyuframe_gui::prelude::*;`.

pub mod base;
pub mod controls;
pub mod feedback;
pub mod layout;
pub mod overlays;

// Les modules, à plat.
pub use base::{icons, image, label, surface, title};
pub use controls::{button, checkbox, color_picker, dropdown, gallery, icon_button, keybind, link, pixel_grid, slider, text_field, toggle};
pub use feedback::{badge, progress, skeleton};
pub use layout::{document, header, panel, scroll_area, tabs};
pub use overlays::dialog;

// Les fonctions principales, à plat (même nom que leur module : l'un est un module, l'autre une
// fonction, Rust les distingue).
pub use badge::{badge, status_dot};
pub use button::{button, button_with, Variant};
pub use checkbox::checkbox;
pub use color_picker::color_picker;
pub use dialog::Dialog;
pub use document::{document, Block, DocumentResponse};
pub use dropdown::dropdown;
pub use gallery::gallery;
pub use header::{header, HeaderResponse};
pub use icon_button::{close_button, icon_button};
pub use icons::Icon;
pub use image::{image, Fit, ImageOptions};
pub use keybind::keybind;
pub use label::Align;
pub use link::link;
pub use panel::{divider, panel};
pub use pixel_grid::{pixel_grid, PixelGridResponse};
pub use title::{display_title, display_title_colored};
pub use skeleton::{skeleton, skeleton_lines};
pub use slider::slider;
pub use surface::Surface;
pub use tabs::{nav_item, tabs};
pub use text_field::{text_field, FieldOptions};
pub use toggle::{toggle, toggle_with};

use crate::{Color, Rect};

/// La couleur, son opacité multipliée par `a`.
pub fn fade(c: Color, a: f32) -> Color {
    c.with_alpha(c.a * a.clamp(0.0, 1.0))
}

/// Un rectangle agrandi de `by` de chaque côté (rétréci si négatif).
pub fn grow(r: Rect, by: f32) -> Rect {
    Rect::new(r.x - by, r.y - by, (r.w + 2.0 * by).max(0.0), (r.h + 2.0 * by).max(0.0))
}
