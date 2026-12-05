//! Le journal du client : `yuyuframe.log`, le pendant de `LauncherLog` de l'agent Java.
//!
//! Une ligne par message, horodatée en temps universel (`2026-12-05 14:03:12Z`) : la bibliothèque
//! standard ne connaît pas le fuseau de la machine. Le fichier est renommé en `.old.log` à
//! l'ouverture au-delà de 5 Mo, pour qu'il ne grossisse pas sans fin d'une partie à l'autre.
//!
//! Écrire au journal ne doit jamais faire échouer l'appelant : une écriture ratée est perdue,
//! sans plus.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Au-delà, l'ancien journal est mis de côté à l'ouverture.
const ROTATE_AT: u64 = 5 * 1024 * 1024;

/// La gravité d'un message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    fn tag(self) -> &'static str {
        match self {
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        }
    }
}

/// Le journal ouvert. Un seul par partie, partagé par tout le client.
pub struct Journal {
    path: PathBuf,
    file: Mutex<Option<File>>,
}

impl Journal {
    /// Ouvre (ou crée) le journal à `path`, en mettant de côté un ancien trop gros. Un journal
    /// qui ne s'ouvre pas reste utilisable : il n'écrit simplement rien.
    pub fn open(path: &Path) -> Self {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::metadata(path).is_ok_and(|m| m.len() > ROTATE_AT) {
            let _ = std::fs::rename(path, path.with_extension("old.log"));
        }
        let file = OpenOptions::new().create(true).append(true).open(path).ok();
        Self { path: path.to_path_buf(), file: Mutex::new(file) }
    }

    /// Où il écrit.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Écrit une ligne. Un message sur plusieurs lignes (une trace de panique) garde ses lignes,
    /// décalées pour qu'on voie où il finit.
    pub fn write(&self, level: Level, message: &str) {
        let line = format_line(now_utc(), level, message);
        // Un journal empoisonné par une panique ailleurs reste utilisable.
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(file) = file.as_mut() {
            let _ = file.write_all(line.as_bytes());
            let _ = file.flush();
        }
    }

    pub fn info(&self, message: &str) {
        self.write(Level::Info, message);
    }

    pub fn warn(&self, message: &str) {
        self.write(Level::Warn, message);
    }

    pub fn error(&self, message: &str) {
        self.write(Level::Error, message);
    }
}

/// Une ligne du journal, fin de ligne comprise.
fn format_line(seconds: u64, level: Level, message: &str) -> String {
    let mut out = format!("[{}] [{}] ", timestamp(seconds), level.tag());
    let mut lines = message.lines();
    out.push_str(lines.next().unwrap_or(""));
    for rest in lines {
        out.push_str("\n    ");
        out.push_str(rest);
    }
    out.push('\n');
    out
}

fn now_utc() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// `AAAA-MM-JJ HH:MM:SSZ` depuis des secondes Unix (algorithme `civil_from_days` de Howard
/// Hinnant, valable sur tout le calendrier grégorien proleptique).
fn timestamp(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    let (h, m, s) = (rest / 3600, rest % 3600 / 60, rest % 60);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {h:02}:{m:02}:{s:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horodatage_en_temps_universel() {
        assert_eq!(timestamp(0), "1970-01-01 00:00:00Z");
        // 2026-12-05 14:03:12 UTC.
        assert_eq!(timestamp(1_796_479_392), "2026-12-05 14:03:12Z");
        // 29 février d'une année bissextile.
        assert_eq!(timestamp(1_709_164_800), "2024-02-29 00:00:00Z");
    }

    #[test]
    fn un_message_sur_plusieurs_lignes_reste_lisible() {
        let line = format_line(0, Level::Error, "panique\nà la ligne 2");
        assert_eq!(line, "[1970-01-01 00:00:00Z] [ERROR] panique\n    à la ligne 2\n");
    }

    #[test]
    fn le_journal_ecrit_a_la_suite() {
        let dir = std::env::temp_dir().join(format!("yuyu-journal-{}", std::process::id()));
        let path = dir.join("yuyuframe.log");
        let _ = std::fs::remove_dir_all(&dir);
        Journal::open(&path).info("premier");
        Journal::open(&path).warn("second");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("[INFO] premier\n"));
        assert!(text.contains("[WARN] second\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
