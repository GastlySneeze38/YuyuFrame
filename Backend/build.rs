use std::path::{Path, PathBuf};

fn main() {
    embed_horizon_client();
    tauri_build::build()
}

/// Le source du client YuyuFrame pour Horizon (`../Horizon-Client`) entre dans le launcher, qui le
/// compile chez le joueur contre le build d'Horizon de l'instance
/// (`minecraft/launcher/horizon/native/client.rs`). On génère une liste de `include_bytes!` plutôt
/// qu'une archive : pas de dépendance de plus pour le build, et cargo recompile dès qu'un fichier
/// du client change.
fn embed_horizon_client() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let root = manifest.join("..").join("Horizon-Client");
    let mut files = Vec::new();
    if root.is_dir() {
        collect(&root, &root, &mut files);
    }
    files.sort();
    println!("cargo:rerun-if-changed={}", root.display());
    let mut out = String::from("/// Le source du client Horizon : (chemin relatif, contenu). Généré par `build.rs`.\npub static FILES: &[(&str, &[u8])] = &[\n");
    for (relative, absolute) in &files {
        println!("cargo:rerun-if-changed={}", absolute.display());
        out.push_str(&format!("    ({relative:?}, include_bytes!({:?})),\n", absolute.display().to_string()));
    }
    out.push_str("];\n");
    let dest = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("horizon_client_files.rs");
    std::fs::write(dest, out).expect("liste des fichiers du client Horizon");
}

/// Les fichiers du client, sans ce qui se fabrique sur place (`target/`, le SDK `.horizon/`).
fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name == "target" || name == ".horizon" || name == ".git" {
                continue;
            }
            println!("cargo:rerun-if-changed={}", path.display());
            collect(root, &path, out);
        } else if path.is_file() {
            let relative = path.strip_prefix(root).expect("sous le client").to_string_lossy().replace('\\', "/");
            out.push((relative, path));
        }
    }
}
