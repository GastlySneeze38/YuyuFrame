//! Les brackets : les implémentations des points d'accroche (`yuyu_hook_points`) sur l'API
//! d'Horizon.
//!
//! Un dossier par point, un fichier par bracket, et à côté de chaque bracket son `uses.json`
//! (les éléments de `surface.json` qu'il utilise, avec leur empreinte au build pour lequel il a
//! été écrit). Le launcher choisit le bracket de chaque point avant de compiler et le passe par
//! `--cfg yuyu_<point>="<bracket>"` ; un point sans bracket reçoit `"none"` et l'implémentation
//! « indisponible » du catalogue. Détail : docs/client-horizon/brackets.md.
//!
//! ```text
//! brackets/
//! ├── fov/
//! │   ├── mod.rs        #[cfg(yuyu_fov = "a")] mod a; …
//! │   ├── a.rs
//! │   └── a.uses.json
//! ```
//!
//! Un bracket reste petit : une traduction entre le catalogue et l'API d'Horizon, sans logique.
//!
//! Points écrits : `gpu` (les portes vers le GPU, `gpu/mod.rs`).

pub mod gpu;
