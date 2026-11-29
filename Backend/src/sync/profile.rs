//! La sync du compte (2026-11-29) : ce qui n'appartient à aucune instance.
//!
//! - les **réglages du launcher** (le magasin du frontend : il les donne en
//!   texte `clé=valeur`, reçoit la version fusionnée et l'applique lui-même,
//!   en validant chaque valeur — `lib/launcherSettingsShare.ts`) ;
//! - les **comptes Minecraft hors ligne** : pseudo, UUID, et l'adresse de
//!   leur skin **quand il est publié** (une URL, ou l'adresse que MineSkin a
//!   obtenue). Jamais l'image : un skin seulement local reste sur cet appareil ;
//! - la **liste des skins portés** qui ont une adresse (les 20 plus récents par
//!   compte), jamais ceux qui ne sont qu'un fichier.
//!
//! Même moteur que les instances (`SyncDoc`, zstd, fusion réglage par réglage
//! avec la dernière version synchronisée de l'appareil, révision et 409), un
//! seul bloc par compte : quelques Ko, 32 Kio au plus côté serveur.
//!
//! Format : trois « fichiers » `clé=valeur` (fusionnés ligne par ligne,
//! `merge::kv_separator`) :
//! - `profile/launcher.properties` : `réglage=valeur` ;
//! - `profile/offline.properties` : `uuid=pseudo⇥adresse du skin⇥modèle` ;
//! - `profile/skins.properties` : `uuid.empreinte=modèle⇥adresse⇥origine`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;

use crate::account::minecraft::offline;
use crate::db;
use crate::server as api;
use crate::state::SharedState;
use crate::sync::doc::SyncDoc;
use crate::sync::merge::{self, Prefer};

const SETTINGS: &str = "profile/launcher.properties";
const OFFLINE: &str = "profile/offline.properties";
const SKINS: &str = "profile/skins.properties";
/// Skins gardés par compte dans le bloc : les plus récents.
const SKINS_PER_ACCOUNT: usize = 20;
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);
const ATTEMPTS: usize = 3;

fn state_path() -> PathBuf {
    crate::paths::root().join("sync-profile.json")
}
fn base_path() -> PathBuf {
    crate::paths::root().join("sync-profile-base.bin")
}

/// Ce que le frontend reçoit : les réglages fusionnés à appliquer, et s'il
/// faut relire la liste des comptes.
#[derive(Serialize, Default)]
pub struct ProfileOutcome {
    /// `None` : pas de sync (pas d'abonnement, interrupteur coupé).
    pub settings: Option<String>,
    pub accounts_changed: bool,
    /// Comptes hors ligne et skins changés par un autre appareil (pour la
    /// notification « mis à jour depuis un autre appareil »).
    pub accounts: usize,
    pub skins: usize,
}

/// Lignes qui diffèrent entre deux versions d'un fichier du profil.
fn changed_lines(before: &SyncDoc, after: &SyncDoc, path: &str) -> usize {
    let (b, a) = (read_kv(before.files.get(path)), read_kv(after.files.get(path)));
    b.keys().chain(a.keys()).collect::<std::collections::BTreeSet<_>>().into_iter().filter(|k| b.get(*k) != a.get(*k)).count()
}

/// Une seule sync du profil à la fois : le frontend en demande une à chaque
/// réglage changé.
fn lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(Default::default)
}

// ── Lire ce qui est sur cet appareil ─────────────────────────────────────────

fn kv_file(map: &BTreeMap<String, String>) -> Vec<u8> {
    let mut out = String::new();
    for (k, v) in map {
        out.push_str(k);
        out.push('=');
        out.push_str(v);
        out.push('\n');
    }
    out.into_bytes()
}

fn read_kv(bytes: Option<&Vec<u8>>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in String::from_utf8_lossy(bytes.map(Vec::as_slice).unwrap_or_default()).lines() {
        if let Some((k, v)) = line.split_once('=') {
            if !k.is_empty() {
                map.insert(k.to_string(), v.to_string());
            }
        }
    }
    map
}

/// Une valeur sans retour à la ligne ni tabulation (séparateurs du format).
fn clean(v: &str) -> String {
    v.chars().filter(|c| *c != '\n' && *c != '\r' && *c != '\t').collect()
}

/// L'adresse publique du skin d'un compte, s'il en a une : une URL choisie,
/// ou celle que MineSkin a obtenue pour un fichier. `None` = skin seulement
/// sur cet appareil (ou aucun).
fn published_skin(skin: &db::SkinRef) -> Option<String> {
    if skin.kind == "url" && skin.source.starts_with("https://") {
        return Some(skin.source.clone());
    }
    skin.hosted.clone().filter(|h| h.starts_with("https://"))
}

fn short_hash(s: &str) -> String {
    crate::sync::chunks::hex_sha256(s.as_bytes())[..10].to_string()
}

fn local_doc(conn: &rusqlite::Connection, settings: &str) -> Result<SyncDoc, String> {
    let mut doc = SyncDoc::default();

    // Réglages : tels que le frontend les donne, une ligne par réglage.
    let settings: BTreeMap<String, String> = read_kv(Some(&settings.as_bytes().to_vec()));
    doc.files.insert(SETTINGS.into(), kv_file(&settings));

    // Comptes hors ligne.
    let mut offline = BTreeMap::new();
    for row in db::list_mc_sessions(conn).map_err(|e| e.to_string())?.into_iter().filter(|r| r.is_offline) {
        let skin = db::get_skin_ref(conn, &row.mc_uuid).map_err(|e| e.to_string())?;
        let (url, variant) = skin
            .as_ref()
            .and_then(|s| published_skin(s).map(|u| (u, s.variant.clone())))
            .unwrap_or_default();
        offline.insert(row.mc_uuid.clone(), format!("{}\t{}\t{}", clean(&row.mc_username), clean(&url), clean(&variant)));
    }
    doc.files.insert(OFFLINE.into(), kv_file(&offline));

    // Skins portés qui ont une adresse, les plus récents de chaque compte.
    let mut skins = BTreeMap::new();
    let mut stmt = conn
        .prepare(
            "SELECT mc_uuid, source, variant, origin FROM skin_history
             WHERE kind = 'url' AND source LIKE 'https://%'
             ORDER BY mc_uuid, last_used_at DESC, id DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))
        .map_err(|e| e.to_string())?;
    let mut per_account: BTreeMap<String, usize> = BTreeMap::new();
    for row in rows.flatten() {
        let (uuid, url, variant, origin) = row;
        let n = per_account.entry(uuid.clone()).or_default();
        if *n >= SKINS_PER_ACCOUNT {
            continue;
        }
        *n += 1;
        skins.insert(format!("{uuid}.{}", short_hash(&format!("{variant}|{url}"))), format!("{}\t{}\t{}", clean(&variant), clean(&url), clean(&origin)));
    }
    doc.files.insert(SKINS.into(), kv_file(&skins));
    Ok(doc)
}

// ── Appliquer ce qui vient d'ailleurs ────────────────────────────────────────

/// Écrit dans la base ce qui distingue `merged` de `local` (comptes hors
/// ligne et skins). Rend `true` si la liste des comptes a changé.
fn apply(conn: &rusqlite::Connection, local: &SyncDoc, merged: &SyncDoc) -> Result<bool, String> {
    let mut accounts_changed = false;

    let (before, after) = (read_kv(local.files.get(OFFLINE)), read_kv(merged.files.get(OFFLINE)));
    let active = db::get_active_mc_uuid(conn).map_err(|e| e.to_string())?;
    for (uuid, value) in &after {
        if before.get(uuid) == Some(value) {
            continue;
        }
        let mut parts = value.split('\t');
        let (name, url, variant) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or("classic"));
        // Mêmes règles qu'à l'ajout à la main (`mc_add_offline`), et l'UUID
        // doit être celui que le jeu calcule pour ce pseudo : un bloc ne peut
        // pas glisser un compte qui ne correspond à rien.
        let valid = !name.is_empty() && name.len() <= 16 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid || offline::offline_uuid(name) != *uuid {
            continue;
        }
        // Un compte Microsoft du même UUID n'est jamais écrasé par un compte
        // hors ligne venu d'ailleurs.
        if db::get_mc_session(conn, uuid).map_err(|e| e.to_string())?.is_some_and(|r| !r.is_offline) {
            continue;
        }
        db::upsert_mc_session(conn, name, uuid, "offline", "", offline::NEVER_EXPIRES, true).map_err(|e| e.to_string())?;
        if url.starts_with("https://") {
            let variant = if variant == "slim" { "slim" } else { "classic" };
            // Une adresse de Mojang est déjà « publiée » pour les serveurs de jeu.
            let hosted = url.starts_with("https://textures.minecraft.net/").then(|| url.to_string());
            let skin = db::SkinRef { kind: "url".into(), source: url.into(), variant: variant.into(), origin: "sync".into(), hosted };
            db::set_skin_ref(conn, uuid, &skin).map_err(|e| e.to_string())?;
        }
        accounts_changed = true;
    }
    for uuid in before.keys().filter(|u| !after.contains_key(*u)) {
        // Supprimé sur un autre appareil. Jamais le compte actif : on ne
        // retire pas sous les pieds le compte avec lequel on joue.
        if active.as_deref() == Some(uuid.as_str()) {
            continue;
        }
        if db::get_mc_session(conn, uuid).map_err(|e| e.to_string())?.is_some_and(|r| r.is_offline) {
            db::delete_mc_session(conn, uuid).map_err(|e| e.to_string())?;
            accounts_changed = true;
        }
    }

    let (before, after) = (read_kv(local.files.get(SKINS)), read_kv(merged.files.get(SKINS)));
    for (key, value) in &after {
        if before.contains_key(key) {
            continue;
        }
        let uuid = key.split('.').next().unwrap_or("");
        let mut parts = value.split('\t');
        let (variant, url, origin) = (parts.next().unwrap_or("classic"), parts.next().unwrap_or(""), parts.next().unwrap_or("url"));
        if uuid.is_empty() || !url.starts_with("https://") {
            continue;
        }
        crate::account::skins::history::remember(conn, uuid, "url", url, variant, origin).map_err(|e| e.to_string())?;
    }
    for (key, value) in before.iter().filter(|(k, _)| !after.contains_key(*k)) {
        let uuid = key.split('.').next().unwrap_or("");
        let mut parts = value.split('\t');
        let (variant, url) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        conn.execute(
            "DELETE FROM skin_history WHERE mc_uuid = ?1 AND kind = 'url' AND source = ?2 AND variant = ?3",
            rusqlite::params![uuid, url, variant],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(accounts_changed)
}

// ── Le serveur ───────────────────────────────────────────────────────────────

/// `(bloc, révision)`. Le bloc vaut `base` si le serveur répond 304.
async fn fetch(state: &SharedState, known: Option<(i64, &SyncDoc)>) -> Result<(Option<SyncDoc>, i64), String> {
    let path = match known {
        Some((revision, _)) => format!("/sync/profile?known={revision}"),
        None => "/sync/profile".to_string(),
    };
    let (bytes, revision) = api::get_bytes(state, &path, "x-sync-revision", TIMEOUT).await.map_err(String::from)?;
    let revision = revision.and_then(|r| r.parse().ok()).unwrap_or(0);
    match bytes {
        None => match known {
            Some((r, doc)) if r == revision => Ok((Some(doc.clone()), revision)),
            _ => Box::pin(fetch(state, None)).await,
        },
        Some(b) if b.is_empty() => Ok((None, revision)),
        Some(b) => Ok((Some(SyncDoc::decode(&b)?), revision)),
    }
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct LocalState {
    revision: i64,
}

fn load_base() -> (i64, Option<SyncDoc>) {
    let revision = std::fs::read(state_path()).ok().and_then(|d| serde_json::from_slice::<LocalState>(&d).ok()).map_or(0, |s| s.revision);
    let base = std::fs::read(base_path()).ok().and_then(|d| SyncDoc::decode(&d).ok());
    (revision, base)
}

fn save_base(revision: i64, base: Option<&[u8]>) -> std::io::Result<()> {
    if let Some(bytes) = base {
        std::fs::write(base_path(), bytes)?;
    }
    std::fs::write(state_path(), serde_json::to_vec(&LocalState { revision })?)
}

/// Une sync du profil. `prefer` : `Remote` au démarrage (prendre ce qui a
/// changé ailleurs), `Local` après un changement fait ici.
pub async fn run(state: &SharedState, settings: &str, prefer: Prefer) -> Result<ProfileOutcome, String> {
    if !super::push_pull::can_sync(state).await || !super::push_pull::auto_enabled(state).await {
        return Ok(ProfileOutcome::default());
    }
    let _guard = lock().lock().await;
    let (mut revision, base) = tokio::task::spawn_blocking(load_base).await.map_err(|e| e.to_string())?;

    for _ in 0..ATTEMPTS {
        let known = base.as_ref().filter(|_| revision > 0).map(|b| (revision, b));
        let (remote, remote_revision) = fetch(state, known).await?;
        revision = remote_revision;

        let (local, accounts_changed, merged) = {
            let s = state.read().await;
            let conn = s.db.lock().await;
            let local = local_doc(&conn, settings)?;
            let empty = SyncDoc::default();
            let merged = merge::merge(base.as_ref(), &local, remote.as_ref().unwrap_or(&empty), prefer);
            let changed = apply(&conn, &local, &merged)?;
            (local, changed, merged)
        };
        let (accounts, skins) = (changed_lines(&local, &merged, OFFLINE), changed_lines(&local, &merged, SKINS));

        let unchanged = remote.as_ref() == Some(&merged);
        if unchanged && base.as_ref() == Some(&merged) {
            tokio::task::spawn_blocking(move || save_base(revision, None)).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        } else {
            let bytes = merged.encode()?;
            if !unchanged {
                let query = [("base_revision", revision.to_string())];
                match api::put_bytes(state, "/sync/profile", &query, bytes.clone(), TIMEOUT).await {
                    Ok(v) => revision = v["revision"].as_i64().unwrap_or(revision + 1),
                    Err(e) if e.code == "conflict" => continue,
                    Err(e) => return Err(String::from(e)),
                }
            }
            tokio::task::spawn_blocking(move || save_base(revision, Some(&bytes)))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())?;
        }
        let settings = String::from_utf8_lossy(merged.files.get(SETTINGS).map(Vec::as_slice).unwrap_or_default()).into_owned();
        return Ok(ProfileOutcome { settings: Some(settings), accounts_changed, accounts, skins });
    }
    Err("Un autre appareil envoie en même temps : réessaie dans un instant".into())
}

/// Commande : le frontend donne ses réglages, reçoit la version fusionnée.
#[tauri::command]
pub async fn sync_profile(state: tauri::State<'_, SharedState>, settings: String, from_here: bool) -> Result<ProfileOutcome, String> {
    run(&state, &settings, if from_here { Prefer::Local } else { Prefer::Remote }).await
}

// ── Ce que l'écran Sync montre du profil ─────────────────────────────────────

#[derive(Serialize)]
pub struct OfflineView {
    pub uuid: String,
    pub name: String,
    /// Adresse du skin publié, vide sinon.
    pub skin_url: String,
    pub variant: String,
}

#[derive(Serialize)]
pub struct SkinView {
    pub uuid: String,
    pub url: String,
    pub variant: String,
}

#[derive(Serialize)]
pub struct ProfileView {
    /// Une sync du profil a déjà eu lieu sur cet appareil.
    pub synced: bool,
    /// Poids du bloc compressé, ce qu'il prend sur le serveur.
    pub bytes: usize,
    pub revision: i64,
    /// `(réglage, valeur)` tels qu'ils voyagent.
    pub settings: Vec<(String, String)>,
    pub offline: Vec<OfflineView>,
    pub skins: Vec<SkinView>,
}

/// La dernière version synchronisée du profil sur cet appareil (celle qu'il a
/// envoyée ou reçue), lue sur le disque : rien n'est demandé au serveur.
#[tauri::command]
pub async fn sync_profile_view() -> Result<ProfileView, String> {
    tokio::task::spawn_blocking(|| {
        let bytes = std::fs::read(base_path()).ok();
        let revision = std::fs::read(state_path()).ok().and_then(|d| serde_json::from_slice::<LocalState>(&d).ok()).map_or(0, |s| s.revision);
        let doc = bytes.as_deref().and_then(|b| SyncDoc::decode(b).ok());
        let Some(doc) = doc else {
            return ProfileView { synced: false, bytes: 0, revision, settings: Vec::new(), offline: Vec::new(), skins: Vec::new() };
        };
        let settings = read_kv(doc.files.get(SETTINGS)).into_iter().collect();
        let offline = read_kv(doc.files.get(OFFLINE))
            .into_iter()
            .map(|(uuid, v)| {
                let mut p = v.split('\t');
                OfflineView {
                    uuid,
                    name: p.next().unwrap_or("").to_string(),
                    skin_url: p.next().unwrap_or("").to_string(),
                    variant: p.next().unwrap_or("classic").to_string(),
                }
            })
            .collect();
        let skins = read_kv(doc.files.get(SKINS))
            .into_iter()
            .map(|(key, v)| {
                let mut p = v.split('\t');
                let variant = p.next().unwrap_or("classic").to_string();
                SkinView { uuid: key.split('.').next().unwrap_or("").to_string(), url: p.next().unwrap_or("").to_string(), variant }
            })
            .collect();
        ProfileView { synced: true, bytes: bytes.map_or(0, |b| b.len()), revision, settings, offline, skins }
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_file_round_trips() {
        let mut m = BTreeMap::new();
        m.insert("uiScale".to_string(), "110".to_string());
        m.insert("accentColor".to_string(), "teal".to_string());
        let bytes = kv_file(&m);
        assert_eq!(read_kv(Some(&bytes)), m);
    }

    #[test]
    fn only_published_skins_travel() {
        let url = db::SkinRef { kind: "url".into(), source: "https://a.test/s.png".into(), variant: "slim".into(), origin: "url".into(), hosted: None };
        assert_eq!(published_skin(&url).as_deref(), Some("https://a.test/s.png"));
        let local = db::SkinRef { kind: "local".into(), source: "abc.png".into(), variant: "classic".into(), origin: "file".into(), hosted: None };
        assert_eq!(published_skin(&local), None, "un fichier seulement local ne part jamais");
        let hosted = db::SkinRef { hosted: Some("https://textures.minecraft.net/texture/x".into()), ..local };
        assert_eq!(published_skin(&hosted).as_deref(), Some("https://textures.minecraft.net/texture/x"));
    }
}
