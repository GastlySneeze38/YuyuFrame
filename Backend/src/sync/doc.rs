//! Le bloc de synchronisation d'une instance : sa config, et la liste de ce
//! qui se retélécharge.
//!
//! Refonte du 2026-11-28. Le serveur ne stocke plus aucun fichier de jeu :
//! 600 Kio par compte au plus, pour que 20 000 comptes tiennent sur 12 Go
//! (`Server/LauncherAPI/src/launcher/sync.rs`). Une instance devient donc :
//!
//! - ses **fichiers de config** (`config/`, `options.txt`, réglages des
//!   shaders, liste des serveurs, options du client intégré…), en entier :
//!   ils ne pèsent presque rien et n'existent nulle part ailleurs ;
//! - pour chaque mod, pack de ressources et shader, une **référence** : où le
//!   retélécharger (Modrinth, CurseForge, registre d'Horizon), ou, quand
//!   personne ne le connaît, son seul nom — l'interface le montre alors comme
//!   « à retélécharger ».
//!
//! Format, opaque pour le serveur : une trame zstd contenant
//! `MAGIC`, la longueur de l'en-tête (u32 petit-boutiste), l'en-tête en JSON,
//! puis le contenu des fichiers de config bout à bout, dans l'ordre de
//! l'en-tête.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;
const MAGIC: &[u8; 4] = b"YFS1";
/// Niveau de compression : le bloc est petit, compresser fort ne coûte rien
/// et c'est la place du serveur qu'on économise.
const LEVEL: i32 = 19;
/// Taille décompressée maximale acceptée : un bloc ne doit pas pouvoir faire
/// exploser la mémoire de l'appareil qui le lit.
const MAX_RAW: usize = 32 * 1024 * 1024;

/// Où le retrouver. Tout ce qui n'est pas `Unknown` se retélécharge seul,
/// sauf un fichier CurseForge sans `url` (son auteur refuse les launchers
/// tiers) : il se télécharge à la main depuis sa page.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "source", rename_all = "lowercase")]
pub enum Origin {
    Modrinth { project_id: String, version_id: String, url: String },
    Curseforge { mod_id: u64, file_id: u64, url: Option<String> },
    Horizon { project_id: String, version: String },
    Unknown,
}

impl Origin {
    /// Se réinstalle sans que l'utilisateur ait rien à faire.
    pub fn automatic(&self) -> bool {
        match self {
            Origin::Modrinth { .. } | Origin::Horizon { .. } => true,
            Origin::Curseforge { url, .. } => url.is_some(),
            Origin::Unknown => false,
        }
    }
}

/// Un mod, un pack ou un shader.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ContentRef {
    /// Dossier de l'instance : `mods`, `resourcepacks`, `shaderpacks`,
    /// `horizon-mods` ou `horizon-native-mods`.
    pub folder: String,
    /// Nom du fichier, `.disabled` compris : il dit si le mod était actif.
    pub file: String,
    pub size: u64,
    /// SHA-1 du fichier : reconnaître le même fichier remis à la main, et
    /// vérifier ce qu'on retélécharge.
    pub sha1: String,
    #[serde(flatten)]
    pub origin: Origin,
}

impl ContentRef {
    pub fn key(&self) -> String {
        format!("{}/{}", self.folder, self.file)
    }
}

#[derive(Serialize, Deserialize, Debug)]
struct Header {
    version: u32,
    /// (chemin, taille) de chaque fichier de config, dans l'ordre du contenu.
    files: Vec<(String, u32)>,
    refs: Vec<ContentRef>,
}

/// Le contenu d'un bloc, une fois ouvert.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SyncDoc {
    /// Fichiers de config par chemin (« options.txt », « config/sodium.json »).
    /// Les chemins qui commencent par `@` ne sont pas des fichiers de
    /// l'instance (voir `crate::sync::config::CLIENT_OPTIONS`).
    pub files: BTreeMap<String, Vec<u8>>,
    /// Mods, packs et shaders, par `ContentRef::key`.
    pub refs: BTreeMap<String, ContentRef>,
}

impl SyncDoc {
    /// Ce que l'interface affiche comme nombre d'éléments.
    pub fn items(&self) -> usize {
        self.files.len() + self.refs.len()
    }

    /// Éléments que l'utilisateur devra retélécharger lui-même.
    pub fn manual(&self) -> usize {
        self.refs.values().filter(|r| !r.origin.automatic()).count()
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let header = Header {
            version: VERSION,
            files: self.files.iter().map(|(p, d)| (p.clone(), d.len() as u32)).collect(),
            refs: self.refs.values().cloned().collect(),
        };
        let json = serde_json::to_vec(&header).map_err(|e| e.to_string())?;
        let mut raw = Vec::with_capacity(8 + json.len() + self.files.values().map(Vec::len).sum::<usize>());
        raw.extend_from_slice(MAGIC);
        raw.extend_from_slice(&(json.len() as u32).to_le_bytes());
        raw.extend_from_slice(&json);
        for data in self.files.values() {
            raw.extend_from_slice(data);
        }
        zstd::bulk::compress(&raw, LEVEL).map_err(|e| e.to_string())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let raw = zstd::bulk::decompress(bytes, MAX_RAW).map_err(|_| "Bloc de synchronisation illisible".to_string())?;
        if raw.len() < 8 || &raw[..4] != MAGIC {
            return Err("Bloc de synchronisation inconnu".into());
        }
        let len = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]) as usize;
        let json = raw.get(8..8 + len).ok_or("Bloc de synchronisation tronqué")?;
        let header: Header = serde_json::from_slice(json).map_err(|e| format!("En-tête illisible : {e}"))?;
        // Un bloc écrit par un launcher plus récent peut décrire ce qu'on ne
        // sait pas appliquer : mieux vaut refuser que mal l'appliquer.
        if header.version > VERSION {
            return Err("Cette instance a été synchronisée par une version plus récente du launcher : mets-le à jour".into());
        }
        let mut offset = 8 + len;
        let mut files = BTreeMap::new();
        for (path, size) in header.files {
            if !safe_path(&path) {
                return Err(format!("Chemin refusé dans le bloc : {path}"));
            }
            let end = offset + size as usize;
            let data = raw.get(offset..end).ok_or("Bloc de synchronisation tronqué")?;
            files.insert(path, data.to_vec());
            offset = end;
        }
        let mut refs = BTreeMap::new();
        for r in header.refs {
            if !plain_name(&r.file) || !crate::sync::config::CONTENT_DIRS.contains(&r.folder.as_str()) {
                return Err(format!("Référence refusée dans le bloc : {}", r.file));
            }
            refs.insert(r.key(), r);
        }
        Ok(SyncDoc { files, refs })
    }
}

/// Un nom de fichier seul, sans dossier.
pub fn plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':', '\0'])
}

/// Chemin relatif sans « .. », sans lecteur, sans « \ » : un bloc vient du
/// serveur, il ne doit jamais faire écrire hors de l'instance.
pub fn safe_path(path: &str) -> bool {
    let body = path.strip_prefix('@').unwrap_or(path);
    !body.is_empty()
        && path.len() <= 512
        && !body.starts_with('/')
        && !body.contains(['\\', ':', '\0'])
        && body.split('/').all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SyncDoc {
        let mut doc = SyncDoc::default();
        doc.files.insert("options.txt".into(), b"fov:0.5\nrenderDistance:12\n".to_vec());
        doc.files.insert("config/sodium.json".into(), b"{}".to_vec());
        let r = ContentRef {
            folder: "mods".into(),
            file: "sodium.jar".into(),
            size: 1000,
            sha1: "a".repeat(40),
            origin: Origin::Modrinth { project_id: "AANobbMI".into(), version_id: "v1".into(), url: "https://cdn.modrinth.com/x.jar".into() },
        };
        doc.refs.insert(r.key(), r);
        let u = ContentRef { folder: "mods".into(), file: "perso.jar".into(), size: 10, sha1: "b".repeat(40), origin: Origin::Unknown };
        doc.refs.insert(u.key(), u);
        doc
    }

    #[test]
    fn a_block_survives_a_round_trip() {
        let doc = sample();
        let bytes = doc.encode().unwrap();
        assert_eq!(&bytes[..4], &[0x28, 0xB5, 0x2F, 0xFD], "le serveur n'accepte qu'une trame zstd");
        assert_eq!(SyncDoc::decode(&bytes).unwrap(), doc);
        assert_eq!(doc.manual(), 1);
        assert_eq!(doc.items(), 4);
    }

    #[test]
    fn a_hostile_block_cannot_write_outside_the_instance() {
        for bad in ["../x", "config/../../x", "/etc/passwd", "C:/x", "a\\b", "@../x", ""] {
            assert!(!safe_path(bad), "{bad}");
        }
        for ok in ["options.txt", "config/a b/c.json", "@client.properties"] {
            assert!(safe_path(ok), "{ok}");
        }
        assert!(!plain_name("../a.jar") && !plain_name("a/b.jar") && plain_name("sodium.jar"));
    }

    #[test]
    fn a_curseforge_file_without_url_is_manual() {
        assert!(!Origin::Curseforge { mod_id: 1, file_id: 2, url: None }.automatic());
        assert!(Origin::Curseforge { mod_id: 1, file_id: 2, url: Some("u".into()) }.automatic());
        assert!(!Origin::Unknown.automatic());
    }
}
