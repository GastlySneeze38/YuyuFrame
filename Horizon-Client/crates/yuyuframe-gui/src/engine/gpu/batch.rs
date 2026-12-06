//! Les séries : des instances consécutives d'une même sorte, dessinées par un seul appel instancié.
//!
//! Les instances de chaque sorte sont rangées par numéro d'ordre (`order.rs`), puis les sortes sont
//! parcourues ensemble : on prend la sorte dont le prochain élément vient en premier, et on avance
//! dans cette sorte tant que rien d'une autre sorte ne doit passer avant. Une page entière tient
//! ainsi en quelques appels : tous les fonds, puis tous les textes qui sont dessus, etc.
//!
//! À numéro égal (dans un calque), les sortes passent dans l'ordre de [`Kind::ALL`] : le verre,
//! les quads, les images, puis le texte. La découpe ne coupe plus les séries : chaque instance
//! porte la sienne.

/// Les sortes que le moteur dessine, une par pipeline, dans l'ordre où elles passent à numéro
/// d'ordre égal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Glass,
    Quads,
    Images,
    Glyphs,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Glass, Kind::Quads, Kind::Images, Kind::Glyphs];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Une série : les instances `start..end` d'une sorte, une fois rangées.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Batch {
    pub kind: Kind,
    pub start: u32,
    pub end: u32,
}

/// Range les instances d'une sorte par numéro d'ordre, sans changer l'ordre de celles qui ont le
/// même : `perm` dit quelle instance va à chaque place, `sorted` son numéro.
pub fn sort(orders: &[u32], perm: &mut Vec<u32>, sorted: &mut Vec<u32>) {
    perm.clear();
    perm.extend(0..orders.len() as u32);
    if !orders.is_sorted() {
        perm.sort_by_key(|&i| orders[i as usize]);
    }
    sorted.clear();
    sorted.extend(perm.iter().map(|&i| orders[i as usize]));
}

/// Les séries, à partir des numéros rangés de chaque sorte (indexés par [`Kind::index`]).
pub fn batches(sorted: [&[u32]; 4], out: &mut Vec<Batch>) {
    out.clear();
    let mut at = [0usize; 4];
    let next = |k: usize, at: &[usize; 4]| sorted[k].get(at[k]).map(|&order| (order, k));
    // La sorte dont le prochain élément passe en premier.
    while let Some((_, k)) = (0..4).filter_map(|k| next(k, &at)).min() {
        // Ce qui doit passer avant de reprendre une autre sorte.
        let bound = (0..4).filter(|&j| j != k).filter_map(|j| next(j, &at)).min().unwrap_or((u32::MAX, usize::MAX));
        let start = at[k];
        while let Some(item) = next(k, &at)
            && item < bound
        {
            at[k] += 1;
        }
        out.push(Batch { kind: Kind::ALL[k], start: start as u32, end: at[k] as u32 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(orders: [&[u32]; 4]) -> Vec<(Kind, u32, u32)> {
        let mut out = Vec::new();
        batches(orders, &mut out);
        out.iter().map(|b| (b.kind, b.start, b.end)).collect()
    }

    #[test]
    fn des_cartes_et_leurs_libelles_en_deux_appels() {
        // Trois cartes côte à côte (numéro 1), leurs libellés dessus (numéro 2).
        let quads: &[u32] = &[1, 1, 1];
        let glyphs: &[u32] = &[2, 2, 2, 2, 2, 2];
        assert_eq!(run([&[], quads, &[], glyphs]), [(Kind::Quads, 0, 3), (Kind::Glyphs, 0, 6)]);
    }

    #[test]
    fn une_liste_par_dessus_un_texte() {
        // panneau (1), son texte (2), la liste (3), le texte de la liste (4)
        let quads: &[u32] = &[1, 3];
        let glyphs: &[u32] = &[2, 2, 4];
        assert_eq!(run([&[], quads, &[], glyphs]), [(Kind::Quads, 0, 1), (Kind::Glyphs, 0, 2), (Kind::Quads, 1, 2), (Kind::Glyphs, 2, 3)]);
    }

    #[test]
    fn dans_un_calque_le_texte_passe_au_dessus() {
        // Un calque de numéro 2 : son fond, son icône, son texte ; un autre quad de numéro 2 hors
        // du calque, et un texte de numéro 1 dessous.
        let quads: &[u32] = &[2, 2];
        let images: &[u32] = &[2];
        let glyphs: &[u32] = &[1, 2];
        assert_eq!(
            run([&[], quads, images, glyphs]),
            [(Kind::Glyphs, 0, 1), (Kind::Quads, 0, 2), (Kind::Images, 0, 1), (Kind::Glyphs, 1, 2)]
        );
    }

    #[test]
    fn le_rangement_garde_l_ordre_a_numero_egal() {
        let (mut perm, mut sorted) = (Vec::new(), Vec::new());
        sort(&[3, 1, 2, 1, 3], &mut perm, &mut sorted);
        assert_eq!(perm, [1, 3, 2, 0, 4]);
        assert_eq!(sorted, [1, 1, 2, 3, 3]);
    }
}
