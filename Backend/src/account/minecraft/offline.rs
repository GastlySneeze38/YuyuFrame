use md5::{Digest, Md5};

use crate::db;
use crate::state::SharedState;

use super::accounts::AccountInfo;

/// UUID hors-ligne — convention standard du client vanilla pour les comptes
/// non-premium (`UUID.nameUUIDFromBytes` sur `"OfflinePlayer:<pseudo>"`, MD5
/// avec les bits de version(3)/variant forcés) : les serveurs en mode
/// `online-mode=false` recalculent exactement le même UUID côté serveur.
pub(crate) fn offline_uuid(username: &str) -> String {
    let input = format!("OfflinePlayer:{}", username);
    let mut hash: [u8; 16] = Md5::digest(input.as_bytes()).into();
    hash[6] = (hash[6] & 0x0f) | 0x30;
    hash[8] = (hash[8] & 0x3f) | 0x80;
    let hex: String = hash.iter().map(|b| format!("{:02x}", b)).collect();
    format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32])
}

// Pas de vrai token Microsoft à rafraîchir pour un compte hors ligne — une
// expiration très lointaine, en plus de `is_offline` (voir
// `account::fresh_session`), garantit qu'aucun rafraîchissement n'est tenté.
pub(crate) const NEVER_EXPIRES: i64 = 253_402_300_799; // 9999-12-31

/// Ajoute un compte local "hors ligne" (pas d'authentification Microsoft) —
/// utilisable uniquement sur des serveurs en mode `online-mode=false`.
/// Pseudo revalidé ici (mêmes règles que Mojang : 1-16 caractères
/// alphanumériques/underscore) même si le frontend valide déjà.
#[tauri::command]
pub async fn mc_add_offline(
    state: tauri::State<'_, SharedState>,
    username: String,
) -> Result<AccountInfo, String> {
    let username = username.trim().to_string();
    if username.is_empty() || username.len() > 16 || !username.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("Pseudo invalide (1-16 caractères, lettres/chiffres/_ uniquement)".to_string());
    }

    let uuid = offline_uuid(&username);

    // Aucun compte YuyuFrame requis : les comptes Minecraft appartiennent au
    // PC (voir `account::minecraft::store`).
    {
        let s = state.read().await;
        let conn = s.db.lock().await;
        db::upsert_mc_session(&conn, &username, &uuid, "offline", "", NEVER_EXPIRES, true)
            .map_err(|e| e.to_string())?;
    }

    let info = super::activate_account(&state, &uuid).await?;
    crate::integrations::analytics::capture("offline_account_created", serde_json::json!({}));
    Ok(info)
}
