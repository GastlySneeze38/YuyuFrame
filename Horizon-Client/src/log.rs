//! Le journal du client pour cette partie : `<instance>/horizon/yuyuframe.log`.
//!
//! Le launcher lance Horizon avec `HORIZON_HOME=<instance>/horizon` (journaux et rapports du jeu) :
//! notre journal se range à côté des siens. Sans cette variable (jeu lancé à la main), il va dans
//! `horizon/` sous le dossier de jeu.

use std::path::PathBuf;
use std::sync::OnceLock;

use yuyu_platform::journal::Journal;

fn journal() -> &'static Journal {
    static JOURNAL: OnceLock<Journal> = OnceLock::new();
    JOURNAL.get_or_init(|| {
        let dir = std::env::var_os("HORIZON_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("horizon"));
        let journal = Journal::open(&dir.join("yuyuframe.log"));
        journal.info(&format!("Client YuyuFrame {} chargé", env!("CARGO_PKG_VERSION")));
        journal
    })
}

pub fn info(message: &str) {
    journal().info(message);
}

pub fn warn(message: &str) {
    journal().warn(message);
}

pub fn error(message: &str) {
    journal().error(message);
}
