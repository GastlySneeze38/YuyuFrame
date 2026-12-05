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

/// Ce qu'il faut pour qu'un bracket qui modifie le jeu (`<bracket>.mixins.toml`) soit retenu : la
/// route « engine » sur ce build.
pub struct EnginePins<'a> {
    /// Le commit du build joué : les mixins s'appliquent à SON source.
    pub commit: &'a str,
    /// La révision de horizon-mixins que donne le `sdk.json` du build.
    pub mixins: &'a str,
}

/// Les brackets du client pour ce build : un `--cfg` par point. `surface` vide (pas encore lu) :
/// tous les points à `none`. Sans `engine`, les brackets qui modifient le jeu ne sont pas retenus ;
/// avec, ceux retenus apportent leurs lignes `[[native.mixin]]` au manifeste, épinglé sur ce build
/// (le client se compile contre le source du build joué, donc ses mixins aussi).
pub fn choose_brackets(bundle: &mut Bundle, surface: &HashMap<String, String>, engine: Option<&EnginePins>) -> Result<()> {
    let chosen = brackets(&bundle.files, surface, engine.is_some());
    bundle.cfgs = chosen.iter().map(|(point, bracket)| format!("yuyu_{point}=\"{bracket}\"")).collect();
    let rows: Vec<toml::Value> = chosen
        .iter()
        .filter_map(|(point, bracket)| bundle.files.iter().find(|(n, _)| *n == mixins_file(point, bracket)))
        .map(|(name, bytes)| {
            let table: toml::Table = String::from_utf8_lossy(bytes).parse().map_err(|e| anyhow::anyhow!("{name} : {e}"))?;
            let rows = table.get("native").and_then(|n| n.get("mixin")).and_then(|m| m.as_array()).cloned().unwrap_or_default();
            Ok(rows)
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    if let (Some(pins), false) = (engine, rows.is_empty()) {
        let entry = bundle
            .files
            .iter_mut()
            .find(|(n, _)| n == "horizon-mod.toml")
            .ok_or_else(|| anyhow::anyhow!("pas de horizon-mod.toml"))?;
        let mut manifest: toml::Table = String::from_utf8_lossy(&entry.1).parse()?;
        let native = manifest
            .get_mut("native")
            .and_then(|n| n.as_table_mut())
            .ok_or_else(|| anyhow::anyhow!("horizon-mod.toml sans [native]"))?;
        native.insert("horizon".into(), pins.commit.into());
        native.insert("mixins".into(), pins.mixins.into());
        let list = native.entry("mixin").or_insert_with(|| toml::Value::Array(Vec::new()));
        if let Some(list) = list.as_array_mut() {
            list.extend(rows);
        }
        entry.1 = manifest.to_string().into_bytes();
        bundle.made_for = pins.commit.to_string();
        bundle.engine = Some("modifie le code du jeu");
        bundle.mixins = true;
    }
    // L'empreinte suit le choix : sans ça, un client compilé avec une porte serait repris tel quel
    // pour le même build sans elle (et inversement).
    let mut hash = Sha256::new();
    hash.update(&bundle.sha256);
    for cfg in &bundle.cfgs {
        hash.update(cfg.as_bytes());
    }
    if let Some(manifest) = bundle.files.iter().find(|(n, _)| n == "horizon-mod.toml") {
        hash.update(&manifest.1);
    }
    bundle.sha256 = format!("{:x}", hash.finalize());
    Ok(())
}

/// Le fichier des lignes `[[native.mixin]]` d'un bracket qui modifie le jeu.
fn mixins_file(point: &str, bracket: &str) -> String {
    format!("src/brackets/{point}/{bracket}.mixins.toml")
}

/// (point, bracket retenu ou `none`), dans l'ordre des points. `engine` : les brackets qui
/// modifient le jeu peuvent être retenus.
fn brackets(files: &[(String, Vec<u8>)], surface: &HashMap<String, String>, engine: bool) -> Vec<(String, String)> {
    let changes_game = |point: &str, bracket: &str| files.iter().any(|(n, _)| *n == mixins_file(point, bracket));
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
                .filter(|(name, _)| engine || !changes_game(&point, name))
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
        assert_eq!(brackets(&files, &surface, false), [("fov".to_string(), "a".to_string()), ("zoom".to_string(), "none".to_string())]);

        // Quand les deux conviennent, le plus récent l'emporte.
        let both: HashMap<String, String> = [("hook:fov", "2"), ("type:Fov", "9")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        assert_eq!(brackets(&files, &both, false)[0], ("fov".to_string(), "b".to_string()));
    }

    #[test]
    fn un_uses_illisible_n_est_jamais_retenu() {
        let files = vec![file("src/brackets/fov/a.uses.json", "pas du json")];
        assert_eq!(brackets(&files, &HashMap::new(), false), [("fov".to_string(), "none".to_string())]);
    }

    fn manifest() -> (String, Vec<u8>) {
        file(
            "horizon-mod.toml",
            "id = \"yuyuframe\"\nversion = \"0.1.0\"\nside = \"client\"\n[native]\ngame = \"26.3\"\nhorizon = \"aaaa\"\nmixins = \"bbbb\"\n",
        )
    }

    fn client(files: Vec<(String, Vec<u8>)>) -> Bundle {
        let mut all = vec![manifest(), file("Cargo.toml", "[package]\nname = \"yuyu-horizon-mod\"\n")];
        all.extend(files);
        let mut bundle = bundle_from_files(all, "0".repeat(64)).unwrap();
        bundle.any_build = true;
        bundle
    }

    /// Une porte qui modifie le jeu : retenue seulement avec la route engine, et alors ses
    /// mixins entrent dans le manifeste, épinglé sur le build joué.
    #[test]
    fn une_porte_a_mixins_n_entre_qu_avec_la_route_engine() {
        let files = vec![
            file("src/brackets/gpu/menu_blur.uses.json", &uses_json(&[])),
            file("src/brackets/gpu/menu_blur.mixins.toml", "[[native.mixin]]\nid = \"x\"\ntarget = \"t\"\nkind = \"HEAD\"\nhelper = \"src/h.rs\"\n"),
        ];
        let mut plain = client(files.clone());
        choose_brackets(&mut plain, &HashMap::new(), None).unwrap();
        assert_eq!(plain.cfgs, ["yuyu_gpu=\"none\""]);
        assert!(plain.engine.is_none() && !plain.mixins);

        let mut gpu = client(files);
        let pins = EnginePins { commit: "cccc", mixins: "dddd" };
        choose_brackets(&mut gpu, &HashMap::new(), Some(&pins)).unwrap();
        assert_eq!(gpu.cfgs, ["yuyu_gpu=\"menu_blur\""]);
        assert!(gpu.engine.is_some() && gpu.mixins);
        assert_eq!(gpu.made_for, "cccc");
        let manifest: toml::Table = String::from_utf8_lossy(gpu.file("horizon-mod.toml").unwrap()).parse().unwrap();
        assert_eq!(manifest["native"]["horizon"].as_str(), Some("cccc"));
        assert_eq!(manifest["native"]["mixins"].as_str(), Some("dddd"));
        assert_eq!(manifest["native"]["mixin"].as_array().unwrap().len(), 1);
        // Les deux variantes ne partagent jamais une DLL en cache.
        assert_ne!(plain.sha256, gpu.sha256);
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
        // Comme au lancement : la route engine si son outil est déjà construit pour ce build.
        let rev = sdk.index.mixins.as_ref().map(|m| m.rev.clone()).unwrap_or_default();
        let pins = EnginePins { commit: &commit, mixins: &rev };
        let engine = if std::env::var_os("YF_SANS_PORTE").is_some() { None } else { Some(&pins) };
        choose_brackets(&mut bundle, &surface, engine).unwrap();
        println!("brackets : {:?}", bundle.cfgs);
        build::judge(&mut bundle, &commit, Some(&surface), &prebuilt, &sdk.api().join("deps")).expect("compatible");
        // La route engine avec les outils déjà construits pour ce build (un lancement les prépare).
        let tools = bundle.engine.map(|_| {
            use super::super::{engine, root};
            let source = root().join("source").join(&commit);
            let whole = engine::whole(&sdk).expect("jeu précompilé entier");
            let generator = engine::ensure_gen(&rust, &source, &commit).expect("yuyu-horizon-gen");
            let mixins = root().join("tools").join(format!("mixins-{}", &rev[..12])).join("bin").join("horizon-mixins.exe");
            assert!(mixins.is_file(), "horizon-mixins pas encore construit pour {rev}");
            build::EngineTools { whole, generator, source, mixins: Some(mixins) }
        });
        let started = std::time::Instant::now();
        let built = build::build(
            "essai-client",
            &rust,
            &sdk,
            &base,
            vec![bundle],
            Vec::new(),
            tools.as_ref().map(|t| t.whole.as_path()),
            tools.as_ref(),
            &|id, n, t| println!("{id} {n}/{t}"),
            &|| false,
        )
        .unwrap();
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
