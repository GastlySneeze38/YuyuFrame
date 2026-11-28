//! Les plantages sur téléphone (Android et iOS), retrouvés au démarrage
//! suivant.
//!
//! Sur ordinateur, le launcher voit le jeu s'arrêter et écrit le rapport sur
//! le moment (`minecraft::crash`). Sur téléphone il ne le peut pas :
//!
//! - sur iOS le jeu vit dans le processus de l'appli : quand il panique dans
//!   un rappel d'UIKit, l'appli entière est tuée, launcher compris ;
//! - sur Android le jeu a son propre processus (`:game`), et le launcher n'en
//!   voit pas la fin.
//!
//! Deux traces restent donc sur le téléphone, relues ici au démarrage :
//!
//! 1. **les paniques du processus du launcher** (iOS : jeu compris), écrites
//!    tout de suite par le crochet de `keep_panics` dans une file, une ligne
//!    JSON chacune ;
//! 2. **les rapports d'Horizon**, que le jeu écrit lui-même dans
//!    `<instance>/horizon/crash-reports/` quand son fil principal panique
//!    (`crash::install` d'Horizon).
//!
//! Chacune devient un rapport local, comme ceux du PC : rangé dans Support →
//! Plantages, et proposé par la modale de plantage à l'ouverture de la page
//! (`app::pending::stash` → `game_crashed`, rejoué par `App.tsx`). **Rien ne
//! part sans un clic** (`PRIVACY.md`, « Crash reports »).

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use chrono::{DateTime, Utc};
use rusqlite::Connection;
use serde_json::{json, Value};

use crate::minecraft::crash::{self, CrashReport};

/// La partie en cours dans ce processus (iOS), pour rattacher une panique à
/// son instance : (identifiant, nom, version du jeu, plateforme).
static PLAYING: Mutex<Option<(String, String, String, String)>> = Mutex::new(None);

/// Les rapports d'Horizon plus anciens ne sont pas repris : la première fois,
/// un téléphone qui a beaucoup joué ne doit pas ouvrir dix modales.
const HORIZON_MAX_AGE_DAYS: i64 = 14;

/// Modales proposées au plus par démarrage ; les autres rapports restent dans
/// Support → Plantages.
const MAX_MODALS: usize = 3;

/// Taille gardée d'un rapport d'Horizon (le serveur coupe la trace à 64 000).
const TRACE_MAX: usize = 60_000;

/// La partie qui tourne dans ce processus, ou plus aucune (`None`). iOS
/// seulement : sur Android le jeu a son propre processus.
#[cfg(target_os = "ios")]
pub fn set_playing(playing: Option<(String, String, String, String)>) {
    *PLAYING.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = playing;
}

/// Les paniques pas encore reprises, une ligne JSON chacune.
fn queue() -> PathBuf {
    crate::paths::app_files_dir().join("plantages-en-attente.jsonl")
}

/// Les rapports d'Horizon déjà repris (`<instance>/<fichier>`, un par ligne).
fn imported_list() -> PathBuf {
    crash::dir().join("horizon-repris.txt")
}

/// Pose le crochet de panique. Il écrit tout de suite, sur ce fil, sans
/// passer par le journal (écrit par un autre fil, qui n'aurait pas le temps) :
/// une panique dans un rappel d'UIKit tue l'appli aussitôt. Le jeu pose son
/// propre crochet plus tard et rappelle celui-ci.
///
/// iOS : aussi dans `Documents/plantages.log`, que l'app Fichiers montre
/// (« Sur mon iPhone → YuyuFrame », `Info.ios.plist`).
pub fn keep_panics() {
    #[cfg(target_os = "ios")]
    let readable = std::env::var_os("HOME")
        .map(|home| std::path::Path::new(&home).join("Documents").join("plantages.log"));
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(message illisible)".to_owned());
        let place = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();
        let thread = std::thread::current();
        let thread = thread.name().unwrap_or("sans nom").to_owned();

        #[cfg(target_os = "ios")]
        if let Some(path) = &readable {
            let line = format!(
                "{} [{thread}] {message}\n    à {place}\n",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            );
            append(path, &line);
        }

        // Sans la seconde panique que Rust lève en arrivant au bord d'une
        // fonction Objective-C ou Java : son message est toujours le même et
        // ne dit rien de la cause, qui est la panique d'avant.
        if !message.starts_with("panic in a function that cannot unwind") {
            let playing = PLAYING.lock().ok().and_then(|p| p.clone());
            let (instance_id, instance_name, mc_version, loader) = playing.unwrap_or_default();
            let record = json!({
                "message": message,
                "place": place,
                "thread": thread,
                "at": Utc::now().to_rfc3339(),
                "instance_id": instance_id,
                "instance_name": instance_name,
                "mc_version": mc_version,
                "loader": loader,
            });
            append(&queue(), &format!("{record}\n"));
        }
        previous(info);
    }));
}

fn append(path: &std::path::Path, text: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(text.as_bytes());
        let _ = file.sync_all();
    }
}

/// Reprend les plantages laissés par la dernière fois. Appelée une fois au
/// démarrage, avant que la page ne s'ouvre.
pub fn collect(conn: &Connection) {
    let mut found = from_panics();
    found.extend(from_horizon(conn));
    found.sort_by(|a, b| b.occurred_at.cmp(&a.occurred_at));
    for (index, report) in found.iter().enumerate() {
        if let Err(e) = crash::store(report) {
            tracing::warn!("[Plantages] rapport non enregistré : {e}");
            continue;
        }
        tracing::warn!("[Plantages] plantage retrouvé : {}", report.title);
        if index < MAX_MODALS {
            crate::app::pending::stash(
                "game_crashed",
                json!({
                    "instance_id": report.instance_id,
                    "report_id": report.id,
                    "title": report.title,
                    "kind": report.kind,
                    "recovered": true,
                }),
            );
        }
    }
}

fn from_panics() -> Vec<CrashReport> {
    let path = queue();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    // Vidée avant d'écrire les rapports : une panique dans ce qui suit ne
    // doit pas faire reprendre les mêmes à chaque démarrage.
    let _ = std::fs::remove_file(&path);
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .map(|record| {
            let field = |key: &str| record.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
            let (message, place, thread) = (field("message"), field("place"), field("thread"));
            // Même endroit du code = même cause : le back-office groupe par
            // empreinte, sans espace et en 128 caractères au plus.
            let key: String = place.chars().filter(|c| !c.is_whitespace()).collect();
            let key: String = key.chars().rev().take(110).collect::<Vec<_>>().into_iter().rev().collect();
            let occurred_at = record
                .get("at")
                .and_then(Value::as_str)
                .and_then(|at| DateTime::parse_from_rfc3339(at).ok())
                .map(|at| at.with_timezone(&Utc))
                .unwrap_or_else(Utc::now);
            report(
                &field("instance_id"),
                &field("instance_name"),
                &field("mc_version"),
                &field("loader"),
                format!("panic:{}", if key.is_empty() { "inconnu".into() } else { key }),
                message.lines().next().unwrap_or("Panique").chars().take(300).collect(),
                "launcher",
                format!("{message}\n    à {place}\n    fil : {thread}"),
                occurred_at,
            )
        })
        .collect()
}

fn from_horizon(conn: &Connection) -> Vec<CrashReport> {
    let ids = crate::db::instance_all_ids(conn).unwrap_or_default();
    let imported = std::fs::read_to_string(imported_list()).unwrap_or_default();
    let oldest = std::time::SystemTime::now()
        - std::time::Duration::from_secs((HORIZON_MAX_AGE_DAYS * 86_400) as u64);
    let mut newly = Vec::new();
    let mut reports = Vec::new();
    for id in ids {
        let dir = crate::instances::crud::instance_dir(&id).join("horizon").join("crash-reports");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(file) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
                continue;
            };
            if !file.ends_with(".txt") {
                continue;
            }
            let key = format!("{id}/{file}");
            if imported.lines().any(|line| line == key) {
                continue;
            }
            newly.push(key);
            let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            if modified < oldest {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let (name, mc_version) = conn
                .query_row("SELECT name, mc_version FROM instances WHERE id = ?1", [&id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .unwrap_or_else(|_| (id.clone(), String::new()));
            let trace: String = text.chars().take(TRACE_MAX).collect();
            reports.push(report(
                &id,
                &name,
                &mc_version,
                "horizon",
                crash::signature("horizon", "crash_report", Some(&trace), None),
                horizon_title(&text),
                "crash_report",
                trace,
                DateTime::<Utc>::from(modified),
            ));
        }
    }
    if !newly.is_empty() {
        let _ = std::fs::create_dir_all(crash::dir());
        append(&imported_list(), &newly.iter().map(|k| format!("{k}\n")).collect::<String>());
    }
    reports
}

/// La ligne de l'erreur, sous « Description: » (même forme que le rapport de
/// Minecraft), sinon la description elle-même.
fn horizon_title(text: &str) -> String {
    let mut lines = text.lines();
    let description = lines
        .by_ref()
        .find_map(|l| l.strip_prefix("Description:").map(|d| d.trim().to_string()))
        .unwrap_or_default();
    let error = lines.map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    let title = if error.is_empty() { description } else { error.to_string() };
    let title = if title.is_empty() { "Le jeu s'est arrêté".to_string() } else { title };
    title.chars().take(300).collect()
}

#[allow(clippy::too_many_arguments)]
fn report(
    instance_id: &str,
    instance_name: &str,
    mc_version: &str,
    loader: &str,
    signature: String,
    title: String,
    kind: &str,
    trace: String,
    occurred_at: DateTime<Utc>,
) -> CrashReport {
    CrashReport {
        id: uuid::Uuid::new_v4().to_string(),
        instance_id: instance_id.to_string(),
        instance_name: if instance_name.is_empty() { "YuyuFrame".into() } else { instance_name.to_string() },
        signature,
        title,
        kind: kind.to_string(),
        exit_code: None,
        launcher_version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        os_version: None,
        arch: std::env::consts::ARCH.to_string(),
        cpu: None,
        gpu: None,
        ram_total_mb: None,
        mc_version: mc_version.to_string(),
        loader: loader.to_string(),
        java_version: None,
        java_path: None,
        ram_alloc_mb: None,
        jvm_args: Vec::new(),
        mods: Vec::new(),
        uptime_ms: 0,
        stack_trace: Some(trace),
        log_tail: String::new(),
        occurred_at,
        sent_id: None,
        sent_public_id: None,
        sent_at: None,
    }
}
