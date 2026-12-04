//! Les points d'accroche du client : le seul vocabulaire que les modules connaissent.
//!
//! Comme `HookPoint` et `AccessPoint` dans l'agent Java, chaque point dit **ce qu'on veut**
//! (« dessiner dans le HUD », « le champ de vision »), jamais la fonction d'Horizon qui le porte
//! aujourd'hui. Les implémentations sont les brackets de la crate du mod
//! (docs/client-horizon/architecture.md).
//!
//! Un point peut être indisponible sur un build d'Horizon : les modules qui en ont besoin sont
//! alors masqués, le client continue.

/// Un point du catalogue.
///
/// La liste grandit avec les modules ; un identifiant ne change jamais une fois publié, car le
/// launcher l'écrit dans ses `--cfg` (`yuyu_<id>`) et dans ses rapports.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Point {}

/// Ce que le build d'Horizon courant permet pour un point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    /// Un bracket a été retenu pour ce point.
    Available,
    /// Aucun bracket ne correspond à ce build : le point ne fait rien.
    Unavailable,
}
