//! Découpe en morceaux adressés par leur contenu : le format des sauvegardes
//! locales (`crate::backup`).
//!
//! Chaque fichier est coupé en morceaux de 16 Mio au plus, identifiés par leur
//! SHA-256 : dix sauvegardes d'un monde où peu de régions changent ne coûtent
//! guère plus que la première, les morceaux communs n'étant rangés qu'une fois.
//!
//! Ce module servait aussi à envoyer les instances au serveur ; depuis le
//! 2026-11-28 la cloud sync n'envoie plus aucun fichier de jeu
//! (`crate::sync::doc`), et les sauvegardes restent sur le PC.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Taille maximale d'un morceau.
pub const CHUNK_SIZE: usize = 16 * 1024 * 1024;

/// Un fichier tel que le manifeste d'une sauvegarde le décrit.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FileEntry {
    /// Chemin relatif à la racine, séparateurs « / ».
    pub path: String,
    pub size: i64,
    /// SHA-256 de chaque morceau, dans l'ordre.
    pub chunks: Vec<String>,
}

// ── Lecture du disque ────────────────────────────────────────────────────────

/// Normalise un chemin relatif en chemin de manifeste (« mods/sodium.jar »).
/// Rend `None` pour un lien ou un « .. », qui écriraient hors de l'instance.
pub fn manifest_path(root: &Path, file: &Path) -> Option<String> {
    let relative = file.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for part in relative.components() {
        match part {
            std::path::Component::Normal(p) => parts.push(p.to_str()?.to_string()),
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Parcourt `root` et construit le manifeste des dossiers demandés.
///
/// `include` liste les premiers niveaux à prendre (« mods », « config »…).
/// Vide = tout le dossier. `skip` écarte des noms de dossier n'importe où
/// dans l'arborescence.
pub fn scan(root: &Path, include: &[String], skip: &[&str]) -> std::io::Result<Vec<FileEntry>> {
    let mut out = Vec::new();
    let roots: Vec<PathBuf> = if include.is_empty() {
        vec![root.to_path_buf()]
    } else {
        include.iter().map(|d| root.join(d)).collect()
    };
    for start in roots {
        if start.is_file() {
            if let Some(entry) = entry_of(root, &start)? {
                out.push(entry);
            }
        } else if start.is_dir() {
            walk(root, &start, skip, &mut out)?;
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

fn walk(root: &Path, dir: &Path, skip: &[&str], out: &mut Vec<FileEntry>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        // `symlink_metadata` : on ne suit jamais un lien, qui pourrait sortir
        // de l'instance et embarquer n'importe quoi du disque.
        let meta = std::fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if skip.iter().any(|s| s.eq_ignore_ascii_case(&name)) {
            continue;
        }
        if meta.is_dir() {
            walk(root, &path, skip, out)?;
        } else if meta.is_file() {
            if let Some(file) = entry_of(root, &path)? {
                out.push(file);
            }
        }
    }
    Ok(())
}

fn entry_of(root: &Path, file: &Path) -> std::io::Result<Option<FileEntry>> {
    let Some(path) = manifest_path(root, file) else { return Ok(None) };
    let data = std::fs::read(file)?;
    Ok(Some(FileEntry { path, size: data.len() as i64, chunks: hash_chunks(&data) }))
}

/// Empreintes des morceaux d'un contenu. Un fichier vide n'a aucun morceau.
pub fn hash_chunks(data: &[u8]) -> Vec<String> {
    data.chunks(CHUNK_SIZE).map(hex_sha256).collect()
}

pub fn hex_sha256(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yuyu-chunks-{name}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_empty_file_has_no_chunk() {
        assert!(hash_chunks(b"").is_empty());
        assert_eq!(hash_chunks(b"a").len(), 1);
    }

    #[test]
    fn identical_content_gives_identical_chunks() {
        assert_eq!(hash_chunks(b"sodium"), hash_chunks(b"sodium"));
        assert_ne!(hash_chunks(b"sodium"), hash_chunks(b"iris"));
    }

    #[test]
    fn scan_keeps_only_the_requested_folders() {
        let root = temp_dir("scan");
        for (dir, file) in [("mods", "sodium.jar"), ("config", "sodium.json"), ("saves", "level.dat")] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join(file), b"x").unwrap();
        }
        let files = scan(&root, &["mods".into(), "config".into()], &[]).unwrap();
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, vec!["config/sodium.json", "mods/sodium.jar"]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn scan_skips_what_it_is_told_to() {
        let root = temp_dir("skip");
        std::fs::create_dir_all(root.join("mods")).unwrap();
        std::fs::create_dir_all(root.join("logs")).unwrap();
        std::fs::write(root.join("mods/a.jar"), b"x").unwrap();
        std::fs::write(root.join("logs/latest.log"), b"x").unwrap();
        let files = scan(&root, &[], &["logs"]).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "mods/a.jar");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn manifest_paths_use_forward_slashes_and_stay_inside() {
        let root = Path::new("C:/instances/coco");
        assert_eq!(manifest_path(root, Path::new("C:/instances/coco/mods/a.jar")).as_deref(), Some("mods/a.jar"));
        assert!(manifest_path(root, Path::new("C:/instances/autre/a.jar")).is_none());
    }
}
