//! Fusion de trois versions d'une instance : la dernière synchronisée sur cet
//! appareil (la base), celle du disque, celle du serveur.
//!
//! Le jeu réécrit `options.txt` à chaque fermeture : comparer des fichiers
//! entiers donnerait un conflit presque à chaque partie, et un réglage changé
//! depuis le téléphone serait écrasé par le PC. On compare donc **réglage par
//! réglage** dans les fichiers d'options, fichier par fichier ailleurs, et
//! mod par mod pour le contenu : ce qui n'a bougé que d'un côté prend la valeur
//! de ce côté ; ce qui a bougé des deux côtés prend la valeur du côté préféré
//! (`Prefer`), c'est-à-dire de l'appareil qui envoie, ou du serveur quand on
//! récupère.
//!
//! Sans base (premier passage sur cet appareil), rien n'est supprimé : on
//! réunit les deux côtés, le côté préféré l'emportant là où ils diffèrent.

use std::collections::{BTreeMap, BTreeSet};

use crate::sync::config::CLIENT_OPTIONS;
use crate::sync::doc::{ContentRef, SyncDoc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prefer {
    Local,
    Remote,
}

/// Le choix à trois : `eq` dit si deux valeurs sont « la même ».
fn pick<'a, T: ?Sized>(base: Option<&T>, local: Option<&'a T>, remote: Option<&'a T>, prefer: Prefer, eq: impl Fn(&T, &T) -> bool) -> Option<&'a T> {
    let same = |a: Option<&T>, b: Option<&T>| match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => eq(a, b),
        _ => false,
    };
    if same(local, remote) {
        local
    } else if same(local, base) {
        remote
    } else if same(remote, base) {
        local
    } else {
        match prefer {
            Prefer::Local => local,
            Prefer::Remote => remote,
        }
    }
}

/// Séparateur des fichiers d'options : `clé:valeur` pour ceux du jeu et
/// d'Horizon, `clé=valeur` pour les `.properties` et les réglages de shaders.
pub fn kv_separator(path: &str) -> Option<u8> {
    let name = path.rsplit('/').next().unwrap_or(path);
    // `profile/` : le bloc du compte (`sync::profile`), un réglage, un compte
    // ou un skin par ligne.
    if path == CLIENT_OPTIONS || path.starts_with("shaderpacks/") || path.starts_with("profile/") {
        return Some(b'=');
    }
    if name.starts_with("options") && name.ends_with(".txt") || name.starts_with("horizon-") && name.ends_with(".txt") {
        return Some(b':');
    }
    None
}

/// Une ligne d'un fichier d'options : un réglage, ou une ligne à garder telle
/// quelle (vide, commentaire).
enum Line<'a> {
    Kv(&'a [u8], &'a [u8]),
    Raw(&'a [u8]),
}

fn lines(data: &[u8], sep: u8) -> Vec<Line<'_>> {
    data.split(|&b| b == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
        .map(|l| match l.iter().position(|&b| b == sep) {
            Some(i) if i > 0 && !matches!(l[0], b'#' | b'!') => Line::Kv(&l[..i], &l[i + 1..]),
            _ => Line::Raw(l),
        })
        .collect()
}

/// Les réglages d'un fichier d'options, par clé.
/// Ce qui distingue `after` de `before` : réglages changés (une ligne d'un
/// fichier clé/valeur compte pour un), fichiers changés (les autres), et
/// mods, packs et shaders ajoutés ou retirés. Sert à dire à l'interface
/// qu'un autre appareil vient de changer quelque chose (`sync_applied`).
pub fn count_changes(before: &SyncDoc, after: &SyncDoc) -> (usize, usize, usize) {
    let (mut settings, mut files) = (0, 0);
    let paths: BTreeSet<&String> = before.files.keys().chain(after.files.keys()).collect();
    for path in paths {
        let (b, a) = (before.files.get(path), after.files.get(path));
        if b == a {
            continue;
        }
        match kv_separator(path) {
            Some(sep) => {
                let (bm, am) = (kv_map(b.map(Vec::as_slice).unwrap_or_default(), sep), kv_map(a.map(Vec::as_slice).unwrap_or_default(), sep));
                let keys: BTreeSet<&Vec<u8>> = bm.keys().chain(am.keys()).collect();
                settings += keys.into_iter().filter(|k| bm.get(*k) != am.get(*k)).count();
            }
            None => files += 1,
        }
    }
    let refs = before.refs.keys().filter(|k| !after.refs.contains_key(*k)).count()
        + after.refs.keys().filter(|k| !before.refs.contains_key(*k)).count();
    (settings, files, refs)
}

pub fn kv_map(data: &[u8], sep: u8) -> BTreeMap<Vec<u8>, Vec<u8>> {
    lines(data, sep)
        .into_iter()
        .filter_map(|l| match l {
            Line::Kv(k, v) => Some((k.to_vec(), v.to_vec())),
            Line::Raw(_) => None,
        })
        .collect()
}

/// Réécrit `order` (le fichier dont on garde la disposition) avec les
/// valeurs de `values` : réglages retirés supprimés, nouveaux ajoutés à la
/// fin dans l'ordre de `extra`.
pub fn kv_rewrite(order: &[u8], extra: &[u8], sep: u8, values: &BTreeMap<Vec<u8>, Vec<u8>>) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(order.len() + 64);
    let mut written: BTreeSet<&[u8]> = BTreeSet::new();
    let push = |out: &mut Vec<u8>, line: &[u8]| {
        out.extend_from_slice(line);
        out.push(b'\n');
    };
    let ordered = lines(order, sep);
    let trailing_empty = matches!(ordered.last(), Some(Line::Raw(l)) if l.is_empty());
    let body = if trailing_empty { &ordered[..ordered.len() - 1] } else { &ordered[..] };
    for line in body {
        match line {
            Line::Kv(k, _) => {
                if let Some(v) = values.get(*k) {
                    let mut l = k.to_vec();
                    l.push(sep);
                    l.extend_from_slice(v);
                    push(&mut out, &l);
                    written.insert(k);
                }
            }
            Line::Raw(l) => push(&mut out, l),
        }
    }
    let extra_lines = lines(extra, sep);
    let extra_keys = extra_lines.iter().filter_map(|l| match l {
        Line::Kv(k, _) => Some(*k),
        Line::Raw(_) => None,
    });
    let remaining = extra_keys.chain(values.keys().map(Vec::as_slice)).collect::<Vec<_>>();
    for k in remaining {
        if written.contains(k) {
            continue;
        }
        if let Some(v) = values.get(k) {
            let mut l = k.to_vec();
            l.push(sep);
            l.extend_from_slice(v);
            push(&mut out, &l);
            written.insert(k);
        }
    }
    out
}

fn merge_kv(base: Option<&[u8]>, local: &[u8], remote: &[u8], sep: u8, prefer: Prefer) -> Vec<u8> {
    let b = base.map(|d| kv_map(d, sep)).unwrap_or_default();
    let l = kv_map(local, sep);
    let r = kv_map(remote, sep);
    let keys: BTreeSet<&Vec<u8>> = l.keys().chain(r.keys()).chain(b.keys()).collect();
    let mut values = BTreeMap::new();
    for k in keys {
        let chosen = pick(b.get(k).map(Vec::as_slice), l.get(k).map(Vec::as_slice), r.get(k).map(Vec::as_slice), prefer, |a, b| a == b);
        if let Some(v) = chosen {
            values.insert(k.clone(), v.to_vec());
        }
    }
    let (order, extra) = match prefer {
        Prefer::Local => (local, remote),
        Prefer::Remote => (remote, local),
    };
    kv_rewrite(order, extra, sep, &values)
}

fn same_ref(a: &ContentRef, b: &ContentRef) -> bool {
    a.sha1 == b.sha1 && a.size == b.size
}

/// La fusion des trois versions.
pub fn merge(base: Option<&SyncDoc>, local: &SyncDoc, remote: &SyncDoc, prefer: Prefer) -> SyncDoc {
    let mut out = SyncDoc::default();

    let paths: BTreeSet<&String> = local.files.keys().chain(remote.files.keys()).chain(base.into_iter().flat_map(|b| b.files.keys())).collect();
    for path in paths {
        let b = base.and_then(|d| d.files.get(path)).map(Vec::as_slice);
        let l = local.files.get(path).map(Vec::as_slice);
        let r = remote.files.get(path).map(Vec::as_slice);
        let merged = match (kv_separator(path), l, r) {
            (Some(sep), Some(l), Some(r)) if l != r => Some(merge_kv(b, l, r, sep, prefer)),
            _ => pick(b, l, r, prefer, |a, b| a == b).map(<[u8]>::to_vec),
        };
        if let Some(data) = merged {
            out.files.insert(path.clone(), data);
        }
    }

    let keys: BTreeSet<&String> = local.refs.keys().chain(remote.refs.keys()).chain(base.into_iter().flat_map(|b| b.refs.keys())).collect();
    for key in keys {
        let chosen = pick(base.and_then(|d| d.refs.get(key)), local.refs.get(key), remote.refs.get(key), prefer, same_ref);
        if let Some(r) = chosen {
            // Le même fichier des deux côtés : on garde la référence la plus
            // utile (l'autre appareil a pu le reconnaître quand celui-ci non).
            let best = match (local.refs.get(key), remote.refs.get(key)) {
                (Some(l), Some(rr)) if same_ref(l, rr) && !l.origin.automatic() && rr.origin.automatic() => rr,
                _ => r,
            };
            out.refs.insert(key.clone(), best.clone());
        }
    }
    drop_duplicates(&mut out, local, remote, prefer);
    out
}

/// Ce qui désigne « le même mod » quel que soit le nom du fichier : le projet
/// d'où il vient, ou son empreinte.
fn identities(r: &ContentRef) -> Vec<String> {
    use crate::sync::doc::Origin;
    let mut out = Vec::new();
    match &r.origin {
        Origin::Modrinth { project_id, .. } => out.push(format!("{}|mr:{project_id}", r.folder)),
        Origin::Curseforge { mod_id, .. } => out.push(format!("{}|cf:{mod_id}", r.folder)),
        Origin::Horizon { project_id, .. } => out.push(format!("{}|hz:{project_id}", r.folder)),
        Origin::Unknown => {}
    }
    if !r.sha1.is_empty() {
        out.push(format!("{}|sha1:{}", r.folder, r.sha1));
    }
    out
}

/// Les références étant rangées par nom de fichier, un même mod arrivé sous
/// deux noms était gardé deux fois : une autre version d'un côté (mise à jour
/// sur un seul appareil, surtout au premier passage, sans base), le même
/// fichier nommé autrement, ou `x.jar` d'un côté et `x.jar.disabled` de
/// l'autre. Le jeu se retrouvait avec deux copies du mod.
///
/// Quand deux références désignent le même mod et viennent chacune d'un seul
/// côté, on n'en garde qu'une : celle du côté préféré, comme pour tout
/// conflit. Un doublon déjà présent des deux côtés n'est pas touché : on ne
/// saurait pas lequel garder, et ce n'est pas la fusion qui l'a créé.
fn drop_duplicates(out: &mut SyncDoc, local: &SyncDoc, remote: &SyncDoc, prefer: Prefer) {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (key, r) in &out.refs {
        for id in identities(r) {
            groups.entry(id).or_default().push(key.clone());
        }
    }
    let (preferred, other) = match prefer {
        Prefer::Local => (local, remote),
        Prefer::Remote => (remote, local),
    };
    for keys in groups.into_values() {
        let keys: Vec<String> = keys.into_iter().filter(|k| out.refs.contains_key(k)).collect();
        if keys.len() < 2 {
            continue;
        }
        let one_sided = |k: &String| local.refs.contains_key(k) != remote.refs.contains_key(k);
        let from_preferred: Vec<&String> = keys.iter().filter(|k| one_sided(k) && preferred.refs.contains_key(*k)).collect();
        let from_other: Vec<&String> = keys.iter().filter(|k| one_sided(k) && other.refs.contains_key(*k)).collect();
        if from_preferred.is_empty() || from_other.is_empty() {
            continue;
        }
        for k in from_other {
            out.refs.remove(k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::doc::Origin;

    fn doc(options: &str) -> SyncDoc {
        let mut d = SyncDoc::default();
        d.files.insert("options.txt".into(), options.as_bytes().to_vec());
        d
    }

    fn options(d: &SyncDoc) -> String {
        String::from_utf8(d.files["options.txt"].clone()).unwrap()
    }

    #[test]
    fn a_setting_changed_on_the_phone_survives_the_pc_rewriting_the_file() {
        // Le PC a joué (le jeu a réécrit le fichier, changé le son), le
        // téléphone a changé le champ de vision : les deux restent.
        let base = doc("fov:0.0\nsoundCategory_master:1.0\nrenderDistance:12\n");
        let pc = doc("fov:0.0\nsoundCategory_master:0.5\nrenderDistance:12\n");
        let phone = doc("fov:0.8\nsoundCategory_master:1.0\nrenderDistance:12\n");
        let merged = merge(Some(&base), &pc, &phone, Prefer::Local);
        assert_eq!(options(&merged), "fov:0.8\nsoundCategory_master:0.5\nrenderDistance:12\n");
    }

    #[test]
    fn the_preferred_side_wins_a_real_conflict() {
        let base = doc("fov:0.0\n");
        let pc = doc("fov:0.3\n");
        let phone = doc("fov:0.8\n");
        assert_eq!(options(&merge(Some(&base), &pc, &phone, Prefer::Local)), "fov:0.3\n");
        assert_eq!(options(&merge(Some(&base), &pc, &phone, Prefer::Remote)), "fov:0.8\n");
    }

    #[test]
    fn without_a_base_nothing_is_deleted() {
        let pc = doc("fov:0.3\nkey_key.jump:key.keyboard.space\n");
        let phone = doc("fov:0.8\ngamma:1.0\n");
        let merged = options(&merge(None, &pc, &phone, Prefer::Remote));
        assert!(merged.contains("fov:0.8") && merged.contains("gamma:1.0") && merged.contains("key_key.jump:key.keyboard.space"), "{merged}");
    }

    #[test]
    fn a_removed_mod_disappears_and_an_added_one_arrives() {
        let r = |file: &str, sha: char| ContentRef { folder: "mods".into(), file: file.into(), size: 1, sha1: sha.to_string().repeat(40), origin: Origin::Unknown };
        let mut base = SyncDoc::default();
        for x in [r("a.jar", 'a'), r("b.jar", 'b')] {
            base.refs.insert(x.key(), x);
        }
        let mut pc = base.clone();
        pc.refs.remove("mods/a.jar");
        let mut phone = base.clone();
        let c = r("c.jar", 'c');
        phone.refs.insert(c.key(), c);
        let merged = merge(Some(&base), &pc, &phone, Prefer::Local);
        assert_eq!(merged.refs.keys().cloned().collect::<Vec<_>>(), vec!["mods/b.jar".to_string(), "mods/c.jar".to_string()]);
    }

    fn mr(file: &str, project: &str, sha: char) -> ContentRef {
        ContentRef {
            folder: "mods".into(),
            file: file.into(),
            size: 1,
            sha1: sha.to_string().repeat(40),
            origin: Origin::Modrinth { project_id: project.into(), version_id: file.into(), url: String::new() },
        }
    }

    fn with(refs: &[ContentRef]) -> SyncDoc {
        let mut d = SyncDoc::default();
        for r in refs {
            d.refs.insert(r.key(), r.clone());
        }
        d
    }

    #[test]
    fn two_versions_of_a_mod_without_a_base_keep_one() {
        let pc = with(&[mr("sodium-0.5.jar", "AANobbMI", 'a')]);
        let cloud = with(&[mr("sodium-0.6.jar", "AANobbMI", 'b')]);
        let merged = merge(None, &pc, &cloud, Prefer::Remote);
        assert_eq!(merged.refs.keys().cloned().collect::<Vec<_>>(), vec!["mods/sodium-0.6.jar".to_string()]);
        let merged = merge(None, &pc, &cloud, Prefer::Local);
        assert_eq!(merged.refs.keys().cloned().collect::<Vec<_>>(), vec!["mods/sodium-0.5.jar".to_string()]);
    }

    #[test]
    fn a_mod_disabled_on_one_side_is_not_doubled() {
        let mut off = mr("iris.jar.disabled", "YL57xq9U", 'c');
        off.origin = Origin::Unknown;
        let mut on = off.clone();
        on.file = "iris.jar".into();
        let merged = merge(None, &with(&[on]), &with(&[off]), Prefer::Remote);
        assert_eq!(merged.refs.keys().cloned().collect::<Vec<_>>(), vec!["mods/iris.jar.disabled".to_string()]);
    }

    #[test]
    fn a_duplicate_on_both_sides_is_left_alone() {
        let both = with(&[mr("a-1.jar", "p", 'a'), mr("a-2.jar", "p", 'b')]);
        let merged = merge(None, &both, &both, Prefer::Remote);
        assert_eq!(merged.refs.len(), 2);
    }

    #[test]
    fn other_lines_and_order_are_kept() {
        let mut values = BTreeMap::new();
        values.insert(b"b".to_vec(), b"2".to_vec());
        values.insert(b"a".to_vec(), b"1".to_vec());
        values.insert(b"c".to_vec(), b"3".to_vec());
        let out = kv_rewrite(b"# titre\nb=0\na=0\n", b"c=9\n", b'=', &values);
        assert_eq!(String::from_utf8(out).unwrap(), "# titre\nb=2\na=1\nc=3\n");
    }

    #[test]
    fn separators_follow_the_file() {
        assert_eq!(kv_separator("options.txt"), Some(b':'));
        assert_eq!(kv_separator("optionsof.txt"), Some(b':'));
        assert_eq!(kv_separator("horizon-graphics.txt"), Some(b':'));
        assert_eq!(kv_separator(CLIENT_OPTIONS), Some(b'='));
        assert_eq!(kv_separator("shaderpacks/BSL.zip.txt"), Some(b'='));
        assert_eq!(kv_separator("config/sodium.json"), None);
        assert_eq!(kv_separator("servers.dat"), None);
    }
}
