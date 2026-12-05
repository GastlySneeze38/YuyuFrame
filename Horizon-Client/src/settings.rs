//! Les réglages du client : `config/yuyuframe/client.properties`, au format de l'agent Java, que
//! le launcher sait déjà lire et écrire.
//!
//! Le jeu lit le fichier au démarrage (`config_loading`) et le relit quand il change sur le disque
//! (`config_reloading`, une fois par seconde) : un réglage modifié par le launcher pendant la
//! partie s'applique sans relancer.

use std::sync::{Mutex, MutexGuard};

use yuyu_platform::properties::Properties;

/// Le fichier, relatif à `config/`.
pub const FILE: &str = "yuyuframe/client.properties";

/// Le texte écrit quand le fichier n'existe pas.
pub const DEFAULT: &str = "#YuyuFrame - options du client Horizon\n";

/// Une panique volontaire dans l'écran, à la touche P : sert à vérifier que le client survit à
/// ses propres erreurs (feuille de route, phase 1). Éteint par défaut.
pub const DEV_PANIC_KEY: &str = "dev.panic_key";

fn store() -> MutexGuard<'static, Properties> {
    static STORE: Mutex<Properties> = Mutex::new(Properties::new());
    STORE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Le texte du fichier vient d'être lu.
pub fn load(text: &str) {
    let parsed = Properties::parse(text);
    crate::log::info(&format!("Réglages lus : {} valeur(s)", parsed.len()));
    *store() = parsed;
}

pub fn flag(key: &str) -> bool {
    store().get(key).is_some_and(|v| v.eq_ignore_ascii_case("true"))
}
