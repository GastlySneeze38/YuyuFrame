//! Le canal avec le launcher, côté jeu (docs/launcher/canal-launcher-jeu.md).
//!
//! **Le jeu pose une question, le launcher répond** : une ligne dans chaque sens, champs séparés
//! par des tabulations. Le launcher ne parlant jamais le premier, un seul fil tient le canal.
//!
//! Sur PC, c'est le tube nommé que le launcher crée avant de lancer le jeu et dont il donne le
//! chemin complet dans `YUYU_GAME_PIPE`. Le launcher vérifie que le processus connecté est bien
//! le jeu qu'il a lancé. Android et iOS auront leur transport (phase 5), avec le même protocole.

use std::io::{BufRead, BufReader, Read, Write};

/// La variable d'environnement qui donne le tube (`play/game_link.rs::PIPE_ENV` du launcher).
pub const PIPE_ENV: &str = "YUYU_GAME_PIPE";

/// Une réponse plus longue est refusée : rien de ce que le launcher envoie n'en approche.
const MAX_REPLY: usize = 256 * 1024;

/// Le canal ouvert.
pub struct Link {
    writer: std::fs::File,
    reader: BufReader<std::fs::File>,
}

impl Link {
    /// Ouvre le tube que donne le launcher. `None` sans launcher (jeu lancé à la main), hors de
    /// Windows, ou si le tube refuse : le client fonctionne alors sans ce que le launcher lui
    /// apporte (comptes, jeton).
    pub fn connect() -> Option<Self> {
        let name = std::env::var(PIPE_ENV).ok()?;
        Self::open(&name).ok()
    }

    /// Ouvre un tube par son chemin complet (`\\.\pipe\…`).
    pub fn open(path: &str) -> std::io::Result<Self> {
        if !cfg!(windows) || !path.starts_with(r"\\.\pipe\") {
            return Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "canal du launcher indisponible ici"));
        }
        let file = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
        let reader = BufReader::new(file.try_clone()?);
        Ok(Self { writer: file, reader })
    }

    /// Pose une question (ses champs, sans tabulation ni retour à la ligne) et rend les champs
    /// de la réponse. Bloquant : à appeler depuis le fil du canal, jamais depuis une accroche
    /// du jeu.
    pub fn ask(&mut self, fields: &[&str]) -> std::io::Result<Vec<String>> {
        let line = question(fields)?;
        self.writer.write_all(line.as_bytes())?;
        self.writer.flush()?;
        let mut reply = String::new();
        let read = (&mut self.reader).take(MAX_REPLY as u64 + 1).read_line(&mut reply)?;
        if read == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "le launcher a fermé le canal"));
        }
        if read > MAX_REPLY {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "réponse du launcher trop longue"));
        }
        Ok(answer(&reply))
    }
}

/// La ligne d'une question. Un champ qui contient une tabulation ou un retour à la ligne
/// casserait le protocole : refusé.
fn question(fields: &[&str]) -> std::io::Result<String> {
    if fields.is_empty() || fields.iter().any(|f| f.contains(['\t', '\n', '\r'])) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "question invalide"));
    }
    Ok(format!("{}\n", fields.join("\t")))
}

/// Les champs d'une réponse.
fn answer(line: &str) -> Vec<String> {
    line.trim_end_matches(['\r', '\n']).split('\t').map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_question_est_une_ligne_a_tabulations() {
        assert_eq!(question(&["switch", "abc"]).unwrap(), "switch\tabc\n");
        assert!(question(&[]).is_err());
        assert!(question(&["a\tb"]).is_err());
        assert!(question(&["a\nb"]).is_err());
    }

    #[test]
    fn une_reponse_se_decoupe_en_champs() {
        assert_eq!(answer("token\tabc\t1\r\n"), ["token", "abc", "1"]);
        assert_eq!(answer("ok\n"), ["ok"]);
    }

    #[test]
    fn sans_launcher_pas_de_canal() {
        assert!(Link::open("C:/pas-un-tube").is_err());
    }
}
