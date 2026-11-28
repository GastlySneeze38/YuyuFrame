//! Ce qu'une instance synchronise, lu et écrit sur le disque.
//!
//! Deux sortes de choses :
//!
//! - la **config**, envoyée en entier : `config/`, les fichiers d'options à la
//!   racine, les réglages des shaders (`shaderpacks/*.txt`) et les options du
//!   client intégré, qui vivent hors de l'instance (`CLIENT_OPTIONS`) ;
//! - le **contenu** (mods, packs, shaders), jamais envoyé : seulement décrit,
//!   pour être retéléchargé (`crate::sync::refs`).
//!
//! Les mondes, les journaux et les caches ne partent jamais.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Dossiers dont le contenu se décrit par référence.
pub const CONTENT_DIRS: [&str; 5] = ["mods", "resourcepacks", "shaderpacks", "horizon-mods", "horizon-native-mods"];

/// Les options du client intégré : un fichier du launcher, hors du dossier de
/// l'instance (`instances::settings::agent_options`). Le `@` le distingue
/// d'un vrai chemin.
pub const CLIENT_OPTIONS: &str = "@client.properties";

/// Fichiers de config à la racine de l'instance.
const ROOT_FILES: [&str; 6] = ["options.txt", "optionsof.txt", "optionsshaders.txt", "servers.dat", "horizon-mods.txt", "horizon-graphics.txt"];

/// Jamais synchronisé, même dans `config/` : régénéré par le jeu.
const SKIP_DIRS: [&str; 5] = ["logs", "crash-reports", "cache", ".git", "natives"];

/// Un fichier de config plus gros que ça n'est pas un réglage (cache, base de
/// données d'un mod) : il ne part pas, et l'écran le signale.
pub const MAX_CONFIG_FILE: u64 = 1024 * 1024;

/// Un fichier de contenu de l'instance.
#[derive(Clone, Debug)]
pub struct LocalContent {
    pub folder: String,
    pub file: String,
    pub path: PathBuf,
    pub size: u64,
    /// Un pack décompressé en dossier : personne ne peut le reconnaître.
    pub is_dir: bool,
}

/// Ce que la lecture a écarté, à montrer à l'utilisateur.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Skipped {
    pub path: String,
    pub size: u64,
}

fn real_path(root: &Path, instance_id: &str, path: &str) -> Option<PathBuf> {
    if path == CLIENT_OPTIONS {
        return Some(crate::instances::settings::agent_options::config_path(instance_id));
    }
    if path.starts_with('@') || !crate::sync::doc::safe_path(path) {
        return None;
    }
    Some(root.join(path.replace('/', std::path::MAIN_SEPARATOR_STR)))
}

/// Est-ce un fichier de config qu'on synchronise ? Sert aussi à refuser, à
/// l'arrivée, un chemin qu'un bloc n'a rien à écrire (un `.jar` dans
/// `config/` passerait, un `mods/x.jar` non).
pub fn is_config_path(path: &str) -> bool {
    if path == CLIENT_OPTIONS || ROOT_FILES.contains(&path) {
        return true;
    }
    if let Some(rest) = path.strip_prefix("config/") {
        return !rest.split('/').any(|seg| SKIP_DIRS.iter().any(|s| s.eq_ignore_ascii_case(seg)));
    }
    // Réglages d'un shader : `shaderpacks/BSL_v10.zip.txt`, à côté du shader.
    if let Some(name) = path.strip_prefix("shaderpacks/") {
        return !name.contains('/') && name.to_ascii_lowercase().ends_with(".txt");
    }
    false
}

/// Lit la config de l'instance.
pub fn read_config(root: &Path, instance_id: &str) -> (BTreeMap<String, Vec<u8>>, Vec<Skipped>) {
    let mut files = BTreeMap::new();
    let mut skipped = Vec::new();
    let mut take = |path: String, real: &Path| {
        let Ok(meta) = std::fs::symlink_metadata(real) else { return };
        if !meta.is_file() {
            return;
        }
        if meta.len() > MAX_CONFIG_FILE {
            skipped.push(Skipped { path, size: meta.len() });
            return;
        }
        if let Ok(data) = std::fs::read(real) {
            // Les icônes des serveurs font l'essentiel du fichier (jusqu'à
            // 40 Ko mesurés), et le jeu les redemande seul : elles ne partent
            // pas. Lu ainsi à chaque fois, le fichier ne paraît pas changé
            // tant que la liste ne l'est pas.
            let data = if path == "servers.dat" { crate::minecraft::launcher::servers_without_icons(&data).unwrap_or(data) } else { data };
            files.insert(path, data);
        }
    };

    for name in ROOT_FILES {
        take(name.to_string(), &root.join(name));
    }
    take(CLIENT_OPTIONS.to_string(), &crate::instances::settings::agent_options::config_path(instance_id));
    if let Ok(entries) = std::fs::read_dir(root.join("shaderpacks")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let path = format!("shaderpacks/{name}");
            if is_config_path(&path) {
                take(path, &entry.path());
            }
        }
    }
    if let Ok(list) = crate::sync::chunks::scan(root, &["config".to_string()], &SKIP_DIRS) {
        for f in list {
            if is_config_path(&f.path) {
                if let Some(real) = real_path(root, instance_id, &f.path) {
                    take(f.path, &real);
                }
            }
        }
    }
    (files, skipped)
}

/// Écrit (ou supprime, si `data` est `None`) un fichier de config.
pub fn write_config(root: &Path, instance_id: &str, path: &str, data: Option<&[u8]>) -> std::io::Result<()> {
    if !is_config_path(path) {
        return Ok(());
    }
    let Some(real) = real_path(root, instance_id, path) else { return Ok(()) };
    match data {
        Some(data) => {
            if let Some(parent) = real.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(real, data)
        }
        None => match std::fs::remove_file(real) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
}

/// Un fichier de ce dossier est-il du contenu (et pas, par exemple, les
/// réglages d'un shader ou un fichier caché) ?
fn is_content(folder: &str, name: &str, is_dir: bool) -> bool {
    if name.starts_with('.') {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    match folder {
        "mods" => !is_dir && (lower.ends_with(".jar") || lower.ends_with(".jar.disabled")),
        "resourcepacks" => is_dir || lower.ends_with(".zip") || lower.ends_with(".zip.disabled"),
        "shaderpacks" => is_dir || lower.ends_with(".zip") || lower.ends_with(".hshader"),
        "horizon-mods" | "horizon-native-mods" => !is_dir && (lower.ends_with(".hmod") || lower.ends_with(".hmod.disabled")),
        _ => false,
    }
}

/// Liste les mods, packs et shaders de l'instance.
pub fn list_content(root: &Path) -> Vec<LocalContent> {
    let mut out = Vec::new();
    for folder in CONTENT_DIRS {
        let Ok(entries) = std::fs::read_dir(root.join(folder)) else { continue };
        for entry in entries.flatten() {
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            let Some(file) = entry.file_name().to_str().map(str::to_string) else { continue };
            if !is_content(folder, &file, meta.is_dir()) {
                continue;
            }
            out.push(LocalContent { folder: folder.into(), path: entry.path(), size: if meta.is_dir() { 0 } else { meta.len() }, is_dir: meta.is_dir(), file });
        }
    }
    out.sort_by(|a, b| (&a.folder, &a.file).cmp(&(&b.folder, &b.file)));
    out
}

/// Chemin d'un contenu sur le disque.
pub fn content_path(root: &Path, folder: &str, file: &str) -> Option<PathBuf> {
    (CONTENT_DIRS.contains(&folder) && crate::sync::doc::plain_name(file)).then(|| root.join(folder).join(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_settings_are_config() {
        for ok in ["options.txt", "servers.dat", "config/sodium.json", "config/a/b.toml", "shaderpacks/BSL.zip.txt", CLIENT_OPTIONS] {
            assert!(is_config_path(ok), "{ok}");
        }
        for no in ["mods/sodium.jar", "saves/Monde/level.dat", "config/logs/x.log", "shaderpacks/BSL.zip", "resourcepacks/a.zip", "@autre"] {
            assert!(!is_config_path(no), "{no}");
        }
    }

    /// Taille réelle de la config de vraies instances, sans les références :
    /// `YF_SYNC_MEASURE=<dossier instances> cargo test --lib mesure_config_sync -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn mesure_config_sync() {
        let dir = std::env::var("YF_SYNC_MEASURE").expect("YF_SYNC_MEASURE");
        let mut total = 0;
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let id = entry.file_name().to_string_lossy().to_string();
            let (files, skipped) = read_config(&entry.path(), &id);
            let doc = crate::sync::doc::SyncDoc { files, refs: Default::default() };
            let size = doc.encode().unwrap().len();
            total += size;
            println!("{id:30} {:4} fichiers  {:6} o compressés  {} écartés", doc.files.len(), size, skipped.len());
        }
        println!("total {total} o");
    }

    #[test]
    fn content_is_recognised_by_folder() {
        assert!(is_content("mods", "sodium.jar", false));
        assert!(is_content("mods", "iris.jar.disabled", false));
        assert!(!is_content("mods", "notes.txt", false));
        assert!(is_content("resourcepacks", "marche", true), "un pack décompressé compte");
        assert!(!is_content("shaderpacks", "BSL.zip.txt", false), "ce sont des réglages, pas un shader");
        assert!(is_content("shaderpacks", "montarc.hshader", false));
        assert!(!is_content("mods", ".cache", false));
    }
}
