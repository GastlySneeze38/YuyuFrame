//! Les vues qui ne changent pas, gardées d'une image à l'autre (les « vues en cache » de GPUI).
//!
//! Un panneau qui ne bouge pas n'a pas à refaire sa mise en page, la mise en forme de ses textes
//! et ses primitives à chaque image : le client le dessine une fois dans le cache, sous une clé et
//! une version, puis le cache le recopie dans la scène tant que la version et la taille de
//! l'interface ne changent pas. Changer la version (un réglage modifié, un ami en ligne) le refait.
//!
//! Ce qui est gardé est la liste des primitives : la recopier coûte peu (le texte est partagé, pas
//! recopié). Les primitives restent en pixels d'interface, à la place où elles ont été dessinées.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::Scene;

struct Entry {
    version: u64,
    scene: Scene,
    /// Dernière image où la vue a servi.
    used: u64,
}

/// Les vues gardées d'une image à l'autre.
#[derive(Default)]
pub struct SceneCache {
    entries: HashMap<u64, Entry>,
    frame: u64,
    /// Vues refaites et vues recopiées depuis le début (pour le journal ou un compteur).
    pub rebuilt: u64,
    pub reused: u64,
}

impl SceneCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ajoute à `scene` la vue `key` : recopiée si elle a déjà été dessinée à cette `version` pour
    /// cette taille d'interface, sinon dessinée par `build` (dans une scène vide de même taille)
    /// puis gardée.
    pub fn draw(&mut self, scene: &mut Scene, key: impl Hash, version: u64, build: impl FnOnce(&mut Scene)) {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        let key = hasher.finish();
        let frame = self.frame;
        let size = scene.size();
        let entry = self.entries.entry(key).or_insert_with(|| Entry { version: version.wrapping_add(1), scene: Scene::new(size), used: frame });
        if entry.version != version || entry.scene.size() != size {
            entry.scene.reset(size);
            build(&mut entry.scene);
            entry.version = version;
            self.rebuilt += 1;
        } else {
            self.reused += 1;
        }
        entry.used = frame;
        scene.extend(&entry.scene);
    }

    /// Fin d'une image : les vues qui n'ont pas servi pendant cette image sont oubliées (un écran
    /// fermé ne garde rien).
    pub fn end_frame(&mut self) {
        let frame = self.frame;
        self.entries.retain(|_, e| e.used == frame);
        self.frame += 1;
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect;
    use crate::paint::{Color, Fill};
    use crate::scene::Quad;

    #[test]
    fn une_vue_est_refaite_seulement_quand_elle_change() {
        let mut cache = SceneCache::new();
        let mut built = 0;
        for version in [1, 1, 1, 2] {
            let mut scene = Scene::new([100.0, 100.0]);
            cache.draw(&mut scene, "panneau", version, |s| {
                built += 1;
                s.push(Quad::new(Rect::new(0.0, 0.0, 10.0, 10.0), Fill::Solid(Color::argb(0xFFFFFFFF))));
            });
            assert_eq!(scene.len(), 1);
            cache.end_frame();
        }
        assert_eq!(built, 2);
        assert_eq!((cache.rebuilt, cache.reused), (2, 2));
        // Une autre taille d'interface la refait aussi.
        let mut scene = Scene::new([200.0, 100.0]);
        cache.draw(&mut scene, "panneau", 2, |s| s.push(Quad::new(Rect::new(0.0, 0.0, 1.0, 1.0), Fill::Solid(Color::TRANSPARENT))));
        assert_eq!(cache.rebuilt, 3);
    }

    #[test]
    fn une_vue_qui_ne_sert_plus_est_oubliee() {
        let mut cache = SceneCache::new();
        let mut scene = Scene::new([100.0, 100.0]);
        cache.draw(&mut scene, 1u32, 0, |_| {});
        cache.end_frame();
        assert_eq!(cache.len(), 1);
        cache.end_frame();
        assert!(cache.is_empty());
    }
}
