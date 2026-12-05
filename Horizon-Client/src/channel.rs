//! Le canal avec le launcher, tenu par un seul fil (`yf-link`), comme dans l'agent Java : le jeu
//! pose ses questions, le launcher répond (docs/launcher/canal-launcher-jeu.md).
//!
//! Pour l'instant : `ready` une fois, puis `token` toutes les 20 secondes (le jeton d'accès du
//! compte YuyuFrame, gardé en mémoire pour les modules qui en auront besoin — amis, présence).
//! Le jeton n'est jamais écrit au journal.

use std::sync::{Mutex, Once};
use std::time::Duration;

use yuyu_platform::link::Link;

use crate::log;

/// Comme l'agent Java : le jeton dure 15 minutes, on le redemande bien avant.
const TOKEN_EVERY: Duration = Duration::from_secs(20);

/// Le dernier jeton reçu, et si le joueur veut apparaître comme joueur YuyuFrame.
#[allow(dead_code)] // Lu par les modules à venir (amis, présence).
pub struct Token {
    pub access: String,
    pub visible: bool,
}

static TOKEN: Mutex<Option<Token>> = Mutex::new(None);

/// Démarre le fil du canal, une fois par partie. Sans launcher (jeu lancé à la main), le client
/// tourne sans ce que le canal apporte.
pub fn start() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let spawned = std::thread::Builder::new().name("yf-link".into()).spawn(|| {
            // Le fil vit hors de toute accroche : il se garde lui-même.
            let ended = std::panic::catch_unwind(run);
            if ended.is_err() {
                log::error("Le fil du canal avec le launcher a paniqué ; le client continue sans lui.");
            }
        });
        if let Err(e) = spawned {
            log::warn(&format!("Fil du canal non démarré : {e}"));
        }
    });
}

fn run() {
    let Some(mut link) = Link::connect() else {
        log::info("Pas de canal avec le launcher (jeu lancé sans lui) : comptes et jeton indisponibles.");
        return;
    };
    match link.ask(&["ready"]) {
        Ok(reply) if reply.first().map(String::as_str) == Some("ok") => log::info("Canal avec le launcher ouvert"),
        Ok(reply) => log::warn(&format!("Le launcher répond à « ready » : {}", reply.join(" "))),
        Err(e) => {
            log::warn(&format!("Canal avec le launcher perdu : {e}"));
            return;
        }
    }
    loop {
        match link.ask(&["token"]) {
            Ok(reply) => store_token(&reply),
            Err(e) => {
                log::info(&format!("Canal avec le launcher fermé : {e}"));
                *TOKEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
                return;
            }
        }
        std::thread::sleep(TOKEN_EVERY);
    }
}

/// `token⇥<1|0 visible>⇥<jeton>⇥<compte Minecraft>`, `-` pour ce qui manque
/// (`play/game_link.rs::answer` du launcher) ; `error⇥…` en cas d'échec.
fn store_token(reply: &[String]) {
    let token = match reply {
        [kind, visible, access, ..] if kind == "token" && access != "-" && !access.is_empty() => {
            Some(Token { access: access.clone(), visible: visible == "1" })
        }
        _ => None,
    };
    let mut slot = TOKEN.lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_some() != token.is_some() {
        log::info(if token.is_some() { "Compte YuyuFrame disponible" } else { "Pas de compte YuyuFrame connecté" });
    }
    *slot = token;
}
