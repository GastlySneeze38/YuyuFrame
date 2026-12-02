//! Le calendrier de l'avent (LauncherAPI `GET /v1/advent`,
//! `POST /v1/advent/{day}/open`) et ce que le compte possède de la
//! bibliothèque (`GET /v1/me/cosmetics`), dont les couleurs de l'interface.
//!
//! Le serveur décide de tout (quel jour s'ouvre, ce qu'une case contient) :
//! ces commandes ne font que relayer.

use serde_json::Value;

use crate::server as api;
use crate::state::SharedState;

/// Le calendrier du moment et mes cases ; `{ calendar: null }` hors saison.
#[tauri::command]
pub async fn advent_state(state: tauri::State<'_, SharedState>) -> Result<Value, String> {
    api::get(&state, "/advent", &[]).await.map_err(String::from)
}

/// Ouvre une case : rend `{ reward, calendar }`, la récompense déjà accordée.
#[tauri::command]
pub async fn advent_open(state: tauri::State<'_, SharedState>, day: i16) -> Result<Value, String> {
    if !(1..=31).contains(&day) {
        return Err("Case inconnue".into());
    }
    api::post(&state, &format!("/advent/{day}/open"), Value::Null).await.map_err(String::from)
}

/// Ma bibliothèque : bannières et couleurs de profil, couleurs du launcher, titres.
#[tauri::command]
pub async fn cosmetics_mine(state: tauri::State<'_, SharedState>) -> Result<Value, String> {
    api::get(&state, "/me/cosmetics", &[]).await.map_err(String::from)
}
