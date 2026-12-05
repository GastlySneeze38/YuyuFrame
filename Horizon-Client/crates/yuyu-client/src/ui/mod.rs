//! Le socle de l'interface du client (feuille-de-route.md § 3.2), porté du client Java :
//!
//! - [`theme`] : `UiTheme` (palette, verre, espacements, rayons, textes, mouvement, échelle) ;
//! - [`anim`] : `UiEasing`, `UiTransition`, `UiAnimatedFloat`, `UiStagger`, `UiBreathe`,
//!   `UiAsyncFade` ;
//! - [`input`] : les entrées d'une image, comme un pointeur (souris, puis doigt) ;
//! - [`overlay`] : `UiOverlayStack`, la pile des modales, listes déroulées et bulles ;
//! - [`scroll`] : la mécanique de `UiScrollContainer` ;
//! - [`focus`] : le focus au clavier et le survol tenu.
//!
//! Qui est au-dessus de qui pour un clic ne se tient plus à part : les composants posent leurs
//! zones de clic dans la scène pendant qu'ils se dessinent (`Scene::push_hit`), et la scène répond
//! (`Scene::hit_at`) dans l'ordre du dessin, découpes et calques compris. Le placement des boîtes
//! est celui de `yuyu_graphics::Layout` (Taffy), déjà en place.

pub mod anim;
pub mod focus;
pub mod input;
pub mod overlay;
pub mod scroll;
pub mod theme;

pub use focus::{Focus, Hover};
pub use input::{Button, Input, Key};
pub use overlay::{Overlay, OverlayStack};
pub use scroll::Scroll;
pub use theme::{GlassLevel, Mode, Palette, Theme};
