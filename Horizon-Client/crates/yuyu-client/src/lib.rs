//! Le client YuyuFrame lui-même : les modules, l'interface et les réglages.
//!
//! Cette crate ne connaît que les points d'accroche (`yuyu_hook_points`) et la bibliothèque
//! graphique (`yuyu_graphics`). Elle ne dépend jamais de l'API d'Horizon : c'est ce qui permet au même code de
//! tourner sur tous les builds, PC et mobile. Le test `tests/couches.rs` le vérifie.
//!
//! À venir (docs/client-horizon/feuille-de-route.md) : le registre des modules et leurs
//! réglages (phase 1.4), l'écran ouvert par une touche (phase 1.5), `UiTheme`, `UiLayout`, les
//! composants et la pile de calques (phase 3), les modules (phase 4).
