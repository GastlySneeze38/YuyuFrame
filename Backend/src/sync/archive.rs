//! Formes partagées par les écrans de synchronisation, et la taille d'un
//! dossier.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Une instance synchronisée, telle que le serveur la décrit. Mêmes champs
/// que `SyncInstance` de `LauncherAPI/src/launcher/sync.rs` : ce type ne fait
/// que traverser, et en inventer une forme locale garantirait qu'elles
/// divergent un jour.
#[derive(Serialize, Deserialize, Clone)]
pub struct SyncInstance {
    pub id: i64,
    pub instance_name: String,
    pub mc_version: String,
    pub loader: String,
    pub ram_mb: i32,
    /// Augmente à chaque envoi validé — c'est elle qui détecte un conflit
    /// entre deux appareils.
    pub revision: i64,
    /// Taille de la config compressée : ce qui compte dans la place du compte.
    pub total_bytes: i64,
    /// Fichiers de config + mods, packs et shaders.
    pub file_count: i32,
    /// Éléments à retélécharger à la main.
    #[serde(default)]
    pub missing_count: i32,
    /// RFC 3339.
    pub updated_at: String,
    /// Systèmes des appareils qui synchronisent cette instance (`windows`,
    /// `android`…). Vide face à une API d'avant ce champ.
    #[serde(default)]
    pub platforms: Vec<String>,
}

/// Un monde de l'instance. Sert au backup, qui est désormais seul à s'en
/// occuper — la sync ne touche plus aux mondes.
#[derive(Serialize, Clone)]
pub struct SaveInfo {
    pub name: String,
    pub updated_at: i64,
    pub size_bytes: u64,
}

/// Avancement d'un transfert. `phase` : scanning | comparing | uploading |
/// downloading | done.
#[derive(Serialize, Clone)]
pub struct SyncProgressEvent {
    pub phase: String,
    pub percent: u8,
    pub label: String,
}

/// Taille d'un dossier, récursivement. Les liens ne sont pas suivis : un
/// monde qui pointe ailleurs ne doit pas faire compter tout le disque.
pub(super) fn dir_size(path: &Path) -> u64 {
    let mut size = 0u64;
    let Ok(entries) = std::fs::read_dir(path) else { return 0 };
    for entry in entries.flatten() {
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_file() {
            size += meta.len();
        } else if meta.is_dir() {
            size += dir_size(&entry.path());
        }
    }
    size
}
