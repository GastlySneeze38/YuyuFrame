// Identifiant anonyme de cette installation : un UUID tiré une seule fois et
// rangé dans `<racine>/device_id`, sans lien avec le compte YuyuFrame ni le
// compte Minecraft. Il sert à LauncherAPI (`device_info()` de `server/mod.rs` :
// la liste « Appareils connectés » du compte) et aux rapports de plantage.
//
// Il vivait dans `analytics.rs` avec l'envoi d'événements à PostHog, retiré
// le 2026-12-02 pour alléger le réseau (aucun événement d'usage ne part plus
// du launcher). Le fichier garde son nom, `device_id` : les installations
// existantes gardent leur identifiant.

use std::path::PathBuf;
use std::sync::OnceLock;

fn device_id_path() -> PathBuf {
    crate::paths::root().join("device_id")
}

pub fn install_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        let path = device_id_path();
        if let Ok(existing) = std::fs::read_to_string(&path) {
            let trimmed = existing.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        let id = uuid::Uuid::new_v4().to_string();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&path, &id);
        id
    })
}
