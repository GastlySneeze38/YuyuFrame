//! Les composants de l'interface, portés du client Java (feuille-de-route.md § 3.2) : le socle et
//! les composants, sur le moteur de dessin du reste de la crate. Derrière la fonctionnalité `ui`
//! (allumée par défaut).
//!
//! - [`theme`] : tout l'aspect (palette, mesures, mouvement, effets, échelle) et la bulle d'aide ;
//!   neutre par défaut, l'identité d'une interface est un thème ;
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
//!   rangés par rôle.
//!
//! Tout d'un seul `use` : [`crate::prelude`].
//!
//! **Le socle ne connaît aucun composant** (`context`, `overlay`, `focus`, `input`, `scroll` ne
//! dépendent pas de `widgets`) : ce dont un composant a besoin passe par des moyens génériques
//! (`Ui::capture_keys`, `UiState::tooltip_painter`, le trait [`Overlay`]). On peut écrire ses
//! propres composants à côté de ceux-ci, sans rien changer au socle. **Et le moteur ne connaît pas
//! l'interface** : rien hors de ce dossier ne s'en sert (vérifié par un test), si bien qu'on peut
//! l'éteindre.
//!
//! Qui est au-dessus de qui pour un clic ne se tient pas à part : les composants posent leurs
//! zones de clic dans la scène pendant qu'ils se dessinent (`Scene::push_hit`), et la plus haute
//! gagne, dans l'ordre du dessin, découpes et calques compris. Le placement des boîtes est celui de
//! [`crate::Layout`] (Taffy).

pub mod anim;
pub mod context;
pub mod focus;
pub mod input;
pub mod overlay;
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// Le moteur de dessin ne se sert jamais de l'interface : c'est ce qui permet d'éteindre `ui`.
    #[test]
    fn le_moteur_ne_connait_pas_l_interface() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut fautes = Vec::new();
        let mut pile = vec![src.clone()];
        while let Some(dir) = pile.pop() {
            for entry in std::fs::read_dir(&dir).expect("dossier lisible") {
                let path = entry.expect("entrée lisible").path();
                if path == src.join("ui") || path == src.join("prelude.rs") {
                    continue;
                }
                if path.is_dir() {
                    pile.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let code = std::fs::read_to_string(&path).expect("fichier lisible");
                    if code.contains("crate::ui") || code.contains("super::ui") {
                        fautes.push(path.display().to_string());
                    }
                }
            }
        }
        assert!(fautes.is_empty(), "le moteur se sert de l'interface :\n{}", fautes.join("\n"));
    }
}
