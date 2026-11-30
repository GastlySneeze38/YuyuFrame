//! Mods, packs et shaders : décrits pour être retéléchargés, jamais envoyés.
//!
//! Chaque fichier est cherché, dans l'ordre :
//!
//! 1. dans le **registre d'Horizon** (fichiers Horizon seulement), par SHA-256 ;
//! 2. chez **Modrinth**, par SHA-1 — mods, packs de ressources et shaders ;
//! 3. chez **CurseForge**, par empreinte murmur2, via LauncherAPI (la clé de
//!    leur API n'est pas dans le launcher). Un fichier dont l'auteur refuse
//!    les launchers tiers n'a pas d'adresse : il se télécharge à la main.
//!
//! Ce que personne ne connaît (jar posé à la main, pack décompressé en
//! dossier) n'est noté que par son nom, sa taille et son SHA-1 : l'interface
//! le montre comme « à retélécharger », et le reconnaît quand on le remet.
//!
//! Une recherche qui échoue fait échouer l'envoi : noter « non reconnu » un
//! mod que Modrinth connaît, parce que Modrinth n'a pas répondu, le ferait
//! disparaître de l'autre appareil.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::server as api;
use crate::state::SharedState;
use crate::sync::config::{self, LocalContent};
use crate::sync::doc::{ContentRef, Origin, SyncDoc};

pub(crate) const MODRINTH_CDN: &str = "https://cdn.modrinth.com/";
const CURSEFORGE_CDN: &[&str] = &["https://edge.forgecdn.net/", "https://media.forgecdn.net/", "https://mediafilez.forgecdn.net/"];
/// Empreintes par requête : une requête qui échoue ne doit pas emporter tout
/// un modpack avec elle.
const BATCH: usize = 100;

fn is_horizon_file(c: &LocalContent) -> bool {
    c.folder.starts_with("horizon-") || c.file.to_ascii_lowercase().ends_with(".hshader")
}

fn sha1_hex(data: &[u8]) -> String {
    use sha1::{Digest, Sha1};
    Sha1::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Décrit le contenu de l'instance. `previous` (le dernier bloc synchronisé)
/// évite de redemander ce qui n'a pas changé.
pub async fn describe(state: &SharedState, root: &Path, previous: Option<&SyncDoc>) -> Result<Vec<ContentRef>, String> {
    let local = {
        let root = root.to_path_buf();
        tokio::task::spawn_blocking(move || {
            config::list_content(&root)
                .into_iter()
                .map(|c| {
                    let sha1 = if c.is_dir { String::new() } else { crate::instances::mods::sha1_cached(&c.path) };
                    (c, sha1)
                })
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|e| e.to_string())?
    };

    // Ce qu'on sait déjà, par SHA-1 : un fichier inchangé garde sa référence.
    let known: HashMap<&str, &Origin> = previous
        .map(|d| d.refs.values().filter(|r| !r.sha1.is_empty() && r.origin != Origin::Unknown).map(|r| (r.sha1.as_str(), &r.origin)).collect())
        .unwrap_or_default();

    let mut found: HashMap<String, Origin> = HashMap::new();
    let pending = |found: &HashMap<String, Origin>| -> Vec<&(LocalContent, String)> {
        local.iter().filter(|(c, sha1)| !c.is_dir && !sha1.is_empty() && !found.contains_key(sha1) && !known.contains_key(sha1.as_str())).collect()
    };

    // 1. Registre d'Horizon.
    let horizon: Vec<(String, std::path::PathBuf)> =
        pending(&found).into_iter().filter(|(c, _)| is_horizon_file(c)).map(|(c, sha1)| (sha1.clone(), c.path.clone())).collect();
    if !horizon.is_empty() {
        let hashed: Vec<(String, String)> = tokio::task::spawn_blocking(move || {
            horizon
                .into_iter()
                .filter_map(|(sha1, path)| std::fs::read(path).ok().map(|d| (sha1, crate::sync::chunks::hex_sha256(&d))))
                .collect()
        })
        .await
        .map_err(|e| e.to_string())?;
        let ids = crate::minecraft::launcher::horizon::content::identify(&hashed.iter().map(|(_, h)| h.clone()).collect::<Vec<_>>()).await;
        for (sha1, sha256) in hashed {
            if let Some((project_id, version)) = ids.get(&sha256) {
                found.insert(sha1, Origin::Horizon { project_id: project_id.clone(), version: version.clone() });
            }
        }
    }

    // 2. Modrinth.
    let wanted: Vec<String> = pending(&found).into_iter().map(|(_, sha1)| sha1.clone()).collect::<HashSet<_>>().into_iter().collect();
    for batch in wanted.chunks(BATCH) {
        let resp = crate::net::api()
            .post("https://api.modrinth.com/v2/version_files")
            .json(&serde_json::json!({ "hashes": batch, "algorithm": "sha1" }))
            .send()
            .await
            .map_err(|_| "Modrinth ne répond pas : réessaie dans un instant".to_string())?;
        if !resp.status().is_success() {
            return Err(format!("Modrinth refuse la recherche ({}) : réessaie dans un instant", resp.status()));
        }
        let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        for (sha1, version) in json.as_object().into_iter().flatten() {
            let Some(file) = version["files"].as_array().and_then(|files| files.iter().find(|f| f["hashes"]["sha1"].as_str() == Some(sha1.as_str())))
            else {
                continue;
            };
            let (Some(project_id), Some(version_id), Some(url)) = (version["project_id"].as_str(), version["id"].as_str(), file["url"].as_str()) else {
                continue;
            };
            // Une adresse arbitraire dans un bloc synchronisé serait un
            // téléchargement fait à l'aveugle sur l'autre appareil.
            if url.starts_with(MODRINTH_CDN) {
                found.insert(sha1.clone(), Origin::Modrinth { project_id: project_id.into(), version_id: version_id.into(), url: url.into() });
            }
        }
    }

    // 3. CurseForge.
    let rest: Vec<(String, std::path::PathBuf)> = pending(&found).into_iter().map(|(c, sha1)| (sha1.clone(), c.path.clone())).collect();
    if !rest.is_empty() {
        let prints: Vec<(String, u32)> = tokio::task::spawn_blocking(move || {
            rest.into_iter()
                .filter_map(|(sha1, path)| std::fs::read(path).ok().map(|d| (sha1, crate::server::curseforge::curseforge_fingerprint(&d))))
                .collect()
        })
        .await
        .map_err(|e| e.to_string())?;
        let by_print: HashMap<u32, &str> = prints.iter().map(|(h, f)| (*f, h.as_str())).collect();
        for batch in prints.chunks(BATCH) {
            let body = serde_json::json!({ "fingerprints": batch.iter().map(|(_, f)| *f).collect::<Vec<_>>() });
            let value = api::post(state, "/curseforge/fingerprints", body)
                .await
                .map_err(|e| format!("CurseForge ne répond pas ({}) : réessaie dans un instant", e.message))?;
            for m in value["data"]["exactMatches"].as_array().into_iter().flatten() {
                let file = &m["file"];
                let (Some(print), Some(file_id), Some(mod_id)) = (file["fileFingerprint"].as_u64(), file["id"].as_u64(), file["modId"].as_u64()) else {
                    continue;
                };
                let Some(sha1) = by_print.get(&(print as u32)) else { continue };
                let url = file["downloadUrl"].as_str().filter(|u| CURSEFORGE_CDN.iter().any(|p| u.starts_with(p))).map(str::to_string);
                found.insert(sha1.to_string(), Origin::Curseforge { mod_id, file_id, url });
            }
        }
    }

    Ok(local
        .into_iter()
        .map(|(c, sha1)| {
            let origin = found.get(&sha1).cloned().or_else(|| known.get(sha1.as_str()).map(|o| (*o).clone())).unwrap_or(Origin::Unknown);
            ContentRef { folder: c.folder, file: c.file, size: c.size, sha1, origin }
        })
        .collect())
}

/// Un mod du jeu Java (pas un pack, pas un mod d'Horizon).
pub fn is_java_mod(r: &ContentRef) -> bool {
    r.folder == "mods"
}

/// Le fichier de la référence est-il déjà là, à l'identique ?
pub fn present(root: &Path, r: &ContentRef) -> bool {
    let Some(path) = config::content_path(root, &r.folder, &r.file) else { return false };
    if r.sha1.is_empty() {
        return path.exists();
    }
    std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() == r.size) && crate::instances::mods::sha1_cached(&path) == r.sha1
}

/// Ce que `install` n'a pas pu poser.
#[derive(Default, serde::Serialize, Clone, Debug)]
pub struct InstallReport {
    pub installed: usize,
    /// Fichiers qu'il faudra remettre à la main (inconnus, CurseForge sans
    /// téléchargement autorisé, ou devenus introuvables).
    pub failed: Vec<String>,
}

/// Télécharge ce qui manque. `report` reçoit (fait, total, fichier).
pub async fn install(
    app: &tauri::AppHandle,
    root: &Path,
    refs: &[ContentRef],
    report: &(dyn Fn(usize, usize, &str) + Send + Sync),
) -> InstallReport {
    let mut out = InstallReport::default();
    // Sur téléphone, jamais de mods Java (`mods/`) : seul Horizon y tourne,
    // et ses mods vivent dans `horizon-mods/`. Une référence Java n'arrive là
    // que par erreur ; elle reste dans le cloud, sans rien télécharger.
    let todo: Vec<&ContentRef> = refs
        .iter()
        .filter(|r| !(crate::security::phone::IS_PHONE && is_java_mod(r)))
        .filter(|r| !present(root, r))
        .collect();
    let total = todo.len();
    for (done, r) in todo.into_iter().enumerate() {
        report(done, total, &r.file);
        match fetch(app, r).await {
            Ok(bytes) if sha1_hex(&bytes) == r.sha1 => {
                let Some(path) = config::content_path(root, &r.folder, &r.file) else { continue };
                let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, &bytes));
                match written {
                    Ok(()) => out.installed += 1,
                    Err(e) => {
                        tracing::warn!("[Sync] écriture de {} impossible : {e}", r.file);
                        out.failed.push(r.key());
                    }
                }
            }
            Ok(_) => {
                tracing::warn!("[Sync] {} : empreinte inattendue, ignoré", r.file);
                out.failed.push(r.key());
            }
            Err(e) => {
                tracing::info!("[Sync] {} non retéléchargé : {e}", r.file);
                out.failed.push(r.key());
            }
        }
    }
    report(total, total, "");
    out
}

async fn fetch(app: &tauri::AppHandle, r: &ContentRef) -> Result<Vec<u8>, String> {
    let url = match &r.origin {
        Origin::Modrinth { url, .. } if url.starts_with(MODRINTH_CDN) => url.clone(),
        Origin::Curseforge { url: Some(url), .. } if CURSEFORGE_CDN.iter().any(|p| url.starts_with(p)) => url.clone(),
        Origin::Horizon { project_id, version } => {
            return crate::minecraft::launcher::horizon::content::fetch_version(app, project_id, version).await.map_err(|e| e.to_string());
        }
        _ => return Err("à retélécharger à la main".into()),
    };
    let resp = crate::net::files().get(&url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("{}", resp.status()));
    }
    resp.bytes().await.map(|b| b.to_vec()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizon_files_go_to_the_registry_first() {
        let c = |folder: &str, file: &str| LocalContent { folder: folder.into(), file: file.into(), path: Default::default(), size: 1, is_dir: false };
        assert!(is_horizon_file(&c("horizon-mods", "appleskin.hmod")));
        assert!(is_horizon_file(&c("shaderpacks", "montarc-1.7.1.hshader")));
        assert!(!is_horizon_file(&c("mods", "sodium.jar")));
    }

    #[test]
    fn a_folder_pack_is_present_when_the_folder_exists() {
        let root = std::env::temp_dir().join(format!("yuyu-refs-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("resourcepacks/marche")).unwrap();
        let r = ContentRef { folder: "resourcepacks".into(), file: "marche".into(), size: 0, sha1: String::new(), origin: Origin::Unknown };
        assert!(present(&root, &r));
        let other = ContentRef { file: "absent".into(), ..r };
        assert!(!present(&root, &other));
        std::fs::remove_dir_all(&root).ok();
    }
}
