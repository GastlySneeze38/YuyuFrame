use anyhow::{anyhow, Result};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::minecraft::launcher::progress::{set_progress_monotonic, ProgressFloor};

use crate::minecraft::mod_files::{is_disabled_jar, is_enabled_jar};
use crate::minecraft::versions::predicate::{
    normalize_version, parse_predicate_groups, read_fabric_mod_json,
    read_fabric_mod_json_with_nested, version_allowed,
};

const MODRINTH_API: &str = "https://api.modrinth.com/v2";

// IDs gérés par le loader ou intégrés à Minecraft — on ne tente pas de les télécharger
const BUILTIN_IDS: &[&str] = &[
    "minecraft",
    "fabricloader",
    "fabric-loader",
    "java",
    "forge",
    "neoforge",
    "quilt_loader",
    "quilt-loader",
];

#[derive(Deserialize)]
struct ModrinthVersion {
    version_number: String,
    files: Vec<ModrinthFile>,
}

#[derive(Deserialize)]
struct ModrinthFile {
    url: String,
    filename: String,
    primary: bool,
}

#[derive(Deserialize)]
struct ModrinthSearchResult {
    hits: Vec<ModrinthHit>,
}

#[derive(Deserialize)]
struct ModrinthHit {
    project_id: String,
}

/// Mod installé localement, avec sa version déclarée et son fichier jar.
struct InstalledMod {
    version: String,
    path: PathBuf,
}

/// Ce que contient le dossier des mods : les mods actifs, et les copies
/// désactivées (`.jar.disabled`) par identifiant.
struct Scan {
    installed: HashMap<String, InstalledMod>,
    disabled: HashMap<String, PathBuf>,
}

async fn scan_installed(mods_dir: &Path) -> Scan {
    let mut installed = HashMap::new();
    let mut disabled = HashMap::new();
    // Fabric API est gérée séparément — considérée toujours présente et compatible
    installed.insert(
        "fabric-api".to_string(),
        InstalledMod { version: String::new(), path: PathBuf::new() },
    );

    if let Ok(mut entries) = tokio::fs::read_dir(mods_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            // Une copie désactivée : notée, pour être remplacée plutôt que
            // doublée si une dépendance la réclame (voir `collect_missing_deps`).
            if is_disabled_jar(&name) {
                if let Some(meta) = read_fabric_mod_json(&path) {
                    disabled.insert(meta.id, path);
                }
                continue;
            }
            if !is_enabled_jar(&name) {
                continue;
            }
            if let Some((meta, nested)) = read_fabric_mod_json_with_nested(&path) {
                // Les identifiants que le mod fournit en plus du sien : une
                // dépendance déclarée sous l'un d'eux est satisfaite, et non
                // retéléchargée à côté (le même mod en double).
                for alias in &meta.provides {
                    installed
                        .entry(alias.clone())
                        .or_insert_with(|| InstalledMod { version: meta.version.clone(), path: path.clone() });
                }
                // Jars imbriqués (jar-in-jar) : enregistrés avec leur vraie
                // version, pour qu'une contrainte portée sur un module de
                // Fabric API puisse être évaluée au lieu d'être supposée.
                for (nested_id, nested_version) in nested {
                    installed
                        .entry(nested_id)
                        .or_insert_with(|| InstalledMod { version: nested_version, path: path.clone() });
                }
                installed.insert(meta.id, InstalledMod { version: meta.version, path });
            }
        }
    }

    Scan { installed, disabled }
}

/// Une contrainte de version déclarée par un mod dépendant, gardée avec son nom
/// pour pouvoir signaler quel mod bloque quoi.
struct DepConstraint {
    declaring_mod: String,
    depends_groups: Vec<Vec<String>>,
    breaks_groups: Vec<Vec<String>>,
}

struct MissingDep {
    id: String,
    /// Contraintes de TOUS les mods installés qui dépendent de `id` — une version
    /// candidate doit satisfaire chacune d'entre elles, pas seulement la première
    /// trouvée (sinon on peut réinstaller une version qui casse un autre mod).
    constraints: Vec<DepConstraint>,
    /// Jar existant mais incompatible (ou copie désactivée), à supprimer avant
    /// réinstallation.
    replace_path: Option<PathBuf>,
}

async fn collect_missing_deps(
    mods_dir: &Path,
    scan: &Scan,
    already_tried: &HashSet<String>,
    mc_version: &str,
    loader: &str,
) -> Vec<MissingDep> {
    // 1) Rassemble, pour chaque dep_id, la contrainte de CHAQUE mod installé qui en dépend.
    let mut constraints_by_id: HashMap<String, Vec<DepConstraint>> = HashMap::new();

    if let Ok(mut entries) = tokio::fs::read_dir(mods_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            if !is_enabled_jar(&name) {
                continue;
            }
            let Some(meta) = read_fabric_mod_json(&path) else { continue };
            for (dep_id, predicate_value) in &meta.depends {
                if BUILTIN_IDS.contains(&dep_id.as_str()) || already_tried.contains(dep_id) {
                    continue;
                }
                let depends_groups = parse_predicate_groups(predicate_value);
                let breaks_groups = meta
                    .breaks
                    .get(dep_id)
                    .map(parse_predicate_groups)
                    .unwrap_or_default();
                constraints_by_id.entry(dep_id.clone()).or_default().push(DepConstraint {
                    declaring_mod: name.clone(),
                    depends_groups,
                    breaks_groups,
                });
            }
        }
    }

    // 2) Pour chaque dep_id, vérifie si la version installée satisfait TOUTES les contraintes.
    let installed = &scan.installed;
    let mut missing: Vec<MissingDep> = Vec::new();
    for (dep_id, constraints) in constraints_by_id {
        match installed.get(&dep_id) {
            Some(found) if found.version.is_empty() => {
                // fabric-api : pas de version suivie, on suppose compatible
                continue;
            }
            Some(found) => {
                let normalized = normalize_version(&found.version, mc_version, loader);
                let all_satisfied = constraints
                    .iter()
                    .all(|c| version_allowed(&normalized, &c.depends_groups, &c.breaks_groups));
                if all_satisfied {
                    continue;
                }
                missing.push(MissingDep { id: dep_id, constraints, replace_path: Some(found.path.clone()) });
            }
            None => {
                // Une copie désactivée de la dépendance est remplacée par
                // celle qu'on installe : la laisser donnait le même mod deux
                // fois dans la liste, l'ancien désactivé à côté du nouveau.
                let replace_path = scan.disabled.get(&dep_id).cloned();
                missing.push(MissingDep { id: dep_id, constraints, replace_path });
            }
        }
    }

    missing
}

/// Détecte une version pré-release (beta/alpha/rc/pre/snapshot) par ses
/// segments dot/dash/plus-séparés — évite les faux positifs sur des mots qui
/// contiennent juste ces lettres ailleurs dans la chaîne.
fn is_beta_version(version: &str) -> bool {
    version.split(['.', '-', '+']).any(|seg| {
        let l = seg.to_ascii_lowercase();
        ["alpha", "beta", "rc", "pre", "snapshot"]
            .iter()
            .any(|kw| l.starts_with(kw))
    })
}

async fn fetch_versions_for_slug(
    client: &reqwest::Client,
    slug: &str,
    mc_version: &str,
    loader: &str,
) -> Option<Vec<ModrinthVersion>> {
    let url = format!(
        "{}/project/{}/version?game_versions=[\"{}\"]&loaders=[\"{}\"]",
        MODRINTH_API, slug, mc_version, loader
    );
    let resp = client.get(&url).send().await.ok()?;
    if resp.status().is_success() {
        resp.json::<Vec<ModrinthVersion>>().await.ok()
    } else {
        None
    }
}

async fn install_dep(
    client: &reqwest::Client,
    dep: &MissingDep,
    mc_version: &str,
    loader: &str,
    mods_dir: &Path,
    avoid_beta: bool,
    taken: &std::sync::Mutex<HashSet<String>>,
) -> Result<String> {
    let dep_id = &dep.id;

    // Tentative directe par slug Modrinth (correspond souvent au mod ID Fabric)
    let versions = if let Some(v) = fetch_versions_for_slug(client, dep_id, mc_version, loader).await {
        v
    } else {
        // Fallback : recherche textuelle
        let search_url = format!(
            "{}/search?query={}&facets=[[\"project_type:mod\"],[\"versions:{}\"],[\"categories:{}\"]]\
&limit=3",
            MODRINTH_API, dep_id, mc_version, loader
        );
        let results: ModrinthSearchResult = client
            .get(&search_url)
            .send()
            .await?
            .json()
            .await
            .map_err(|_| anyhow!("Aucun résultat de recherche pour «{}»", dep_id))?;

        let hit = results
            .hits
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("Mod «{}» introuvable sur Modrinth", dep_id))?;

        fetch_versions_for_slug(client, &hit.project_id, mc_version, loader)
            .await
            .unwrap_or_default()
    };

    // Modrinth renvoie les versions du plus récent au plus ancien : on prend la
    // première qui satisfait réellement TOUTES les contraintes déclarées par
    // TOUS les mods dépendants (`depends`) sans tomber dans une version
    // explicitement cassée par l'un d'eux (`breaks`) — sinon on risque de
    // satisfaire un seul mod en cassant un autre (ex: Voxy exige Sodium <0.8.13
    // alors qu'un autre mod accepterait n'importe quelle 0.8.x/0.9.x).
    let compatible: Vec<ModrinthVersion> = versions
        .into_iter()
        .filter(|v| {
            let normalized = normalize_version(&v.version_number, mc_version, loader);
            dep.constraints
                .iter()
                .all(|c| version_allowed(&normalized, &c.depends_groups, &c.breaks_groups))
        })
        .collect();

    // « Éviter les dépendances beta » (réglage launcher) : une version beta
    // n'est souvent pas encore supportée par les autres mods qui en dépendent
    // (cas Sodium 0.8.13-beta + Voxy) — on ne l'installe jamais automatiquement,
    // même si elle matche la plage de versions déclarée.
    let version = if avoid_beta {
        compatible.into_iter().find(|v| {
            !is_beta_version(&normalize_version(&v.version_number, mc_version, loader))
        })
    } else {
        compatible.into_iter().next()
    }
    .ok_or_else(|| {
        let declaring_mods: Vec<&str> = dep.constraints.iter().map(|c| c.declaring_mod.as_str()).collect();
        anyhow!(
            "Aucune version {}compatible pour «{}» (MC {}, {}) satisfaisant à la fois : {:?}",
            if avoid_beta { "stable " } else { "" },
            dep_id, mc_version, loader, declaring_mods
        )
    })?;

    let file = version
        .files
        .into_iter()
        .find(|f| f.primary)
        .ok_or_else(|| anyhow!("Pas de fichier principal pour «{}»", dep_id))?;

    let bytes = client.get(&file.url).send().await?.bytes().await?;

    // Le même mod sous un autre identifiant : déjà là (installé avant cette
    // passe), ou posé à l'instant par une autre tâche de la passe (deux
    // dépendances qui mènent au même projet Modrinth, la recherche textuelle
    // qui retombe sur un mod présent). L'écrire en ferait deux copies.
    let jar_id = read_mod_id(&bytes);
    {
        let mut taken = taken.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(id) = &jar_id {
            // Sauf la version qu'on vient justement remplacer (incompatible).
            let replacing = dep.replace_path.is_some() && id == dep_id;
            if taken.contains(id) && !replacing {
                return Err(anyhow!("«{}» est déjà installé sous l'identifiant «{}»", dep_id, id));
            }
            taken.insert(id.clone());
        }
    }
    let dest = mods_dir.join(&file.filename);
    if dest.exists() {
        return Ok(file.filename);
    }

    // L'ancienne copie part AVANT que la nouvelle soit posée, et son échec
    // arrête tout : une partie en cours sur l'instance garde ses jars ouverts,
    // Windows refuse alors de les supprimer, et la nouvelle version
    // s'ajoutait à côté de l'ancienne (`remove_file` dont l'erreur était
    // ignorée).
    if let Some(old_path) = &dep.replace_path {
        match tokio::fs::remove_file(old_path).await {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(anyhow!("Ancienne version de «{}» impossible à retirer (le jeu tourne ?) : {}", dep_id, e)),
        }
    }
    tokio::fs::write(&dest, &bytes).await?;

    Ok(file.filename)
}

/// L'identifiant déclaré dans `fabric.mod.json` d'un jar téléchargé.
fn read_mod_id(bytes: &[u8]) -> Option<String> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut entry = archive.by_name("fabric.mod.json").ok()?;
    let mut content = String::new();
    entry.read_to_string(&mut content).ok()?;
    let meta: crate::minecraft::versions::predicate::FabricModJson = serde_json::from_str(&content).ok()?;
    Some(meta.id)
}

/// Fenêtre pendant laquelle une dépendance ayant échoué n'est PAS retentée.
/// Sans ça, une dépendance sans version compatible sur Modrinth (contrainte
/// trop stricte, mod jamais publié pour cette combo MC/loader...) refaisait
/// sa recherche + tentative de téléchargement à CHAQUE lancement, pour
/// échouer à nouveau à chaque fois — assez court pour retenter vite si
/// l'utilisateur change de version ou qu'une version compatible sort entre
/// temps, assez long pour ne pas spammer Modrinth sur une session de test.
const DEP_FAILURE_COOLDOWN_SECS: i64 = 30 * 60;

/// Fichier caché à la racine de l'instance (PAS dans mods_dir : mods_list ne
/// liste que les .jar, mais autant rester hors de vue).
fn dep_failures_path(mods_dir: &Path) -> PathBuf {
    mods_dir.parent().unwrap_or(mods_dir).join(".dep_failures.json")
}

/// Charge les échecs récents encore dans la fenêtre de cooldown (les entrées
/// plus vieilles sont silencieusement écartées — pas besoin de les réécrire,
/// `save_recent_failures` ne persiste que ce qui a été effectivement revu
/// dans cet appel).
async fn load_recent_failures(mods_dir: &Path) -> HashMap<String, i64> {
    let Ok(json) = tokio::fs::read_to_string(dep_failures_path(mods_dir)).await else {
        return HashMap::new();
    };
    let all: HashMap<String, i64> = serde_json::from_str(&json).unwrap_or_default();
    let now = chrono::Utc::now().timestamp();
    all.into_iter().filter(|(_, ts)| now - ts < DEP_FAILURE_COOLDOWN_SECS).collect()
}

async fn save_recent_failures(mods_dir: &Path, failures: &HashMap<String, i64>) {
    if failures.is_empty() {
        let _ = tokio::fs::remove_file(dep_failures_path(mods_dir)).await;
        return;
    }
    if let Ok(json) = serde_json::to_string(failures) {
        let _ = tokio::fs::write(dep_failures_path(mods_dir), json).await;
    }
}

/// Résout et installe les dépendances manquantes ou incompatibles pour tous les
/// mods Fabric du dossier, en respectant les contraintes de version qu'ils
/// déclarent. Itère jusqu'à ce qu'il n'y ait plus rien à installer (max 10 passes).
/// Retourne la liste des dépendances qui n'ont pas pu être installées (vide si
/// tout a réussi) — l'appelant la remonte comme avertissement de lancement
/// plutôt que de la laisser silencieuse dans les logs (une dépendance
/// obligatoire manquante, ex: Fabric API pour Sodium, plante sinon le jeu au
/// démarrage sans indice). Inclut aussi les dépendances en cooldown (voir
/// `DEP_FAILURE_COOLDOWN_SECS`), non retentées mais toujours signalées.
pub async fn resolve_and_install_deps(
    mc_version: &str,
    loader: &str,
    mods_dir: &Path,
    app: &tauri::AppHandle,
    avoid_beta: bool,
    progress_floor: &ProgressFloor,
) -> Result<Vec<String>> {
    if !mods_dir.exists() {
        return Ok(vec![]);
    }

    let client = reqwest::Client::builder()
        .user_agent("YuyuFrame/1.0")
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(60))
        .build()?;

    let mut recent_failures = load_recent_failures(mods_dir).await;
    let mut already_tried: HashSet<String> = recent_failures.keys().cloned().collect();
    let mut failed: Vec<String> = already_tried.iter().cloned().collect();

    for _ in 0..10 {
        let scan = scan_installed(mods_dir).await;
        let missing = collect_missing_deps(mods_dir, &scan, &already_tried, mc_version, loader).await;
        // Les identifiants déjà présents, partagés par les tâches de la passe :
        // un jar téléchargé dont l'identifiant y est n'est pas écrit.
        let taken = Arc::new(std::sync::Mutex::new(scan.installed.keys().cloned().collect::<HashSet<String>>()));

        if missing.is_empty() {
            break;
        }

        for dep in &missing {
            already_tried.insert(dep.id.clone());
        }

        // 4 installations simultanées — les dépendances trouvées dans une
        // même passe sont indépendantes (chacune sa propre recherche +
        // téléchargement Modrinth), donc parallélisables ; limité (contre 16
        // ailleurs) par politesse envers l'API publique Modrinth plutôt que
        // par une contrainte technique. Les dépendances-de-dépendances ne
        // sont découvertes qu'à la passe suivante (re-scan de mods_dir),
        // donc les passes elles restent séquentielles.
        let sem = Arc::new(Semaphore::new(4));
        let mut tasks: JoinSet<(String, Result<String>)> = JoinSet::new();
        for dep in missing {
            let sem = sem.clone();
            let client = client.clone();
            let taken = taken.clone();
            let mc_version = mc_version.to_string();
            let loader = loader.to_string();
            let mods_dir = mods_dir.to_path_buf();
            let dep_id = dep.id.clone();

            set_progress_monotonic(app, progress_floor, 0, 100, &format!("Dépendance : installation de {}…", dep_id));

            tasks.spawn(async move {
                let _permit = sem.acquire().await.unwrap();
                let result = install_dep(&client, &dep, &mc_version, &loader, &mods_dir, avoid_beta, &taken).await;
                (dep_id, result)
            });
        }

        while let Some(res) = tasks.join_next().await {
            let (dep_id, result) = match res {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!("Tâche d'installation de dépendance échouée : {}", e);
                    continue;
                }
            };
            match result {
                Ok(filename) => {
                    tracing::info!("Dépendance installée : {}", filename);
                    recent_failures.remove(&dep_id);
                }
                Err(e) => {
                    tracing::warn!("Impossible d'installer «{}» : {}", dep_id, e);
                    failed.push(dep_id.clone());
                    recent_failures.insert(dep_id, chrono::Utc::now().timestamp());
                }
            }
        }
    }

    save_recent_failures(mods_dir, &recent_failures).await;
    Ok(failed)
}
