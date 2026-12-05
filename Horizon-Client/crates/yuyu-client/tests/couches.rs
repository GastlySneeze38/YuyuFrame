//! La règle des couches : aucune crate pure ne dépend de l'API d'Horizon.
//!
//! Les points d'accroche, le client, la bibliothèque graphique et la couche système doivent rester
//! utilisables sur tous les builds, PC et mobile ; seule la crate du mod (à la racine) et ses
//! brackets parlent à Horizon (docs/client-horizon/architecture.md).

use std::path::Path;

/// Les crates qui ne doivent jamais nommer Horizon.
const PURES: [&str; 6] = ["yuyu-hook-points", "yuyu-client", "yuyu-graphics", "yuyu-graphics-demo", "yuyu-ui", "yuyu-platform"];

/// Les dépendances interdites : l'API des mods et les crates du jeu.
const INTERDITES: [&str; 3] = ["horizon-", "mod_api", "mod_render"];

#[test]
fn aucune_crate_pure_ne_depend_d_horizon() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut fautes = Vec::new();
    for krate in PURES {
        let manifeste = std::fs::read_to_string(crates.join(krate).join("Cargo.toml"))
            .unwrap_or_else(|e| panic!("{krate}/Cargo.toml illisible : {e}"));
        // Seules les lignes des sections de dépendances comptent : la description peut citer
        // Horizon sans en dépendre.
        let mut dans_dependances = false;
        for ligne in manifeste.lines().map(str::trim) {
            // Un commentaire peut parler d'Horizon sans en dépendre.
            let ligne = ligne.split('#').next().unwrap_or("").trim();
            if ligne.starts_with('[') {
                dans_dependances = ligne.contains("dependencies");
                continue;
            }
            if dans_dependances && INTERDITES.iter().any(|nom| ligne.contains(nom)) {
                fautes.push(format!("{krate} : {ligne}"));
            }
        }
    }
    assert!(fautes.is_empty(), "dépendances interdites :\n{}", fautes.join("\n"));
}
