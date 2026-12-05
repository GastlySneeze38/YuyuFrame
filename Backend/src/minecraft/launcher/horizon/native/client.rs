//! Le client YuyuFrame pour Horizon (`Horizon-Client/`, docs/client-horizon/) : un mod natif comme
//! les autres pour la chaîne de compilation, mais livré **dans** le launcher et compilé contre
//! n'importe quel build d'Horizon.
//!
//! - **Son source** entre dans le launcher à la compilation (`build.rs` → `FILES`). En build de
//!   développement, il est relu dans le dossier du dépôt à chaque lancement : une modification du
//!   client se voit en relançant la partie, sans recompiler le launcher.
//! - **Ses brackets** sont choisis ici, d'après le `surface.json` du build (docs/client-horizon/
//!   brackets.md) : pour chaque point (`src/brackets/<point>/`), le premier bracket, du plus récent
//!   au plus ancien, dont toutes les empreintes de `<bracket>.uses.json` correspondent ; sinon
//!   `none`. Le choix part en `--cfg yuyu_<point>="<bracket>"` sur la crate du mod.
//! - **La compilation reste la vérification finale** : un client qui ne compile pas contre un build
//!   est laissé de côté avec la raison, et la partie se lance sans lui.
//!
//! Le cache est celui des mods natifs : un jeu assemblé se reprend tant que le build et les
//! fichiers du client (donc sa version) ne changent pas.

use anyhow::Result;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

use super::build::{bundle_from_files, Bundle};

/// L'identifiant du mod, celui de `Horizon-Client/horizon-mod.toml`.
pub const ID: &str = "yuyuframe";

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/horizon_client_files.rs"));
}

/// Les fichiers du client : le dossier du dépôt en développement, sinon ceux embarqués.
fn files() -> Vec<(String, Vec<u8>)> {
    #[cfg(debug_assertions)]
    {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("Horizon-Client");
        let mut live = Vec::new();
        collect(&dir, &dir, &mut live);
        if !live.is_empty() {
            live.sort();
            return live;
        }
    }
    embedded::FILES.iter().map(|(name, bytes)| (name.to_string(), bytes.to_vec())).collect()
}

#[cfg(debug_assertions)]
fn collect(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "target" && name != ".horizon" && name != ".git" {
                collect(root, &path, out);
            }
        } else if let (Ok(bytes), Ok(relative)) = (std::fs::read(&path), path.strip_prefix(root)) {
            out.push((relative.to_string_lossy().replace('\\', "/"), bytes));
        }
    }
}

/// Le client, prêt à passer par la chaîne des mods natifs. `None` si ce launcher n'en a pas
/// (build sans le dossier `Horizon-Client/`).
pub fn bundle() -> Option<Result<Bundle>> {
    let files = files();
    if files.is_empty() {
        return None;
    }
    let mut hash = Sha256::new();
    for (name, bytes) in &files {
        hash.update(name.as_bytes());
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    }
    let sha256 = format!("{:x}", hash.finalize());
    Some(bundle_from_files(files, sha256).map(|mut bundle| {
        bundle.any_build = true;
        bundle
    }))
}

/// Les brackets du client pour ce build : un `--cfg` par point. `surface` vide (pas encore lu) :
/// tous les points à `none`.
pub fn choose_brackets(bundle: &mut Bundle, surface: &HashMap<String, String>) {
    bundle.cfgs = brackets(&bundle.files, surface)
        .into_iter()
        .map(|(point, bracket)| format!("yuyu_{point}=\"{bracket}\""))
        .collect();
}

/// (point, bracket retenu ou `none`), dans l'ordre des points.
fn brackets(files: &[(String, Vec<u8>)], surface: &HashMap<String, String>) -> Vec<(String, String)> {
    // point → bracket → empreintes exigées.
    let mut points: BTreeMap<String, BTreeMap<String, Option<Vec<(String, String)>>>> = BTreeMap::new();
    for (name, bytes) in files {
        let Some(rest) = name.strip_prefix("src/brackets/") else { continue };
        let Some((point, file)) = rest.split_once('/') else { continue };
        if !is_ident(point) {
            continue;
        }
        let entry = points.entry(point.to_string()).or_default();
        if let Some(bracket) = file.strip_suffix(".uses.json").filter(|b| is_ident(b)) {
            entry.insert(bracket.to_string(), uses(bytes));
        }
    }
    points
        .into_iter()
        .map(|(point, brackets)| {
            // Le plus récent d'abord : le nom le plus grand (`b` avant `a`).
            let chosen = brackets
                .iter()
                .rev()
                .find(|(_, entries)| {
                    entries.as_ref().is_some_and(|entries| entries.iter().all(|(id, hash)| surface.get(id) == Some(hash)))
                })
                .map(|(name, _)| name.clone())
                .unwrap_or_else(|| "none".into());
            (point, chosen)
        })
        .collect()
}

/// Les éléments qu'un bracket utilise, avec leur empreinte. `None` si le fichier est illisible :
/// un tel bracket n'est jamais retenu.
fn uses(bytes: &[u8]) -> Option<Vec<(String, String)>> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    value
        .get("entries")?
        .as_array()?
        .iter()
        .map(|e| Some((e.get("id")?.as_str()?.to_string(), e.get("hash")?.as_str()?.to_string())))
        .collect()
}

/// Un nom de point ou de bracket : ce qui tient dans un `--cfg` sans échappement.
fn is_ident(name: &str) -> bool {
    !name.is_empty() && name != "none" && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, text: &str) -> (String, Vec<u8>) {
        (name.to_string(), text.as_bytes().to_vec())
    }

    fn uses_json(entries: &[(&str, &str)]) -> String {
        let list: Vec<String> = entries.iter().map(|(id, h)| format!("{{\"id\":\"{id}\",\"hash\":\"{h}\"}}")).collect();
        format!("{{\"made_for\":\"x\",\"entries\":[{}]}}", list.join(","))
    }

    #[test]
    fn le_plus_recent_qui_correspond_sinon_none() {
        let files = vec![
            file("src/brackets/mod.rs", ""),
            file("src/brackets/fov/a.rs", ""),
            file("src/brackets/fov/a.uses.json", &uses_json(&[("hook:fov", "1"), ("type:Fov", "9")])),
            file("src/brackets/fov/b.rs", ""),
            file("src/brackets/fov/b.uses.json", &uses_json(&[("hook:fov", "2"), ("type:Fov", "9")])),
            file("src/brackets/zoom/a.uses.json", &uses_json(&[("hook:zoom", "7")])),
        ];
        let surface: HashMap<String, String> =
            [("hook:fov", "1"), ("type:Fov", "9"), ("hook:zoom", "8")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        assert_eq!(brackets(&files, &surface), [("fov".to_string(), "a".to_string()), ("zoom".to_string(), "none".to_string())]);

        // Quand les deux conviennent, le plus récent l'emporte.
        let both: HashMap<String, String> = [("hook:fov", "2"), ("type:Fov", "9")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        assert_eq!(brackets(&files, &both)[0], ("fov".to_string(), "b".to_string()));
    }

    #[test]
    fn un_uses_illisible_n_est_jamais_retenu() {
        let files = vec![file("src/brackets/fov/a.uses.json", "pas du json")];
        assert_eq!(brackets(&files, &HashMap::new()), [("fov".to_string(), "none".to_string())]);
    }

    /// Le client compilé par la chaîne du launcher, brackets choisis comme au
    /// lancement, avec le compilateur et le SDK déjà installés :
    /// `YF_NATIVE_BASE=<dossier de version ou dossier avec .build-commit> cargo test --lib
    /// compile_le_client -- --ignored --nocapture`. Mesure aussi le temps.
    #[test]
    #[ignore]
    fn compile_le_client() {
        use super::super::{build, sdk, toolchain};
        let base = std::path::PathBuf::from(std::env::var("YF_NATIVE_BASE").expect("YF_NATIVE_BASE"));
        let commit = std::fs::read_to_string(base.join(".build-commit")).expect("commit du build").trim().to_string();
        let rust = toolchain::installed().expect("compilateur installé");
        let dir = sdk::dir_for(&commit);
        let index: sdk::Index = serde_json::from_slice(&std::fs::read(dir.join("sdk.json")).expect("sdk.json")).unwrap();
        let sdk = sdk::Sdk { index, dir };
        let prebuilt = sdk::prebuilt(&sdk.runtime()).unwrap();
        // Comme au lancement : sans `surface.json`, tous les points à `none`.
        let mut surface = HashMap::new();
        if let Ok(bytes) = std::fs::read(sdk.dir.join("surface.json")) {
            sdk::tests_collect(&serde_json::from_slice(&bytes).unwrap(), &mut surface);
        }
        let mut bundle = bundle().expect("client").expect("lisible");
        choose_brackets(&mut bundle, &surface);
        println!("brackets : {:?}", bundle.cfgs);
        build::judge(&mut bundle, &commit, Some(&surface), &prebuilt, &sdk.api().join("deps")).expect("compatible");
        let started = std::time::Instant::now();
        let built = build::build("essai-client", &rust, &sdk, &base, vec![bundle], Vec::new(), None, None, &|id, n, t| println!("{id} {n}/{t}"), &|| false).unwrap();
        println!("{:?} en {:?}, laissés : {:?}", built.dir, started.elapsed(), built.left_out);
        assert_eq!(built.mods, [ID]);
    }

    #[test]
    fn le_client_du_depot_est_un_mod_natif_lisible() {
        let bundle = bundle().expect("le dossier Horizon-Client").expect("lisible");
        assert_eq!(bundle.id, ID);
        assert!(bundle.any_build);
        assert_eq!(bundle.side, "client");
    }
}
