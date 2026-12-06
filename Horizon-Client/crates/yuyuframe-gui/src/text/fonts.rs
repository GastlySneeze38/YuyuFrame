//! Les polices : les nôtres, embarquées (`fonts/`, licence OFL), partagées par tout le processus ;
//! celles de secours du système sont ajoutées par `fallback.rs`. L'hôte peut donner les siennes
//! pour chaque rôle ([`super::set_font`]) ou une police en image pour le texte courant
//! ([`super::set_bitmap_font`]) : c'est le « choix de la police » de l'interface.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use cosmic_text::{FontSystem, SwashCache, Weight};

use super::{BitmapFont, Face};

pub(super) struct Fonts {
    pub system: FontSystem,
    // Le rendu des lettres ne sert qu'au moteur GPU, compilé seulement avec un wgpu.
    #[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
    pub swash: SwashCache,
    /// Le nom de famille et le poids de chaque [`Face`], lus dans les polices elles-mêmes, dans
    /// l'ordre de l'énumération (`faces[face as usize]`).
    pub faces: [(String, Weight); 3],
    /// Ceux des polices embarquées, pour y revenir.
    defaults: [(String, Weight); 3],
    /// La police en image du texte courant ([`Face::Body`] et [`Face::Strong`]), s'il y en a une.
    pub bitmap: Option<Arc<BitmapFont>>,
}

static FONTS: LazyLock<Mutex<Fonts>> = LazyLock::new(|| Mutex::new(Fonts::load()));

/// Change à chaque changement de police : les mises en forme gardées sont à refaire. À part du
/// verrou : les caches le lisent à chaque texte.
pub(super) static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Une police a changé : les mises en forme gardées sont à refaire.
pub(super) fn changed() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

const GEIST_REGULAR: &[u8] = include_bytes!("../../fonts/Geist-Regular.ttf");
const GEIST_SEMIBOLD: &[u8] = include_bytes!("../../fonts/Geist-SemiBold.ttf");
const UNBOUNDED_EXTRABOLD: &[u8] = include_bytes!("../../fonts/Unbounded-ExtraBold.ttf");

/// Pourquoi une police n'a pas pu être prise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontError {
    /// Les octets ne sont pas une police TrueType ou OpenType.
    NotAFont,
}

impl std::fmt::Display for FontError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ce fichier n'est pas une police TrueType ou OpenType")
    }
}

impl std::error::Error for FontError {}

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
        Self { system, swash: SwashCache::new(), defaults: faces.clone(), faces, bitmap: None }
    }

    /// Prend `data` (un fichier TTF ou OTF) pour le rôle `face`.
    pub fn set(&mut self, face: Face, data: Vec<u8>) -> Result<(), FontError> {
        let db = self.system.db_mut();
        let ids = db.load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(data)));
        let info = ids.first().and_then(|id| db.face(*id)).ok_or(FontError::NotAFont)?;
        let family = info.families.first().map(|(name, _)| name.clone()).ok_or(FontError::NotAFont)?;
        self.faces[face as usize] = (family, info.weight);
        if face == Face::Body {
            let body = self.faces[0].0.clone();
            self.system.db_mut().set_sans_serif_family(body);
        }
        Ok(())
    }

    /// Revient aux polices embarquées (la police en image reste).
    pub fn reset(&mut self) {
        self.faces = self.defaults.clone();
        let body = self.faces[0].0.clone();
        self.system.db_mut().set_sans_serif_family(body);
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
        assert!(fonts.system.db().faces().count() >= 3, "les nôtres, plus les polices de secours si un test en a demandé");
        assert!(fonts.defaults[0].0.contains("Geist"), "{:?}", fonts.defaults);
        assert!(fonts.defaults[2].0.contains("Unbounded"), "{:?}", fonts.defaults);
    }

    #[test]
    fn une_police_de_l_hote_prend_un_role_et_s_en_va() {
        // Sur une base à part : la base partagée sert aux autres tests en même temps.
        let mut fonts = Fonts::load();
        assert_eq!(fonts.set(Face::Body, b"pas une police".to_vec()), Err(FontError::NotAFont));
        // Unbounded pour le texte courant.
        fonts.set(Face::Body, UNBOUNDED_EXTRABOLD.to_vec()).unwrap();
        assert!(fonts.faces[0].0.contains("Unbounded"), "{:?}", fonts.faces);
        assert_eq!(fonts.faces[0].1, Weight::EXTRA_BOLD);
        fonts.reset();
        assert_eq!(fonts.faces, fonts.defaults);
    }
}
