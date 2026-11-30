//! Ce qu'un téléphone refuse de faire (2026-11-30).
//!
//! Le téléphone ne fait tourner qu'Horizon, lié dans l'appli. Le jeu Java du
//! PC, son Java, ses loaders et ses mods n'y ont aucun sens : les télécharger
//! remplirait le téléphone pour rien, et lancer la chaîne (un modpack de
//! serveur → ses mods → Java → le lancement) finissait sur une erreur
//! incompréhensible au bout de plusieurs centaines de mégaoctets.
//!
//! L'interface du téléphone ne propose pas ces gestes, mais elle peut en
//! oublier un : chaque commande qui y mène refait donc le contrôle ici, et
//! répond par une erreur `phone_unsupported` qui dit quoi faire à la place.
//! Les fonctions profondes (téléchargement de Java, lancement du jeu Java)
//! refusent aussi, en dernier filet.
//!
//! Pour changer une instance du PC depuis le téléphone, il y a l'écran Sync :
//! ses réglages, et ses mods ajoutés à la liste du cloud sans être
//! téléchargés (`sync::push_pull::sync_remote_add_mod`).

use crate::server::error::ApiError;

/// Vrai dans l'appli Android ou iPhone.
pub const IS_PHONE: bool = cfg!(any(target_os = "android", target_os = "ios"));

/// Code stable lu par l'interface (`lib/apiError.ts`).
pub const CODE: &str = "phone_unsupported";

/// Ce que le téléphone propose à la place, ajouté à chaque refus.
const INSTEAD: &str = "Pour changer une instance du PC depuis ton téléphone, passe par l'écran Sync.";

fn error(what: &str) -> String {
    String::from(ApiError::new(CODE, format!("{what} {INSTEAD}")))
}

/// Refuse sur téléphone ce qui n'existe que pour le jeu Java du PC.
pub fn desktop_only(what: &str) -> Result<(), String> {
    check(IS_PHONE, what)
}

fn check(phone: bool, what: &str) -> Result<(), String> {
    if phone { Err(error(what)) } else { Ok(()) }
}

/// Le seul loader qu'un téléphone crée et lance : Horizon.
pub fn loader_allowed(phone: bool, loader: &str) -> bool {
    !phone || loader.trim().eq_ignore_ascii_case("horizon")
}

/// Refuse sur téléphone une instance qui n'est pas Horizon (création,
/// changement de loader, copie, import, lancement, mods).
pub fn require_phone_loader(loader: &str) -> Result<(), String> {
    if loader_allowed(IS_PHONE, loader) {
        Ok(())
    } else {
        Err(error(&format!(
            "Une instance {} est faite pour le jeu Java du PC : sur téléphone, seules les instances Horizon se créent, se modifient et se lancent.",
            if loader.trim().is_empty() { "Java" } else { loader.trim() },
        )))
    }
}

/// Le même contrôle pour une instance existante, par son identifiant.
pub async fn require_phone_instance(state: &crate::state::SharedState, instance_id: &str) -> Result<(), String> {
    if !IS_PHONE {
        return Ok(());
    }
    let loader = {
        let s = state.read().await;
        let db = s.db.lock().await;
        // Toute la base, pas seulement les instances du compte connecté :
        // le refus ne doit pas dépendre de qui est connecté.
        db.query_row("SELECT loader FROM instances WHERE id = ?1", [instance_id], |r| r.get::<_, String>(0)).ok()
    };
    match loader {
        Some(loader) => require_phone_loader(&loader),
        None => Err("Instance introuvable".into()),
    }
}

/// Le dernier filet des fonctions profondes, qui parlent `anyhow`.
pub fn deny_deep(what: &str) -> anyhow::Result<()> {
    if IS_PHONE {
        anyhow::bail!("{what} : impossible sur téléphone, le jeu Java ne tourne que sur PC. {INSTEAD}")
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_telephone_ne_garde_qu_horizon() {
        assert!(loader_allowed(true, "horizon"));
        assert!(loader_allowed(true, " Horizon "));
        for loader in ["vanilla", "fabric", "forge", "neoforge", "quilt", ""] {
            assert!(!loader_allowed(true, loader), "{loader} accepté sur téléphone");
        }
    }

    #[test]
    fn le_pc_garde_tout() {
        for loader in ["vanilla", "fabric", "forge", "neoforge", "quilt", "horizon"] {
            assert!(loader_allowed(false, loader));
        }
        assert!(check(false, "x").is_ok());
    }

    #[test]
    fn le_refus_porte_le_code_et_la_solution() {
        let e = check(true, "Installer Java ici est impossible.").unwrap_err();
        let v: serde_json::Value = serde_json::from_str(&e).unwrap();
        assert_eq!(v["code"], CODE);
        assert!(v["message"].as_str().unwrap().contains("écran Sync"));
    }
}
