//! Le client YuyuFrame lui-même : les modules, l'interface et les réglages.
//!
//! Cette crate ne connaît que les points d'accroche (`yuyu_hook_points`) et la bibliothèque
//! d'interface (`yuyuframe_gui` : moteur de dessin et composants). Elle ne dépend jamais de l'API
//! d'Horizon : c'est ce qui permet au même code de tourner sur tous les builds, PC et mobile. Le
//! test `tests/couches.rs` le vérifie.
//!
//! À venir (docs/client-horizon/feuille-de-route.md) : le registre des modules et leurs
//! réglages (phase 1.4), les écrans (phase 3), les modules (phase 4). Les composants de
//! l'interface sont ceux de `yuyuframe_gui::ui`, réexportés ici sous [`ui`]. Ils sont neutres :
//! l'identité de YuyuFrame est un thème, [`theme::yuyuframe`].

pub mod theme;

pub use yuyuframe_gui::ui;
