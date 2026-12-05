//! Les polices : les nôtres, embarquées (`fonts/`, licence OFL), partagées par tout le processus.

use std::sync::{LazyLock, Mutex, MutexGuard};

use cosmic_text::{FontSystem, SwashCache, Weight};

use super::Face;

pub(super) struct Fonts {
    pub system: FontSystem,
    // Le rendu des lettres ne sert qu'au moteur GPU, compilé seulement avec un wgpu.
    #[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
    pub swash: SwashCache,
    /// Le nom de famille et le poids de chaque [`Face`], lus dans les polices elles-mêmes.
    pub faces: [(String, Weight); 3],
}

static FONTS: LazyLock<Mutex<Fonts>> = LazyLock::new(|| Mutex::new(Fonts::load()));

const GEIST_REGULAR: &[u8] = include_bytes!("../../fonts/Geist-Regular.ttf");
const GEIST_SEMIBOLD: &[u8] = include_bytes!("../../fonts/Geist-SemiBold.ttf");
const UNBOUNDED_EXTRABOLD: &[u8] = include_bytes!("../../fonts/Unbounded-ExtraBold.ttf");

impl Fonts {
    fn load() -> Self {
        // Une base vide : aucune police du système.
        let mut system = FontSystem::new_with_locale_and_db("fr-FR".into(), Default::default());
        let db = system.db_mut();
        for data in [GEIST_REGULAR, GEIST_SEMIBOLD, UNBOUNDED_EXTRABOLD] {
            db.load_font_data(data.to_vec());
        }
        // Le nom de famille et le poids tels que les polices les déclarent : c'est par eux que
        // `cosmic-text` les choisit.
        let find = |post_script: &str, family: &str, weight: Weight| -> (String, Weight) {
            db.faces()
                .find(|f| f.post_script_name == post_script)
                .map(|f| (f.families.first().map(|(name, _)| name.clone()).unwrap_or_else(|| family.to_string()), f.weight))
                .unwrap_or_else(|| (family.to_string(), weight))
        };
        let faces = [
            find("Geist-Regular", "Geist", Weight::NORMAL),
            find("Geist-SemiBold", "Geist", Weight::SEMIBOLD),
            find("Unbounded-ExtraBold", "Unbounded", Weight::EXTRA_BOLD),
        ];
        db.set_sans_serif_family(faces[0].0.clone());
        Self { system, swash: SwashCache::new(), faces }
    }

    /// La famille et le poids d'une [`Face`].
    pub fn face(&self, face: Face) -> &(String, Weight) {
        &self.faces[match face {
            Face::Body => 0,
            Face::Strong => 1,
            Face::Display => 2,
        }]
    }
}

/// Les polices, derrière leur verrou : la mise en forme et le rendu se font sur le fil de rendu du
/// jeu, jamais en même temps.
pub(super) fn fonts() -> MutexGuard<'static, Fonts> {
    FONTS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_polices_embarquees_sont_trouvees() {
        let fonts = fonts();
        assert_eq!(fonts.system.db().faces().count(), 3);
        assert!(fonts.faces[0].0.contains("Geist"), "{:?}", fonts.faces);
        assert!(fonts.faces[2].0.contains("Unbounded"), "{:?}", fonts.faces);
    }
}
