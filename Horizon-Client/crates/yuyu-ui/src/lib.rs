//! L'interface YuyuFrame sur `yuyu-graphics` (feuille-de-route.md § 3.2), portée du client Java :
//! le socle et les composants. Sans rien d'Horizon : le client, l'écran de tests et l'aperçu hors
//! jeu s'en servent pareil.
//!
//! - [`theme`] : `UiTheme` (palette, verre, espacements, rayons, textes, mouvement, échelle) et
//!   la bulle d'aide ;
//! - [`anim`] : `UiEasing`, `UiTransition`, `UiAnimatedFloat`, `UiStagger`, `UiBreathe`,
//!   `UiAsyncFade` ;
//! - [`input`] : les entrées, comme un pointeur (souris, puis doigt) : la file d'événements de
//!   l'hôte ([`InputQueue`]) et l'entrée d'une image ([`Input`]) ;
//! - [`context`] : l'image en cours ([`Ui`]) et ce qui dure d'une image à l'autre ([`UiState`]) :
//!   **ce qui est sous le pointeur** (les zones de clic de la scène), le clic, la molette, le
//!   focus, l'état de chaque composant ;
//! - [`overlay`] : `UiOverlayStack`, la pile des modales, listes déroulées et bulles ;
//! - [`scroll`] : la mécanique de `UiScrollContainer` ;
//! - [`focus`] : le focus au clavier (Tab) ;
//! - [`widgets`] : les composants (boutons, interrupteurs, curseurs, champs, listes, onglets…),
//!   rangés par rôle ;
//! - [`prelude`] : tout ça d'un seul `use`.
//!
//! **Le socle ne connaît aucun composant** (`context`, `overlay`, `focus`, `input`, `scroll` ne
//! dépendent pas de `widgets`) : ce dont un composant a besoin passe par des moyens génériques
//! (`Ui::capture_keys`, `UiState::tooltip_painter`, le trait [`Overlay`]). On peut écrire ses
//! propres composants à côté de ceux-ci, sans rien changer au socle.
//!
//! Qui est au-dessus de qui pour un clic ne se tient pas à part : les composants posent leurs
//! zones de clic dans la scène pendant qu'ils se dessinent (`Scene::push_hit`), et la plus haute
//! gagne, dans l'ordre du dessin, découpes et calques compris. Le placement des boîtes est celui de
//! `yuyu_graphics::Layout` (Taffy).

pub mod anim;
pub mod context;
pub mod focus;
pub mod input;
pub mod overlay;
pub mod prelude;
pub mod scroll;
pub mod theme;
pub mod widgets;

pub use context::{id, id_with, Id, Response, TooltipPainter, Ui, UiState};
pub use focus::Focus;
pub use input::{Button, Event, Input, InputQueue, Key};
pub use overlay::{Overlay, OverlayStack};
pub use scroll::Scroll;
pub use theme::{GlassLevel, Mode, Palette, Theme};
pub use widgets::icons::Icon;
