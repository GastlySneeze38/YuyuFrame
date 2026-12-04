//! Synchronisation de la config d'une instance entre appareils (PC, téléphone).
//!
//! Refonte du 2026-11-28 (`crate::sync::doc`) : seule la config part, le
//! contenu est décrit pour être retéléchargé. Envoyer et récupérer font la même
//! chose — relire le serveur, fusionner réglage par réglage avec ce qui est sur
//! le disque (`crate::sync::merge`), appliquer, renvoyer si besoin — et ne
//! diffèrent que par le côté qui gagne un vrai conflit.
//!
//! Chaque appareil garde, dans l'instance, la dernière version synchronisée
//! (`BASE_FILE`) : c'est elle qui permet de savoir qui a changé quoi.
//!
//! Une instance déjà synchronisée sur cet appareil l'est aussi toute seule :
//! avant chaque lancement (pour prendre ce qui a été changé ailleurs, depuis
//! le téléphone par exemple) et à la fin de la partie (`auto`).
//!
//! **Les mondes ne sont jamais synchronisés** : deux appareils sur lesquels
//! on a joué donnent deux versions d'un même monde, qu'aucune fusion ne
//! réconcilie. Les sauvegardes (`crate::backup`) restent sur le PC.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::Emitter;

use super::archive::{dir_size, SaveInfo, SyncInstance, SyncProgressEvent};
use crate::instances::crud::instance_dir;
use crate::server as api;
use crate::state::SharedState;
use crate::sync::config::{self, Skipped};
use crate::sync::doc::{ContentRef, Origin, SyncDoc};
use crate::sync::merge::{self, Prefer};
use crate::sync::refs;

/// Même valeur que `ACCOUNT_MAX` côté serveur.
const ACCOUNT_MAX: usize = 600 * 1024;
const STATE_FILE: &str = ".yuyuframe/sync.json";
const BASE_FILE: &str = ".yuyuframe/sync-base.bin";
const LINK_FILE: &str = ".yuyuframe/sync-link.json";
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
/// Envois retentés quand un autre appareil a envoyé entre-temps.
const ATTEMPTS: usize = 3;

fn progress(app: &tauri::AppHandle, phase: &str, percent: u8, label: String) {
    let _ = app.emit("sync_progress", SyncProgressEvent { phase: phase.into(), percent, label });
}

// ── État local ───────────────────────────────────────────────────────────────

/// Ce que cet appareil sait de la synchronisation d'une instance.
#[derive(Serialize, Deserialize, Default, Clone)]
struct LocalState {
    sync_id: i64,
    revision: i64,
    /// Mods, packs et shaders du bloc absents de cet appareil (inconnus, ou
    /// impossibles à retélécharger) : gardés dans le bloc, sinon l'appareil
    /// les ferait disparaître des autres en renvoyant.
    #[serde(default)]
    missing: Vec<ContentRef>,
    /// Dernière synchronisation réussie sur cet appareil (secondes Unix).
    #[serde(default)]
    synced_at: i64,
}

/// Pourquoi une instance n'a pas pu se synchroniser, gardé en mémoire pour
/// l'écran (`sync_overview`). `kind` : `quota` (plus de place pour une
/// instance de plus), `too_big`, `offline`, `other`.
#[derive(Serialize, Clone)]
pub struct SyncIssue {
    pub kind: &'static str,
    pub message: String,
}

fn issues() -> &'static std::sync::Mutex<HashMap<String, SyncIssue>> {
    static ISSUES: std::sync::OnceLock<std::sync::Mutex<HashMap<String, SyncIssue>>> = std::sync::OnceLock::new();
    ISSUES.get_or_init(Default::default)
}

/// Instances en cours de synchronisation : un lancement et la passe du
/// démarrage ne travaillent jamais sur la même en même temps.
fn busy() -> &'static std::sync::Mutex<BTreeSet<String>> {
    static BUSY: std::sync::OnceLock<std::sync::Mutex<BTreeSet<String>>> = std::sync::OnceLock::new();
    BUSY.get_or_init(Default::default)
}

fn take(instance_id: &str) -> bool {
    busy().lock().unwrap().insert(instance_id.to_string())
}

/// Le `code` d'une erreur du serveur (sérialisée en JSON), s'il y en a un.
fn error_code(error: &str) -> Option<String> {
    serde_json::from_str::<api::error::ApiError>(error).ok().map(|e| e.code)
}

/// En deçà, la passe du démarrage laisse une instance tranquille.
const RECENT_SECS: i64 = 5 * 60;

/// Passe sur toutes les instances en cours (`sync_all`).
static SWEEPING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn load_state(root: &Path, sync_id: i64) -> (LocalState, Option<SyncDoc>) {
    let state: Option<LocalState> = std::fs::read(root.join(STATE_FILE)).ok().and_then(|d| serde_json::from_slice(&d).ok());
    match state {
        Some(s) if s.sync_id == sync_id => {
            let base = std::fs::read(root.join(BASE_FILE)).ok().and_then(|d| SyncDoc::decode(&d).ok());
            (s, base)
        }
        _ => (LocalState { sync_id, ..Default::default() }, None),
    }
}

fn save_state(root: &Path, state: &LocalState, base: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(root.join(".yuyuframe"))?;
    std::fs::write(root.join(BASE_FILE), base)?;
    save_state_only(root, state)
}

/// L'état seul, la base n'ayant pas changé.
fn save_state_only(root: &Path, state: &LocalState) -> std::io::Result<()> {
    std::fs::create_dir_all(root.join(".yuyuframe"))?;
    std::fs::write(root.join(STATE_FILE), serde_json::to_vec_pretty(state)?)
}

fn synced_id(root: &Path) -> Option<i64> {
    let state: LocalState = serde_json::from_slice(&std::fs::read(root.join(STATE_FILE)).ok()?).ok()?;
    Some(state.sync_id)
}

// ── Serveur ──────────────────────────────────────────────────────────────────

/// Le bloc d'une entrée, lu **à distance** : par un écran du cloud, une
/// comparaison ou un échange de réglages liés — jamais par la passe de
/// l'instance elle-même (`run`). Le serveur ne retient donc pas cet appareil
/// comme l'un de ceux qui ont l'instance (`?remote=true`, 2026-12-04).
async fn fetch_remote(state: &SharedState, sync_id: i64) -> Result<(Option<SyncDoc>, i64), String> {
    fetch_remote_since(state, sync_id, None, true).await
}

/// Comme `fetch_remote`, mais sans retélécharger le bloc si le serveur est
/// toujours à la révision `known` dont on garde la copie (304) — le cas de
/// presque toutes les synchronisations automatiques.
async fn fetch_remote_since(state: &SharedState, sync_id: i64, known: Option<(i64, &SyncDoc)>, remote: bool) -> Result<(Option<SyncDoc>, i64), String> {
    let mut path = match known {
        Some((revision, _)) => format!("/sync/instances/{sync_id}/payload?known={revision}"),
        None => format!("/sync/instances/{sync_id}/payload"),
    };
    // Toujours dit, faux compris : sans le paramètre, le serveur prend ce
    // launcher pour un ancien et ne retient un appareil que s'il est un
    // téléphone (`remember_if_holder` de LauncherAPI).
    path.push_str(if known.is_some() { "&remote=" } else { "?remote=" });
    path.push_str(if remote { "true" } else { "false" });
    let (bytes, revision) = api::get_bytes(state, &path, "x-sync-revision", TIMEOUT).await.map_err(String::from)?;
    let revision = revision.and_then(|r| r.parse().ok()).unwrap_or(0);
    match bytes {
        None => match known {
            Some((known_revision, doc)) if known_revision == revision => Ok((Some(doc.clone()), revision)),
            // 304 sans qu'on ait rien demandé : on relit en entier.
            _ => Box::pin(fetch_remote_since(state, sync_id, None, remote)).await,
        },
        Some(bytes) if bytes.is_empty() => Ok((None, revision)),
        Some(bytes) => Ok((Some(SyncDoc::decode(&bytes)?), revision)),
    }
}

enum Sent {
    Done(Value),
    Conflict,
}

/// Envoie le bloc d'une entrée, **à distance** (voir `fetch_remote`).
async fn send(state: &SharedState, sync_id: i64, base_revision: i64, doc: &SyncDoc, bytes: Vec<u8>) -> Result<Sent, String> {
    send_as(state, sync_id, base_revision, doc, bytes, true).await
}

/// `remote` à faux seulement pour la passe de l'instance (`run`) : c'est
/// elle qui dit au serveur que cet appareil a l'instance.
async fn send_as(state: &SharedState, sync_id: i64, base_revision: i64, doc: &SyncDoc, bytes: Vec<u8>, remote: bool) -> Result<Sent, String> {
    let query = [
        ("base_revision", base_revision.to_string()),
        ("items", doc.items().to_string()),
        ("missing", doc.manual().to_string()),
        ("remote", remote.to_string()),
    ];
    match api::put_bytes(state, &format!("/sync/instances/{sync_id}/payload"), &query, bytes, TIMEOUT).await {
        Ok(v) => Ok(Sent::Done(v)),
        Err(e) if e.code == "conflict" => Ok(Sent::Conflict),
        Err(e) => Err(String::from(e)),
    }
}

/// Le message quand la config dépasse la place du compte : les plus gros
/// fichiers, pour savoir quoi alléger.
fn too_big(doc: &SyncDoc, size: usize) -> String {
    let mut biggest: Vec<(&String, usize)> = doc.files.iter().map(|(p, d)| (p, d.len())).collect();
    biggest.sort_by(|a, b| b.1.cmp(&a.1));
    let names: Vec<String> = biggest.iter().take(3).map(|(p, s)| format!("{p} ({} Ko)", s / 1024)).collect();
    format!(
        "La config de cette instance pèse {} Ko compressée, la place du compte est de {} Ko. Les plus gros fichiers : {}",
        size / 1024,
        ACCOUNT_MAX / 1024,
        names.join(", ")
    )
}

// ── Lire et appliquer ────────────────────────────────────────────────────────

async fn local_doc(
    state: &SharedState,
    root: &Path,
    instance_id: &str,
    previous: Option<&SyncDoc>,
    missing: &[ContentRef],
) -> Result<(SyncDoc, Vec<Skipped>), String> {
    let (files, skipped) = {
        let (root, id) = (root.to_path_buf(), instance_id.to_string());
        tokio::task::spawn_blocking(move || config::read_config(&root, &id)).await.map_err(|e| e.to_string())?
    };
    let mut doc = SyncDoc { files, refs: BTreeMap::new() };
    for r in refs::describe(state, root, previous).await? {
        doc.refs.insert(r.key(), r);
    }
    // Ce qui n'a pas pu être posé ici reste dans le bloc.
    for r in missing {
        doc.refs.entry(r.key()).or_insert_with(|| r.clone());
    }
    Ok((doc, skipped))
}

/// Écrit sur le disque ce qui distingue `merged` de `local`. Rend ce qui n'a
/// pas pu être posé.
///
/// `local` est une photo prise au début de la passe, quelques secondes plus
/// tôt : entre-temps l'utilisateur a pu désactiver un mod (`x.jar` devenu
/// `x.jar.disabled`), en mettre un à jour, en retirer un, ou changer un
/// réglage. On ne touche donc qu'à ce qui arrive d'ailleurs : un mod de la
/// photo qui n'est plus sur le disque a été retiré ou renommé à l'instant, et
/// le retélécharger le mettait en double ; un fichier de config qui a bougé
/// depuis la photo n'est pas écrasé (la passe suivante le fusionnera).
async fn apply(
    app: &tauri::AppHandle,
    root: &Path,
    instance_id: &str,
    local: &SyncDoc,
    merged: &SyncDoc,
    previously_missing: &[ContentRef],
) -> Result<Vec<ContentRef>, String> {
    {
        let (root, id, local, merged) = (root.to_path_buf(), instance_id.to_string(), local.clone(), merged.clone());
        tokio::task::spawn_blocking(move || -> std::io::Result<()> {
            let paths: BTreeSet<&String> = local.files.keys().chain(merged.files.keys()).collect();
            let mut now: Option<BTreeMap<String, Vec<u8>>> = None;
            for path in paths {
                let wanted = merged.files.get(path);
                if wanted != local.files.get(path) {
                    let now = now.get_or_insert_with(|| config::read_config(&root, &id).0);
                    if now.get(path) != local.files.get(path) {
                        continue;
                    }
                    config::write_config(&root, &id, path, wanted.map(Vec::as_slice))?;
                }
            }
            // Activé ou désactivé ailleurs (`sync_remote_toggle`, ou l'autre
            // appareil) : le même fichier dont le nom a gagné ou perdu
            // `.disabled`. Renommé ici, ni retiré ni retéléchargé — un mod que
            // personne ne publie serait sinon perdu.
            for (key, r) in &merged.refs {
                if local.refs.contains_key(key) || r.sha1.is_empty() {
                    continue;
                }
                let Some(old) = local.refs.iter().find_map(|(k, o)| {
                    (!merged.refs.contains_key(k) && o.folder == r.folder && o.sha1 == r.sha1).then_some(o)
                }) else {
                    continue;
                };
                if let (Some(from), Some(to)) = (config::content_path(&root, &old.folder, &old.file), config::content_path(&root, &r.folder, &r.file)) {
                    if from.is_file() && !to.exists() {
                        std::fs::rename(&from, &to)?;
                    }
                }
            }
            // Retiré sur un autre appareil : retiré ici. Jamais un dossier
            // (pack décompressé), et seulement le fichier qu'on connaît.
            for (key, r) in &local.refs {
                if merged.refs.contains_key(key) || !refs::present(&root, r) {
                    continue;
                }
                if let Some(path) = config::content_path(&root, &r.folder, &r.file) {
                    if path.is_file() {
                        std::fs::remove_file(path)?;
                    }
                }
            }
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Écriture dans l'instance impossible : {e}"))?;
    }

    // Ce qui arrive d'un autre appareil, et ce qui manquait déjà ; jamais un
    // mod que la photo avait (voir plus haut).
    let wanted: Vec<ContentRef> = merged
        .refs
        .values()
        .filter(|r| local.refs.get(&r.key()) != Some(*r) || previously_missing.iter().any(|m| m.key() == r.key()))
        .cloned()
        .collect();
    let app_progress = app.clone();
    let report = move |done: usize, total: usize, file: &str| {
        if total > 0 {
            let percent = (20 + done * 75 / total).min(95) as u8;
            progress(&app_progress, "installing_mods", percent, format!("Téléchargement — {done}/{total} · {file}"));
        }
    };
    refs::install(app, root, &wanted, &report).await;
    let root = root.to_path_buf();
    Ok(wanted.into_iter().filter(|r| !refs::present(&root, r)).collect())
}

/// Ce qu'une synchronisation a fait.
#[derive(Serialize, Clone)]
pub struct SyncOutcome {
    pub instance: Option<SyncInstance>,
    /// Ce qui manque encore sur cet appareil : à retélécharger à la main.
    pub missing: Vec<String>,
    /// Fichiers de config trop gros pour partir.
    pub skipped: Vec<Skipped>,
}

/// Une synchronisation complète d'une instance avec son entrée du serveur.
async fn run(state: &SharedState, app: &tauri::AppHandle, instance_id: &str, sync_id: i64, prefer: Prefer) -> Result<SyncOutcome, String> {
    let root = instance_dir(instance_id);
    tokio::fs::create_dir_all(&root).await.map_err(|e| e.to_string())?;
    let (local_state, base) = {
        let root = root.clone();
        tokio::task::spawn_blocking(move || load_state(&root, sync_id)).await.map_err(|e| e.to_string())?
    };

    for _ in 0..ATTEMPTS {
        progress(app, "comparing", 5, "Lecture du serveur…".into());
        // La base est la copie exacte du bloc à `local_state.revision` : si le
        // serveur n'a pas bougé, il ne renvoie rien.
        let known = base.as_ref().filter(|_| local_state.revision > 0).map(|b| (local_state.revision, b));
        let (remote, revision) = fetch_remote_since(state, sync_id, known, false).await?;
        if remote.is_none() && prefer == Prefer::Remote {
            return Err("Cette instance n'a encore rien de synchronisé.".into());
        }

        progress(app, "scanning", 10, "Identification des mods, packs et shaders…".into());
        let (local, skipped) = local_doc(state, &root, instance_id, base.as_ref().or(remote.as_ref()), &local_state.missing).await?;
        let empty = SyncDoc::default();
        let merged = merge::merge(base.as_ref(), &local, remote.as_ref().unwrap_or(&empty), prefer);

        let missing = apply(app, &root, instance_id, &local, &merged, &local_state.missing).await?;
        // Ce qui vient d'arriver d'un autre appareil : l'interface le dit, en
        // passant (`components/sync/SyncNotice.tsx`). Rien quand c'est cet
        // appareil qui envoie (`merged` = `local`).
        let (settings, files, refs) = merge::count_changes(&local, &merged);
        if settings + files + refs > 0 {
            let _ = app.emit(
                "sync_applied",
                json!({ "instance_id": instance_id, "settings": settings, "files": files, "refs": refs }),
            );
        }
        let unchanged = remote.as_ref() == Some(&merged);
        // Rien n'a bougé nulle part (le cas de presque toutes les passes) :
        // ni compression (zstd 19) ni réécriture de la base.
        if unchanged && base.as_ref() == Some(&merged) {
            let (root, s) = (root.clone(), LocalState { sync_id, revision, missing: missing.clone(), synced_at: chrono::Utc::now().timestamp() });
            tokio::task::spawn_blocking(move || save_state_only(&root, &s))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| format!("État de synchronisation non enregistré : {e}"))?;
            progress(app, "done", 100, "Instance synchronisée".into());
            return Ok(SyncOutcome { instance: None, missing: missing.iter().map(ContentRef::key).collect(), skipped });
        }
        let bytes = merged.encode()?;

        let (instance, revision) = if !unchanged {
            if bytes.len() > ACCOUNT_MAX {
                return Err(too_big(&merged, bytes.len()));
            }
            progress(app, "uploading", 97, "Envoi de la config…".into());
            match send_as(state, sync_id, revision, &merged, bytes.clone(), false).await? {
                Sent::Done(v) => {
                    let instance: SyncInstance = serde_json::from_value(v).map_err(|e| e.to_string())?;
                    let revision = instance.revision;
                    (Some(instance), revision)
                }
                Sent::Conflict => {
                    // Un autre appareil vient d'envoyer : ce qu'on a appliqué
                    // est sur le disque, on refusionne avec sa version.
                    continue;
                }
            }
        } else {
            // L'écran relit la liste lui-même : pas une requête de plus par
            // instance à chaque passe.
            (None, revision)
        };

        {
            let (root, s) = (root.clone(), LocalState { sync_id, revision, missing: missing.clone(), synced_at: chrono::Utc::now().timestamp() });
            tokio::task::spawn_blocking(move || save_state(&root, &s, &bytes))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| format!("État de synchronisation non enregistré : {e}"))?;
        }
        progress(app, "done", 100, if missing.is_empty() { "Instance synchronisée".into() } else { format!("Instance synchronisée — {} à retélécharger à la main", missing.len()) });
        return Ok(SyncOutcome { instance, missing: missing.iter().map(ContentRef::key).collect(), skipped });
    }
    Err("Un autre appareil envoie en même temps : réessaie dans un instant".into())
}

/// Le réglage « synchronisation automatique » (Sync → interrupteur).
pub(crate) async fn auto_enabled(state: &SharedState) -> bool {
    let s = state.read().await;
    let conn = s.db.lock().await;
    crate::db::prefs::get_bool(&conn, crate::db::prefs::SYNC_AUTO, true)
}

/// Abonné connecté : sans ça le serveur refuse tout, inutile de lui demander.
pub(crate) async fn can_sync(state: &SharedState) -> bool {
    state.read().await.yuyu_session.as_ref().is_some_and(|y| y.is_premium())
}

/// Ce qu'une erreur veut dire pour l'écran. Les erreurs du serveur arrivent
/// sérialisées en JSON (`From<ApiError> for String`), les nôtres en clair.
fn classify(error: &str) -> SyncIssue {
    if let Ok(e) = serde_json::from_str::<api::error::ApiError>(error) {
        let kind = match e.code.as_str() {
            "quota_exceeded" => "quota",
            api::error::CODE_NETWORK | "unavailable" => "offline",
            _ => "other",
        };
        return SyncIssue { kind, message: e.message };
    }
    let kind = if error.starts_with("La config de cette instance pèse") { "too_big" } else { "other" };
    SyncIssue { kind, message: error.to_string() }
}

/// L'entrée du serveur de cette instance, créée si besoin (par nom : la même
/// instance sur deux appareils retombe sur la même entrée).
/// Les entrées du serveur déjà reliées aux AUTRES instances de cet appareil,
/// avec l'instance qui la tient.
async fn taken_by_others(state: &SharedState, instance_id: &str) -> HashMap<i64, String> {
    let ids = {
        let s = state.read().await;
        let db = s.db.lock().await;
        crate::db::instance_all_ids(&db).unwrap_or_default()
    };
    ids.into_iter()
        .filter(|id| id != instance_id)
        .filter_map(|id| synced_id(&instance_dir(&id)).map(|sync_id| (sync_id, id)))
        .collect()
}

/// L'entrée déjà reliée à cette instance, si elle est bien à elle seule.
///
/// Deux instances du même nom ont pu être reliées à la même entrée (voir
/// `ensure_remote`) : la fusion mélangeait alors leurs mods, d'où des mods en
/// double, souvent dans deux versions. Celle des deux dont l'identifiant vient
/// en premier garde l'entrée, l'autre est reliée à une entrée neuve.
async fn own_synced_id(state: &SharedState, instance_id: &str) -> Option<i64> {
    let id = synced_id(&instance_dir(instance_id))?;
    match taken_by_others(state, instance_id).await.get(&id) {
        Some(other) if other.as_str() < instance_id => {
            tracing::warn!("[Sync] {instance_id} partageait l'entrée {id} avec {other} : reliée à une entrée à elle");
            None
        }
        _ => Some(id),
    }
}

/// Relie l'instance à une entrée du serveur.
///
/// Le serveur range les entrées par nom (c'est ce qui fait retrouver une
/// instance d'un appareil à l'autre). Mais deux instances de cet appareil
/// peuvent porter le même nom, et une instance supprimée puis recréée sous le
/// même nom retrouvait l'entrée de l'ancienne : sans base commune, la fusion
/// réunissait les deux listes de mods. Une entrée déjà tenue par une autre
/// instance d'ici, ou remplie pour une autre version du jeu ou un autre
/// loader, n'est donc pas reprise : on prend « Nom (2) », « Nom (3) »…
async fn ensure_remote(state: &SharedState, instance_id: &str) -> Result<SyncInstance, String> {
    let (name, mc_version, loader, ram_mb) = {
        let s = state.read().await;
        let user_id = s.current_yuyu_user_id().unwrap_or(0);
        let db = s.db.lock().await;
        let row = crate::db::instance_get(&db, instance_id, user_id).map_err(|e| e.to_string())?.ok_or("Instance introuvable")?;
        (row.name, row.mc_version, row.loader, row.ram_mb)
    };
    let entries: Vec<SyncInstance> = serde_json::from_value(api::get(state, "/sync/instances", &[]).await.map_err(String::from)?)
        .map_err(|e| e.to_string())?;
    let taken = taken_by_others(state, instance_id).await;
    let fits = |e: &SyncInstance| !taken.contains_key(&e.id) && (e.revision == 0 || (e.mc_version == mc_version && e.loader == loader));
    // Même règle que le serveur : nom sans espaces autour, 100 caractères.
    let base: String = name.trim().chars().take(90).collect();
    let mut chosen = base.clone();
    for n in 2..=entries.len() + 2 {
        match entries.iter().find(|e| e.instance_name == chosen) {
            Some(e) if !fits(e) => chosen = format!("{base} ({n})"),
            _ => break,
        }
    }
    let created = api::post(
        state,
        "/sync/instances",
        json!({ "instance_name": chosen, "mc_version": mc_version, "loader": loader, "ram_mb": ram_mb }),
    )
    .await
    .map_err(String::from)?;
    serde_json::from_value(created).map_err(|e| e.to_string())
}

/// Synchronise une instance sans rien demander, en la reliant au serveur la
/// première fois. Appelée avant un lancement (`Prefer::Remote`, pour prendre
/// ce qui a changé ailleurs), après la partie (`Prefer::Local`) et par la
/// passe sur toutes les instances (`sync_all`). Ne fait rien sans compte
/// abonné ou si l'interrupteur est coupé, et n'interrompt jamais rien.
pub async fn auto(state: &SharedState, app: &tauri::AppHandle, instance_id: &str, prefer: Prefer) {
    if !can_sync(state).await || !auto_enabled(state).await {
        return;
    }
    // Déjà en cours (la passe du démarrage, par exemple) : on attend qu'elle
    // finisse plutôt que de lancer le jeu pendant qu'elle écrit sa config.
    let mut waited = 0;
    while !take(instance_id) {
        if waited >= 150 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        waited += 1;
    }
    let _ = app.emit("sync_status", ());
    let root = instance_dir(instance_id);

    let timed = |sync_id: i64, prefer: Prefer| async move {
        match tokio::time::timeout(std::time::Duration::from_secs(30), run(state, app, instance_id, sync_id, prefer)).await {
            Ok(r) => r.map(|_| ()),
            Err(_) => Err(json!({ "code": "network", "message": "Délai dépassé" }).to_string()),
        }
    };
    let result = async {
        if let Some(id) = own_synced_id(state, instance_id).await {
            match timed(id, prefer).await {
                // Entrée supprimée du serveur : on relie l'instance de nouveau.
                Err(e) if error_code(&e).as_deref() == Some("not_found") => {}
                other => return other,
            }
        }
        let remote = ensure_remote(state, instance_id).await?;
        // Rien encore sur le serveur : c'est cet appareil qui le remplit.
        timed(remote.id, if remote.revision == 0 { Prefer::Local } else { prefer }).await
    }
    .await;

    match result {
        Ok(()) => {
            tracing::info!("[Sync] {instance_id} synchronisée ({prefer:?})");
            issues().lock().unwrap().remove(instance_id);
        }
        Err(e) => {
            let issue = classify(&e);
            tracing::info!("[Sync] {instance_id} non synchronisée ({}) : {}", issue.kind, issue.message);
            issues().lock().unwrap().insert(instance_id.to_string(), issue);
        }
    }
    busy().lock().unwrap().remove(instance_id);
    let _ = app.emit("sync_status", ());
    link_auto(state, &root, prefer).await;
}

/// Une passe sur toutes les instances de l'appareil, l'une après l'autre.
/// Celles qui tournent sont laissées : leur partie les synchronisera en
/// finissant. Une seule passe à la fois.
pub async fn sync_all(state: SharedState, app: tauri::AppHandle) {
    use std::sync::atomic::Ordering;
    if !can_sync(&state).await || !auto_enabled(&state).await {
        return;
    }
    if SWEEPING.swap(true, Ordering::SeqCst) {
        return;
    }
    let ids: Vec<String> = {
        let s = state.read().await;
        let user_id = s.current_yuyu_user_id().unwrap_or(0);
        let running = s.running_instances.clone();
        let db = s.db.lock().await;
        crate::db::instance_list(&db, user_id)
            .map(|rows| rows.into_iter().map(|r| r.id).filter(|id| !running.contains(id)).collect())
            .unwrap_or_default()
    };
    let _ = app.emit("sync_status", ());
    let now = chrono::Utc::now().timestamp();
    for id in ids {
        // Synchronisée il y a moins de 5 min (launcher relancé) : rien à
        // demander au serveur, le prochain lancement relira de toute façon.
        let recent = std::fs::read(instance_dir(&id).join(STATE_FILE))
            .ok()
            .and_then(|d| serde_json::from_slice::<LocalState>(&d).ok())
            .is_some_and(|s| now - s.synced_at < RECENT_SECS);
        // Lancée pendant la passe : sa partie la synchronisera en finissant.
        let running = state.read().await.running_instances.contains(&id);
        if !recent && !running {
            auto(&state, &app, &id, Prefer::Remote).await;
        }
    }
    SWEEPING.store(false, Ordering::SeqCst);
    let _ = app.emit("sync_status", ());
}

/// Au démarrage, une passe une fois le launcher installé (connexion, flotte),
/// pour qu'un réglage changé depuis le téléphone soit là avant de jouer.
pub fn spawn_startup(state: SharedState, app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(20)).await;
        sync_all(state, app).await;
    });
}

// ── Un changement fait depuis le launcher ────────────────────────────────────

/// Délai entre la dernière action et l'envoi : une rafale (dix mods installés
/// d'affilée, un curseur d'options qu'on fait glisser) ne donne qu'une synchro.
const CHANGED_DELAY: std::time::Duration = std::time::Duration::from_secs(3);

/// Instances qu'une action vient de modifier, avec un numéro par action :
/// seule la dernière d'une rafale lance la synchro.
fn queued() -> &'static std::sync::Mutex<HashMap<String, u64>> {
    static QUEUED: std::sync::OnceLock<std::sync::Mutex<HashMap<String, u64>>> = std::sync::OnceLock::new();
    QUEUED.get_or_init(Default::default)
}

/// Une action du launcher vient de modifier quelque chose qu'on synchronise
/// (mod, pack, shader, options, serveurs…) : l'instance part 3 s après la
/// dernière action, sans attendre la prochaine partie. Les changements faits
/// en jeu partent toujours à la fin de la partie, d'où rien pour une instance
/// en cours. Mêmes conditions que `auto` (compte abonné, interrupteur).
pub fn changed(app: tauri::AppHandle, instance_id: String) {
    use tauri::Manager;
    if instance_id.is_empty() {
        return;
    }
    let ticket = {
        let mut q = queued().lock().unwrap();
        let n = q.entry(instance_id.clone()).or_insert(0);
        *n += 1;
        *n
    };
    // L'écran montre « Synchronisation… » tout de suite, pas 3 s plus tard.
    let _ = app.emit("sync_status", ());
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(CHANGED_DELAY).await;
        {
            let mut q = queued().lock().unwrap();
            if q.get(&instance_id) != Some(&ticket) {
                return; // une action plus récente s'en charge
            }
            q.remove(&instance_id);
        }
        let state = app.state::<SharedState>().inner().clone();
        let running = state.read().await.running_instances.contains(&instance_id);
        if running {
            let _ = app.emit("sync_status", ());
            return;
        }
        auto(&state, &app, &instance_id, Prefer::Local).await;
        // `auto` ne prévient pas s'il ne fait rien (synchro coupée) : l'écran
        // doit quand même quitter « Synchronisation… ».
        let _ = app.emit("sync_status", ());
    });
}

/// Un appareil du compte vient d'envoyer une instance (événement `sync` du
/// flux temps réel, `friends/stream.rs`) : celle d'ici qui y est reliée la
/// récupère sans attendre sa prochaine passe. Rien si c'est cet appareil qui
/// l'a envoyée (même révision), si la partie tourne (elle se synchronisera en
/// finissant), ou si la synchro automatique est coupée (`auto`).
pub fn remote_changed(app: tauri::AppHandle, sync_id: i64, revision: i64) {
    use tauri::Manager;
    tauri::async_runtime::spawn(async move {
        let state = app.state::<SharedState>().inner().clone();
        let ids = {
            let s = state.read().await;
            let db = s.db.lock().await;
            crate::db::instance_all_ids(&db).unwrap_or_default()
        };
        let known_of = |id: &str| -> Option<LocalState> {
            std::fs::read(instance_dir(id).join(STATE_FILE)).ok().and_then(|d| serde_json::from_slice(&d).ok())
        };
        for id in ids {
            if !known_of(&id).is_some_and(|k| k.sync_id == sync_id) {
                continue;
            }
            // Le serveur annonce un envoi avant d'y avoir répondu : quand c'est
            // cet appareil qui envoie, l'événement arrive pendant sa passe,
            // avant qu'elle ait noté la nouvelle révision. On attend donc la
            // fin de la passe en cours, puis on relit : sa propre révision
            // n'est pas une nouveauté (2026-12-04, une instance repartait en
            // boucle).
            for _ in 0..150 {
                if !busy().lock().unwrap().contains(&id) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
            let Some(known) = known_of(&id).filter(|k| k.sync_id == sync_id && k.revision < revision) else { continue };
            if own_synced_id(&state, &id).await != Some(known.sync_id) || state.read().await.running_instances.contains(&id) {
                continue;
            }
            // Une retouche d'ici attend encore d'être envoyée (`changed`) :
            // elle est plus récente que celle qui arrive.
            let pending = queued().lock().unwrap().contains_key(&id);
            auto(&state, &app, &id, if pending { Prefer::Local } else { Prefer::Remote }).await;
        }
    });
}

/// Témoin posé en tête d'une commande qui modifie l'instance : quand la
/// commande se termine, il prévient la synchro (`changed`). Une commande qui
/// échoue le prévient aussi : la passe ne trouve alors rien à envoyer et
/// s'arrête à un `GET` auquel le serveur répond 304.
pub struct Changed {
    app: tauri::AppHandle,
    instance_id: String,
}

impl Changed {
    pub fn new(app: &tauri::AppHandle, instance_id: &str) -> Self {
        Self { app: app.clone(), instance_id: instance_id.to_string() }
    }
}

impl Drop for Changed {
    fn drop(&mut self) {
        changed(self.app.clone(), std::mem::take(&mut self.instance_id));
    }
}

// ── Commandes ────────────────────────────────────────────────────────────────

/// Les mondes de l'instance (écran des sauvegardes).
#[tauri::command]
pub async fn sync_list_saves(instance_id: String) -> Result<Vec<SaveInfo>, String> {
    let saves_dir = instance_dir(&instance_id).join("saves");
    tokio::task::spawn_blocking(move || {
        if !saves_dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut saves: Vec<SaveInfo> = std::fs::read_dir(&saves_dir)
            .map_err(|e| e.to_string())?
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| {
                let path = e.path();
                let name = path.file_name()?.to_str()?.to_string();
                let updated_at = std::fs::metadata(&path)
                    .ok()?
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                Some(SaveInfo { name, updated_at, size_bytes: dir_size(&path) })
            })
            .collect();
        saves.sort_by_key(|s| std::cmp::Reverse(s.updated_at));
        Ok(saves)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn sync_list_instances(state: tauri::State<'_, SharedState>) -> Result<Vec<SyncInstance>, String> {
    let value = api::get(&state, "/sync/instances", &[]).await.map_err(String::from)?;
    serde_json::from_value(value).map_err(|e| e.to_string())
}

/// Place occupée sur le compte : `{ used_bytes, max_bytes, instances, max_instances }`.
#[tauri::command]
pub async fn sync_usage(state: tauri::State<'_, SharedState>) -> Result<Value, String> {
    api::get(&state, "/sync/usage", &[]).await.map_err(String::from)
}

/// Les appareils qui synchronisent des instances du compte. Une API d'avant
/// cette route (404) rend une liste vide : l'écran n'affiche alors rien.
#[tauri::command]
pub async fn sync_devices(state: tauri::State<'_, SharedState>) -> Result<Value, String> {
    match api::get(&state, "/sync/devices", &[]).await {
        Ok(v) => Ok(v),
        Err(e) if e.code == "not_found" => Ok(json!([])),
        Err(e) => Err(String::from(e)),
    }
}

/// Où en est chaque instance de cet appareil, pour l'écran de la sync.
#[derive(Serialize)]
pub struct InstanceSyncStatus {
    pub instance_id: String,
    /// Entrée du serveur, une fois l'instance reliée.
    pub sync_id: Option<i64>,
    /// Dernière synchronisation réussie ici (secondes Unix), 0 = jamais.
    pub synced_at: i64,
    /// À retélécharger à la main sur cet appareil.
    pub missing: usize,
    pub syncing: bool,
    pub issue: Option<SyncIssue>,
}

#[derive(Serialize)]
pub struct SyncOverview {
    pub auto: bool,
    /// Passe sur toutes les instances en cours.
    pub sweeping: bool,
    pub instances: Vec<InstanceSyncStatus>,
}

#[tauri::command]
pub async fn sync_overview(state: tauri::State<'_, SharedState>) -> Result<SyncOverview, String> {
    let auto = auto_enabled(&state).await;
    let ids: Vec<String> = {
        let s = state.read().await;
        let user_id = s.current_yuyu_user_id().unwrap_or(0);
        let db = s.db.lock().await;
        crate::db::instance_list(&db, user_id).map_err(|e| e.to_string())?.into_iter().map(|r| r.id).collect()
    };
    let rows = tokio::task::spawn_blocking(move || {
        ids.into_iter()
            .map(|id| {
                let local: Option<LocalState> =
                    std::fs::read(instance_dir(&id).join(STATE_FILE)).ok().and_then(|d| serde_json::from_slice(&d).ok());
                (id, local)
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| e.to_string())?;
    let issues = issues().lock().unwrap().clone();
    let mut busy = busy().lock().unwrap().clone();
    // Modifiée à l'instant et sur le point de partir : déjà « en cours ».
    busy.extend(queued().lock().unwrap().keys().cloned());
    let instances = rows
        .into_iter()
        .map(|(id, local)| InstanceSyncStatus {
            sync_id: local.as_ref().map(|l| l.sync_id),
            synced_at: local.as_ref().map_or(0, |l| l.synced_at),
            missing: local.as_ref().map_or(0, |l| l.missing.len()),
            syncing: busy.contains(&id),
            issue: issues.get(&id).cloned(),
            instance_id: id,
        })
        .collect();
    Ok(SyncOverview { auto, sweeping: SWEEPING.load(std::sync::atomic::Ordering::SeqCst), instances })
}

/// Allume ou coupe la synchronisation automatique. L'allumer lance tout de
/// suite une passe sur toutes les instances.
#[tauri::command]
pub async fn sync_set_auto(state: tauri::State<'_, SharedState>, app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    {
        let s = state.read().await;
        let conn = s.db.lock().await;
        crate::db::prefs::set_bool(&conn, crate::db::prefs::SYNC_AUTO, enabled).map_err(|e| e.to_string())?;
    }
    if enabled {
        let shared = state.inner().clone();
        tauri::async_runtime::spawn(sync_all(shared, app));
    } else {
        let _ = app.emit("sync_status", ());
    }
    Ok(())
}

/// Envoie la config de l'instance (ce PC l'emporte en cas de conflit).
#[tauri::command]
pub async fn sync_push_instance(state: tauri::State<'_, SharedState>, app: tauri::AppHandle, instance_id: String) -> Result<SyncOutcome, String> {
    // L'entrée déjà reliée, et non celle qui porte le même nom : renommée, ou
    // homonyme d'une autre instance, l'instance enverrait sinon sa config
    // dans une entrée qui n'est pas la sienne.
    if let Some(id) = own_synced_id(&state, &instance_id).await {
        match run(&state, &app, &instance_id, id, Prefer::Local).await {
            Err(e) if error_code(&e).as_deref() == Some("not_found") => {}
            other => return other,
        }
    }
    let remote = ensure_remote(&state, &instance_id).await?;
    run(&state, &app, &instance_id, remote.id, Prefer::Local).await
}

/// Récupère la config sur cette instance (le serveur l'emporte en cas de
/// conflit), et retélécharge ce qui manque.
#[tauri::command]
pub async fn sync_pull_instance(
    state: tauri::State<'_, SharedState>,
    app: tauri::AppHandle,
    sync_id: i64,
    instance_id: String,
) -> Result<SyncOutcome, String> {
    run(&state, &app, &instance_id, sync_id, Prefer::Remote).await
}

#[tauri::command]
pub async fn sync_delete_instance(state: tauri::State<'_, SharedState>, sync_id: i64) -> Result<(), String> {
    api::delete(&state, &format!("/sync/instances/{sync_id}")).await.map(|_| ()).map_err(String::from)
}

/// Un fichier de config, tel que l'arborescence de l'écran l'affiche.
#[derive(Serialize)]
pub struct ConfigFileView {
    pub path: String,
    pub size: i64,
    /// Toujours vide : gardé pour la forme qu'attend l'écran.
    pub chunks: Vec<String>,
}

#[derive(Serialize)]
pub struct ConfigView {
    pub revision: i64,
    pub files: Vec<ConfigFileView>,
}

/// Les fichiers de config stockés sur le serveur.
#[tauri::command]
pub async fn sync_manifest(state: tauri::State<'_, SharedState>, sync_id: i64) -> Result<ConfigView, String> {
    let (remote, revision) = fetch_remote(&state, sync_id).await?;
    let files = remote
        .map(|d| d.files.into_iter().map(|(path, data)| ConfigFileView { path, size: data.len() as i64, chunks: Vec::new() }).collect())
        .unwrap_or_default();
    Ok(ConfigView { revision, files })
}

/// Un mod, un pack ou un shader de l'instance synchronisée.
#[derive(Serialize)]
pub struct ReferencedMod {
    pub folder: String,
    pub file: String,
    pub project_id: String,
    pub size: i64,
    pub enabled: bool,
    /// modrinth | curseforge | horizon | unknown
    pub source: String,
    /// Se retélécharge seul.
    pub automatic: bool,
    /// Où le télécharger à la main.
    pub page_url: Option<String>,
    /// Empreinte du fichier : l'écran des mods d'une instance du cloud y
    /// retrouve le projet Modrinth (nom, icône, mises à jour), comme pour un
    /// mod sur le disque.
    pub sha1: String,
    /// La version du registre d'Horizon (vide ailleurs) : l'écran y voit
    /// si le mod du cloud est à jour.
    pub version: String,
}

/// L'identifiant d'un mod d'Horizon d'après son fichier (`<id>.hmod`), s'il
/// en est un : son état allumé vit dans `horizon-mods.txt`, pas dans le nom.
fn horizon_mod_id(r: &ContentRef) -> Option<&str> {
    if r.folder != "horizon-mods" && r.folder != "horizon-native-mods" {
        return None;
    }
    r.file.strip_suffix(".hmod")
}

const HORIZON_MODS_LIST: &str = "horizon-mods.txt";

/// `view_of`, avec l'état d'un mod d'Horizon lu dans le `horizon-mods.txt`
/// du cloud.
fn view_in(doc: &SyncDoc, r: &ContentRef) -> ReferencedMod {
    let mut view = view_of(r);
    if let Some(id) = horizon_mod_id(r) {
        let list = doc.files.get(HORIZON_MODS_LIST).map(Vec::as_slice).unwrap_or_default();
        view.enabled = crate::minecraft::launcher::horizon::content::mod_enabled_in(list, id);
    }
    view
}

fn view_of(r: &ContentRef) -> ReferencedMod {
    let (source, project_id, page_url) = match &r.origin {
        Origin::Modrinth { project_id, .. } => ("modrinth", project_id.clone(), Some(format!("https://modrinth.com/project/{project_id}"))),
        Origin::Curseforge { mod_id, .. } => ("curseforge", mod_id.to_string(), Some(format!("https://www.curseforge.com/projects/{mod_id}"))),
        Origin::Horizon { project_id, .. } => ("horizon", project_id.clone(), None),
        Origin::Unknown => ("unknown", String::new(), None),
    };
    ReferencedMod {
        folder: r.folder.clone(),
        file: r.file.clone(),
        project_id,
        size: r.size as i64,
        enabled: !r.file.to_ascii_lowercase().ends_with(".disabled"),
        source: source.into(),
        automatic: r.origin.automatic(),
        page_url,
        sha1: r.sha1.clone(),
        version: match &r.origin {
            Origin::Horizon { version, .. } => version.clone(),
            _ => String::new(),
        },
    }
}

/// Mods, packs et shaders de l'instance synchronisée.
#[tauri::command]
pub async fn sync_referenced_mods(state: tauri::State<'_, SharedState>, sync_id: i64) -> Result<Vec<ReferencedMod>, String> {
    let (remote, _) = fetch_remote(&state, sync_id).await?;
    Ok(remote.map(|d| d.refs.values().map(|r| view_in(&d, r)).collect()).unwrap_or_default())
}

/// Un élément qui diffère entre cet appareil et le serveur.
#[derive(Serialize)]
pub struct DiffEntry {
    pub path: String,
    /// added | modified | removed
    pub kind: String,
    pub size: i64,
}

#[derive(Serialize)]
pub struct SyncDiff {
    pub revision: i64,
    pub entries: Vec<DiffEntry>,
    pub unchanged: usize,
    /// Taille du bloc qui partirait (config compressée).
    pub upload_bytes: i64,
    pub local_files: usize,
    pub local_bytes: i64,
}

/// Compare cet appareil au serveur, sans rien envoyer.
#[tauri::command]
pub async fn sync_diff(state: tauri::State<'_, SharedState>, sync_id: i64, instance_id: String) -> Result<SyncDiff, String> {
    let root = instance_dir(&instance_id);
    let (remote, revision) = fetch_remote(&state, sync_id).await?;
    let (local_state, base) = {
        let root = root.clone();
        tokio::task::spawn_blocking(move || load_state(&root, sync_id)).await.map_err(|e| e.to_string())?
    };
    let (local, _) = local_doc(&state, &root, &instance_id, base.as_ref().or(remote.as_ref()), &local_state.missing).await?;
    let remote = remote.unwrap_or_default();

    let mut entries = Vec::new();
    let mut unchanged = 0;
    let mut compare = |path: String, l: Option<i64>, r: Option<i64>, same: bool| match (l, r) {
        (Some(size), None) => entries.push(DiffEntry { path, kind: "added".into(), size }),
        (None, Some(size)) => entries.push(DiffEntry { path, kind: "removed".into(), size }),
        (Some(size), Some(_)) if !same => entries.push(DiffEntry { path, kind: "modified".into(), size }),
        (Some(_), Some(_)) => unchanged += 1,
        (None, None) => {}
    };
    let paths: BTreeSet<&String> = local.files.keys().chain(remote.files.keys()).collect();
    for p in paths {
        let (l, r) = (local.files.get(p), remote.files.get(p));
        compare(p.clone(), l.map(|d| d.len() as i64), r.map(|d| d.len() as i64), l == r);
    }
    let keys: BTreeSet<&String> = local.refs.keys().chain(remote.refs.keys()).collect();
    for k in keys {
        let (l, r) = (local.refs.get(k), remote.refs.get(k));
        compare(k.clone(), l.map(|x| x.size as i64), r.map(|x| x.size as i64), l.map(|x| &x.sha1) == r.map(|x| &x.sha1));
    }
    entries.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.path.cmp(&b.path)));

    Ok(SyncDiff {
        revision,
        entries,
        unchanged,
        upload_bytes: local.encode().map(|b| b.len() as i64).unwrap_or(0),
        local_files: local.items(),
        local_bytes: local.files.values().map(|d| d.len() as i64).sum(),
    })
}

// ── Réglages d'une instance d'un autre appareil (téléphone) ──────────────────

/// Les fichiers dont on règle les valeurs à distance.
const REMOTE_SETTINGS: [&str; 3] = ["options.txt", "optionsof.txt", config::CLIENT_OPTIONS];

#[derive(Serialize)]
pub struct RemoteSettingsFile {
    pub path: String,
    /// (clé, valeur), dans l'ordre du fichier.
    pub entries: Vec<(String, String)>,
}

#[derive(Serialize)]
pub struct RemoteSettings {
    pub revision: i64,
    pub files: Vec<RemoteSettingsFile>,
}

/// Le `.properties` du client intégré est en ISO-8859-1, les autres en UTF-8.
fn decode_text(path: &str, bytes: &[u8]) -> String {
    if path == config::CLIENT_OPTIONS {
        bytes.iter().map(|&b| b as char).collect()
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

fn encode_text(path: &str, text: &str) -> Vec<u8> {
    if path == config::CLIENT_OPTIONS {
        text.chars().map(|c| if (c as u32) <= 0xFF { c as u8 } else { b'?' }).collect()
    } else {
        text.as_bytes().to_vec()
    }
}

/// Les réglages d'une instance synchronisée, lus sur le serveur : de quoi les
/// changer depuis un appareil qui n'a pas cette instance (le téléphone pour
/// une instance Java du PC).
#[tauri::command]
pub async fn sync_remote_settings(state: tauri::State<'_, SharedState>, sync_id: i64) -> Result<RemoteSettings, String> {
    let (remote, revision) = fetch_remote(&state, sync_id).await?;
    let doc = remote.unwrap_or_default();
    let files = REMOTE_SETTINGS
        .iter()
        .filter_map(|path| {
            let data = doc.files.get(*path)?;
            let sep = merge::kv_separator(path)?;
            let entries = merge::kv_map(data, sep).into_iter().map(|(k, v)| (decode_text(path, &k), decode_text(path, &v))).collect();
            Some(RemoteSettingsFile { path: path.to_string(), entries })
        })
        .collect();
    Ok(RemoteSettings { revision, files })
}

/// Change des réglages d'une instance synchronisée, directement sur le
/// serveur. `None` retire le réglage. L'appareil qui a l'instance les prend à
/// sa prochaine synchronisation (avant le prochain lancement).
#[tauri::command]
pub async fn sync_remote_settings_set(
    state: tauri::State<'_, SharedState>,
    sync_id: i64,
    path: String,
    changes: HashMap<String, Option<String>>,
) -> Result<(), String> {
    if !REMOTE_SETTINGS.contains(&path.as_str()) {
        return Err("Ce fichier ne se règle pas à distance".into());
    }
    if changes.iter().any(|(k, v)| k.is_empty() || k.contains(['\n', '\r', ':', '=']) || v.as_deref().is_some_and(|v| v.contains(['\n', '\r']))) {
        return Err("Réglage invalide".into());
    }
    let sep = merge::kv_separator(&path).ok_or("Ce fichier ne se règle pas à distance")?;
    for _ in 0..ATTEMPTS {
        let (remote, revision) = fetch_remote(&state, sync_id).await?;
        let mut doc = remote.ok_or("Cette instance n'a encore rien de synchronisé.")?;
        let current = doc.files.get(&path).cloned().unwrap_or_default();
        let mut values = merge::kv_map(&current, sep);
        for (k, v) in &changes {
            let key = encode_text(&path, k);
            match v {
                Some(v) => values.insert(key, encode_text(&path, v)),
                None => values.remove(&key),
            };
        }
        doc.files.insert(path.clone(), merge::kv_rewrite(&current, b"", sep, &values));
        let bytes = doc.encode()?;
        if bytes.len() > ACCOUNT_MAX {
            return Err(too_big(&doc, bytes.len()));
        }
        match send(&state, sync_id, revision, &doc, bytes).await? {
            Sent::Done(_) => return Ok(()),
            Sent::Conflict => continue,
        }
    }
    Err("Un autre appareil envoie en même temps : réessaie dans un instant".into())
}

// ── Mods d'une instance d'un autre appareil (téléphone → PC) ─────────────────
//
// Depuis le téléphone, on ajoute un mod Modrinth à une instance du PC sans
// rien télécharger : seule sa référence (adresse, taille, SHA-1) entre dans la
// liste du cloud. Le PC le télécharge à sa prochaine synchronisation, comme
// n'importe quel mod ajouté sur un autre appareil (`merge::merge` + `refs::install`).

/// Ce qu'une version Modrinth dit d'elle-même.
#[derive(Deserialize)]
struct MrVersion {
    project_id: String,
    id: String,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    loaders: Vec<String>,
    files: Vec<MrFile>,
}

#[derive(Deserialize)]
struct MrFile {
    url: String,
    filename: String,
    size: u64,
    #[serde(default)]
    primary: bool,
    hashes: HashMap<String, String>,
}

#[derive(Deserialize)]
struct MrProject {
    project_type: String,
    #[serde(default)]
    title: String,
}

/// Le dossier d'une instance pour un type de projet Modrinth ; `None` = ne
/// s'ajoute pas (modpack, plugin…).
fn folder_for(project_type: &str) -> Option<&'static str> {
    match project_type {
        "mod" => Some("mods"),
        "resourcepack" => Some("resourcepacks"),
        "shader" => Some("shaderpacks"),
        _ => None,
    }
}

/// Vérifie qu'une version Modrinth convient à l'instance du cloud. Rend le
/// message d'erreur à afficher, tel quel.
fn remote_mod_fits(entry: &SyncInstance, folder: &str, version: &MrVersion) -> Result<(), String> {
    if !version.game_versions.iter().any(|v| v == &entry.mc_version) {
        return Err(format!("Cette version n'est pas faite pour Minecraft {}.", entry.mc_version));
    }
    if folder == "mods" {
        let loader = entry.loader.to_lowercase();
        if loader == "vanilla" || loader.is_empty() {
            return Err("Cette instance est vanilla : elle n'a pas de loader pour charger des mods.".into());
        }
        if loader == "horizon" {
            return Err("Une instance Horizon prend les mods du registre d'Horizon, pas ceux de Modrinth.".into());
        }
        if !version.loaders.iter().any(|l| l.eq_ignore_ascii_case(&loader)) {
            return Err(format!("Cette version n'est pas faite pour {}.", entry.loader));
        }
    }
    Ok(())
}

async fn modrinth_json<T: serde::de::DeserializeOwned>(path: &str) -> Result<T, String> {
    let resp = crate::net::api()
        .get(format!("https://api.modrinth.com/v2/{path}"))
        .send()
        .await
        .map_err(|e| format!("Modrinth injoignable : {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Modrinth : {}", resp.status()));
    }
    resp.json().await.map_err(|e| format!("Réponse de Modrinth illisible : {e}"))
}

/// Ajoute une version Modrinth à la liste du cloud d'une instance, sans rien
/// télécharger. Une autre version du même projet est remplacée. Rend le nom
/// du fichier ajouté.
#[tauri::command]
pub async fn sync_remote_add_mod(
    state: tauri::State<'_, SharedState>,
    app: tauri::AppHandle,
    sync_id: i64,
    version_id: String,
    // Le fichier voulu quand la version en publie plusieurs (l'écran des mods
    // choisit le sien) ; absent = le fichier principal.
    filename: Option<String>,
) -> Result<String, String> {
    if version_id.is_empty() || !version_id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("Version Modrinth invalide".into());
    }
    let entries: Vec<SyncInstance> = serde_json::from_value(api::get(&state, "/sync/instances", &[]).await.map_err(String::from)?)
        .map_err(|e| e.to_string())?;
    let entry = entries.into_iter().find(|e| e.id == sync_id).ok_or("Cette instance n'est plus dans le cloud.")?;

    let version: MrVersion = modrinth_json(&format!("version/{version_id}")).await?;
    let project: MrProject = modrinth_json(&format!("project/{}", version.project_id)).await?;
    let folder = folder_for(&project.project_type).ok_or("Seuls les mods, packs de ressources et shaders s'ajoutent à une instance.")?;
    remote_mod_fits(&entry, folder, &version)?;
    let file = match filename.as_deref() {
        Some(name) => version.files.iter().find(|f| f.filename == name),
        None => version.files.iter().find(|f| f.primary).or_else(|| version.files.first()),
    }
    .ok_or("Cette version n'a pas de fichier.")?;
    // Même contrôle que le PC fera au téléchargement : adresse du CDN de
    // Modrinth, nom de fichier simple, empreinte présente.
    if !file.url.starts_with(refs::MODRINTH_CDN) || !crate::sync::doc::plain_name(&file.filename) {
        return Err("Fichier Modrinth inattendu".into());
    }
    let sha1 = file.hashes.get("sha1").filter(|h| h.len() == 40).ok_or("Fichier Modrinth sans empreinte")?.clone();
    let reference = ContentRef {
        folder: folder.to_string(),
        file: file.filename.clone(),
        size: file.size,
        sha1,
        origin: Origin::Modrinth { project_id: version.project_id.clone(), version_id: version.id.clone(), url: file.url.clone() },
    };

    for _ in 0..ATTEMPTS {
        let (remote, revision) = fetch_remote(&state, sync_id).await?;
        let mut doc = remote.ok_or("Cette instance n'a encore rien de synchronisé.")?;
        // Une autre version du même projet part : deux versions d'un mod
        // dans le même dossier, c'est un plantage au lancement.
        doc.refs.retain(|_, r| !(r.folder == folder && matches!(&r.origin, Origin::Modrinth { project_id, .. } if *project_id == version.project_id)));
        doc.refs.insert(reference.key(), reference.clone());
        let bytes = doc.encode()?;
        if bytes.len() > ACCOUNT_MAX {
            return Err(too_big(&doc, bytes.len()));
        }
        match send(&state, sync_id, revision, &doc, bytes).await? {
            Sent::Done(_) => {
                let _ = app.emit("sync_status", ());
                tracing::info!("[Sync] {} ajouté à distance à l'instance {sync_id}", project.title);
                return Ok(reference.file);
            }
            Sent::Conflict => continue,
        }
    }
    Err("Un autre appareil envoie en même temps : réessaie dans un instant".into())
}

/// Ajoute au cloud d'une instance Horizon un mod, un shader ou un pack du
/// registre d'Horizon (2026-12-03), sans rien installer ici : le fichier est
/// vérifié comme à une installation pour connaître son empreinte, puis seule
/// sa référence part. Un mod est aussi allumé dans `horizon-mods.txt`.
/// L'appareil qui a l'instance le télécharge à sa prochaine synchronisation.
#[tauri::command]
pub async fn sync_remote_add_horizon(
    state: tauri::State<'_, SharedState>,
    app: tauri::AppHandle,
    sync_id: i64,
    project_id: String,
    version: Option<String>,
) -> Result<ReferencedMod, String> {
    let entries: Vec<SyncInstance> = serde_json::from_value(api::get(&state, "/sync/instances", &[]).await.map_err(String::from)?)
        .map_err(|e| e.to_string())?;
    let entry = entries.into_iter().find(|e| e.id == sync_id).ok_or("Cette instance n'est plus dans le cloud.")?;
    if !entry.loader.eq_ignore_ascii_case("horizon") {
        return Err("Le registre d'Horizon ne sert qu'aux instances Horizon.".into());
    }
    let pick = crate::minecraft::launcher::horizon::content::pick_for_remote(&app, &project_id, version.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    let reference = ContentRef {
        folder: pick.folder.to_string(),
        file: pick.file.clone(),
        size: pick.bytes.len() as u64,
        sha1: {
            use sha1::{Digest, Sha1};
            format!("{:x}", Sha1::digest(&pick.bytes))
        },
        origin: Origin::Horizon { project_id: pick.id.clone(), version: pick.version.clone() },
    };
    let is_mod = pick.kind == "mod" || pick.kind == "native-mod";

    for _ in 0..ATTEMPTS {
        let (remote, revision) = fetch_remote(&state, sync_id).await?;
        let mut doc = remote.ok_or("Cette instance n'a encore rien de synchronisé.")?;
        // Une autre version du même projet part (même dossier) : deux copies
        // d'un mod, c'est ce qu'on vient de corriger partout ailleurs.
        doc.refs.retain(|_, r| !(r.folder == reference.folder && matches!(&r.origin, Origin::Horizon { project_id, .. } if *project_id == pick.id)));
        doc.refs.insert(reference.key(), reference.clone());
        if is_mod {
            let list = doc.files.get(HORIZON_MODS_LIST).cloned().unwrap_or_default();
            doc.files.insert(HORIZON_MODS_LIST.into(), crate::minecraft::launcher::horizon::content::with_mod_enabled(&list, &pick.id, true));
        }
        let view = view_in(&doc, &reference);
        let bytes = doc.encode()?;
        if bytes.len() > ACCOUNT_MAX {
            return Err(too_big(&doc, bytes.len()));
        }
        match send(&state, sync_id, revision, &doc, bytes).await? {
            Sent::Done(_) => {
                let _ = app.emit("sync_status", ());
                tracing::info!("[Sync] {} ajouté à distance à l'instance {sync_id}", pick.name);
                return Ok(view);
            }
            Sent::Conflict => continue,
        }
    }
    Err("Un autre appareil envoie en même temps : réessaie dans un instant".into())
}

/// Retire un mod, un pack ou un shader de la liste du cloud d'une instance
/// (`dossier/fichier`). L'appareil qui a l'instance le retire à sa prochaine
/// synchronisation.
#[tauri::command]
pub async fn sync_remote_remove_mod(state: tauri::State<'_, SharedState>, app: tauri::AppHandle, sync_id: i64, key: String) -> Result<(), String> {
    for _ in 0..ATTEMPTS {
        let (remote, revision) = fetch_remote(&state, sync_id).await?;
        let mut doc = remote.ok_or("Cette instance n'a encore rien de synchronisé.")?;
        if doc.refs.remove(&key).is_none() {
            return Ok(());
        }
        let bytes = doc.encode()?;
        match send(&state, sync_id, revision, &doc, bytes).await? {
            Sent::Done(_) => {
                let _ = app.emit("sync_status", ());
                return Ok(());
            }
            Sent::Conflict => continue,
        }
    }
    Err("Un autre appareil envoie en même temps : réessaie dans un instant".into())
}

/// Active ou désactive un mod, un pack ou un shader dans la liste du cloud
/// (`dossier/fichier`) : son nom gagne ou perd `.disabled`, comme sur le
/// disque (`mods_toggle`). L'appareil qui a l'instance renomme le sien à sa
/// prochaine synchronisation — la fusion y voit un retrait et un ajout du même
/// fichier, qu'il a déjà. Rend la référence sous son nouveau nom.
#[tauri::command]
pub async fn sync_remote_toggle(state: tauri::State<'_, SharedState>, app: tauri::AppHandle, sync_id: i64, key: String) -> Result<ReferencedMod, String> {
    for _ in 0..ATTEMPTS {
        let (remote, revision) = fetch_remote(&state, sync_id).await?;
        let mut doc = remote.ok_or("Cette instance n'a encore rien de synchronisé.")?;
        // Un mod d'Horizon s'allume dans `horizon-mods.txt`, comme sur
        // l'appareil qui l'a (`horizon::content::set_enabled`).
        if let Some(r) = doc.refs.get(&key).filter(|r| horizon_mod_id(r).is_some()).cloned() {
            let id = horizon_mod_id(&r).unwrap_or_default().to_string();
            let list = doc.files.get(HORIZON_MODS_LIST).cloned().unwrap_or_default();
            let on = !crate::minecraft::launcher::horizon::content::mod_enabled_in(&list, &id);
            doc.files.insert(HORIZON_MODS_LIST.into(), crate::minecraft::launcher::horizon::content::with_mod_enabled(&list, &id, on));
            let view = view_in(&doc, &r);
            let bytes = doc.encode()?;
            match send(&state, sync_id, revision, &doc, bytes).await? {
                Sent::Done(_) => {
                    let _ = app.emit("sync_status", ());
                    return Ok(view);
                }
                Sent::Conflict => continue,
            }
        }
        let mut r = doc.refs.remove(&key).ok_or("Cet élément n'est plus dans le cloud.")?;
        let lower = r.file.to_ascii_lowercase();
        r.file = if lower.ends_with(".disabled") { r.file[..r.file.len() - ".disabled".len()].to_string() } else { format!("{}.disabled", r.file) };
        let view = view_of(&r);
        doc.refs.insert(r.key(), r);
        let bytes = doc.encode()?;
        match send(&state, sync_id, revision, &doc, bytes).await? {
            Sent::Done(_) => {
                let _ = app.emit("sync_status", ());
                return Ok(view);
            }
            Sent::Conflict => continue,
        }
    }
    Err("Un autre appareil envoie en même temps : réessaie dans un instant".into())
}

// ── Réglages partagés avec une autre instance (jeu du téléphone ↔ PC) ────────

/// Une instance liée à une instance synchronisée d'un autre appareil : elles
/// partagent les réglages d'`options.txt` qu'elles ont toutes les deux
/// (touches, graphismes, son), et seulement ceux-là — Horizon et le jeu Java
/// n'ont pas toutes les mêmes options.
#[derive(Serialize, Deserialize, Default)]
struct Link {
    sync_id: i64,
    /// Valeurs partagées lors du dernier échange.
    #[serde(default)]
    base: BTreeMap<String, String>,
}

fn read_link(root: &Path) -> Option<Link> {
    serde_json::from_slice(&std::fs::read(root.join(LINK_FILE)).ok()?).ok()
}

fn options_path(root: &Path) -> PathBuf {
    root.join("options.txt")
}

/// Échange les réglages partagés. Rend vrai si quelque chose a changé.
async fn link_exchange(state: &SharedState, root: &Path, link: &mut Link, prefer: Prefer) -> Result<bool, String> {
    const PATH: &str = "options.txt";
    for _ in 0..ATTEMPTS {
        let (remote, revision) = fetch_remote(state, link.sync_id).await?;
        let Some(mut doc) = remote else { return Ok(false) };
        let remote_bytes = doc.files.get(PATH).cloned().unwrap_or_default();
        let local_bytes = std::fs::read(options_path(root)).unwrap_or_default();
        let to_text = |m: BTreeMap<Vec<u8>, Vec<u8>>| -> BTreeMap<String, String> {
            m.into_iter().map(|(k, v)| (String::from_utf8_lossy(&k).into_owned(), String::from_utf8_lossy(&v).into_owned())).collect()
        };
        let mut local = to_text(merge::kv_map(&local_bytes, b':'));
        let mut remote_map = to_text(merge::kv_map(&remote_bytes, b':'));
        let shared: Vec<String> = local.keys().filter(|k| remote_map.contains_key(*k)).cloned().collect();

        let mut new_base = BTreeMap::new();
        for k in &shared {
            let (l, r) = (local[k].clone(), remote_map[k].clone());
            let b = link.base.get(k);
            let v = if l == r {
                l
            } else if b == Some(&l) {
                r
            } else if b == Some(&r) {
                l
            } else if prefer == Prefer::Local {
                l
            } else {
                r
            };
            local.insert(k.clone(), v.clone());
            remote_map.insert(k.clone(), v.clone());
            new_base.insert(k.clone(), v);
        }
        let to_bytes = |m: &BTreeMap<String, String>| -> BTreeMap<Vec<u8>, Vec<u8>> {
            m.iter().map(|(k, v)| (k.as_bytes().to_vec(), v.as_bytes().to_vec())).collect()
        };
        let new_local = merge::kv_rewrite(&local_bytes, b"", b':', &to_bytes(&local));
        let new_remote = merge::kv_rewrite(&remote_bytes, b"", b':', &to_bytes(&remote_map));

        let mut changed = false;
        if new_remote != remote_bytes {
            doc.files.insert(PATH.into(), new_remote);
            let bytes = doc.encode()?;
            match send(state, link.sync_id, revision, &doc, bytes).await? {
                Sent::Done(_) => {}
                Sent::Conflict => continue,
            }
            changed = true;
        }
        if new_local != local_bytes && !local_bytes.is_empty() {
            std::fs::write(options_path(root), &new_local).map_err(|e| e.to_string())?;
            changed = true;
        }
        link.base = new_base;
        std::fs::create_dir_all(root.join(".yuyuframe")).map_err(|e| e.to_string())?;
        std::fs::write(root.join(LINK_FILE), serde_json::to_vec_pretty(&link).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        return Ok(changed);
    }
    Err("Un autre appareil envoie en même temps : réessaie dans un instant".into())
}

async fn link_auto(state: &SharedState, root: &Path, prefer: Prefer) {
    let Some(mut link) = read_link(root) else { return };
    if let Err(e) = link_exchange(state, root, &mut link, prefer).await {
        tracing::info!("[Sync] réglages partagés non échangés : {e}");
    }
}

/// L'instance synchronisée avec laquelle cette instance partage ses réglages.
#[tauri::command]
pub async fn sync_link_get(instance_id: String) -> Result<Option<i64>, String> {
    Ok(read_link(&instance_dir(&instance_id)).map(|l| l.sync_id))
}

/// Lie (ou délie, `None`) cette instance à une instance synchronisée d'un
/// autre appareil, et fait un premier échange : celle de l'autre appareil
/// l'emporte, c'est elle qu'on vient chercher.
#[tauri::command]
pub async fn sync_link_set(state: tauri::State<'_, SharedState>, instance_id: String, sync_id: Option<i64>) -> Result<(), String> {
    let root = instance_dir(&instance_id);
    let Some(sync_id) = sync_id else {
        return match std::fs::remove_file(root.join(LINK_FILE)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    };
    let mut link = Link { sync_id, base: BTreeMap::new() };
    link_exchange(&state, &root, &mut link, Prefer::Remote).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Diagnostic : ce qui, sur le disque d'une instance, diffère de sa
    /// dernière version synchronisée. `YF_DIAG_INSTANCE=<dossier> cargo test
    /// --lib diag_instance -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn diag_instance() {
        let root = PathBuf::from(std::env::var("YF_DIAG_INSTANCE").unwrap());
        let id = root.file_name().unwrap().to_string_lossy().to_string();
        let base = SyncDoc::decode(&std::fs::read(root.join(BASE_FILE)).unwrap()).unwrap();
        let (files, _) = config::read_config(&root, &id);
        for path in base.files.keys().chain(files.keys()).collect::<BTreeSet<_>>() {
            let (b, l) = (base.files.get(path), files.get(path));
            if b != l {
                println!("fichier {path}: base {:?} octets, disque {:?} octets", b.map(Vec::len), l.map(Vec::len));
                if let (Some(b), Some(l)) = (b, l) {
                    if b.len() < 4000 {
                        println!("  base   = {:?}", String::from_utf8_lossy(b));
                        println!("  disque = {:?}", String::from_utf8_lossy(l));
                    }
                }
            }
        }
        let content: BTreeSet<String> = config::list_content(&root).iter().map(|c| format!("{}/{}", c.folder, c.file)).collect();
        let refs: BTreeSet<String> = base.refs.keys().cloned().collect();
        for k in refs.difference(&content) {
            println!("ref absente du disque : {k}");
        }
        for k in content.difference(&refs) {
            println!("sur le disque, absente de la base : {k}");
        }
    }

    fn entry(mc: &str, loader: &str) -> SyncInstance {
        serde_json::from_value(json!({
            "id": 1, "instance_name": "PC", "mc_version": mc, "loader": loader, "ram_mb": 4096,
            "revision": 1, "total_bytes": 0, "file_count": 0, "updated_at": "",
        }))
        .unwrap()
    }

    fn version(games: &[&str], loaders: &[&str]) -> MrVersion {
        MrVersion {
            project_id: "p".into(),
            id: "v".into(),
            game_versions: games.iter().map(|s| s.to_string()).collect(),
            loaders: loaders.iter().map(|s| s.to_string()).collect(),
            files: Vec::new(),
        }
    }

    #[test]
    fn a_remote_mod_must_fit_the_pc_instance() {
        let fabric = entry("1.21.4", "fabric");
        assert!(remote_mod_fits(&fabric, "mods", &version(&["1.21.4"], &["fabric", "quilt"])).is_ok());
        assert!(remote_mod_fits(&fabric, "mods", &version(&["1.21.1"], &["fabric"])).is_err());
        assert!(remote_mod_fits(&fabric, "mods", &version(&["1.21.4"], &["forge"])).is_err());
        // Un pack ne dépend pas du loader.
        assert!(remote_mod_fits(&fabric, "resourcepacks", &version(&["1.21.4"], &["minecraft"])).is_ok());
        assert!(remote_mod_fits(&entry("1.21.4", "vanilla"), "mods", &version(&["1.21.4"], &["fabric"])).is_err());
        assert!(remote_mod_fits(&entry("26.3", "horizon"), "mods", &version(&["26.3"], &["fabric"])).is_err());
        assert_eq!(folder_for("modpack"), None);
        assert_eq!(folder_for("shader"), Some("shaderpacks"));
    }

    #[test]
    fn the_sync_state_belongs_to_one_server_entry() {
        let root = std::env::temp_dir().join(format!("yuyu-sync-state-{}", uuid::Uuid::new_v4()));
        let mut doc = SyncDoc::default();
        doc.files.insert("options.txt".into(), b"fov:0.5\n".to_vec());
        save_state(&root, &LocalState { sync_id: 7, revision: 3, missing: Vec::new(), synced_at: 0 }, &doc.encode().unwrap()).unwrap();
        let (state, base) = load_state(&root, 7);
        assert_eq!(state.revision, 3);
        assert_eq!(base, Some(doc));
        // Relié à une autre entrée du serveur : pas de base, pour ne rien
        // supprimer à tort.
        let (other, none) = load_state(&root, 8);
        assert_eq!(other.revision, 0);
        assert!(none.is_none());
        assert_eq!(synced_id(&root), Some(7));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_client_options_keep_their_encoding() {
        let text = decode_text(config::CLIENT_OPTIONS, &[b'a', 0xE9]);
        assert_eq!(text, "aé");
        assert_eq!(encode_text(config::CLIENT_OPTIONS, &text), vec![b'a', 0xE9]);
        assert_eq!(encode_text("options.txt", "é"), "é".as_bytes());
    }

    #[test]
    fn the_cap_matches_the_server() {
        assert_eq!(ACCOUNT_MAX, 600 * 1024);
    }
}
