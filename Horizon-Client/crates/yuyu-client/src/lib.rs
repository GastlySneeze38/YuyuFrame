//! Le client YuyuFrame lui-même : les modules, l'interface et les réglages.
//!
//! Cette crate ne connaît que les points d'accroche (`yuyu_hook_points`), la bibliothèque
//! graphique (`yuyu_graphics`) et les composants de l'interface (`yuyu_ui`). Elle ne dépend jamais
//! de l'API d'Horizon : c'est ce qui permet au même code de tourner sur tous les builds, PC et
//! mobile. Le test `tests/couches.rs` le vérifie.
//!
//! À venir (docs/client-horizon/feuille-de-route.md) : le registre des modules et leurs
//! réglages (phase 1.4), les écrans (phase 3), les modules (phase 4). Le socle et les composants
//! de l'interface sont dans la crate `yuyu-ui`, réexportée ici sous [`ui`] (l'écran de tests et
//! l'aperçu s'en servent aussi). `yuyu-ui` est neutre : l'identité de YuyuFrame est un thème,
//! [`theme::yuyuframe`].

pub mod theme;

pub use yuyu_ui as ui;
