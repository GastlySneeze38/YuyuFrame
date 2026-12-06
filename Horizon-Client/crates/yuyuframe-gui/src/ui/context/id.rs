//! Les identifiants des composants : stables d'une image à l'autre, choisis par l'écran.

/// L'identifiant d'un composant.
pub type Id = u64;

/// La zone du voile d'une modale : elle prend tout ce qui est dessous.
pub const SCRIM: Id = u64::MAX;

/// Un identifiant tiré d'un nom (`id("onglet")`).
pub const fn id(name: &str) -> Id {
    // FNV-1a : constant, et le même sur toutes les machines.
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    hash & !(1 << 63)
}

/// L'identifiant de la n-ième ligne d'une liste, d'un onglet…
pub const fn id_with(base: Id, n: u64) -> Id {
    let mut hash = base ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    hash & !(1 << 63)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_identifiants() {
        assert_eq!(id("a"), id("a"));
        assert_ne!(id("a"), id("b"));
        assert_ne!(id_with(id("a"), 1), id_with(id("a"), 2));
        assert_ne!(id("a"), SCRIM);
    }
}
