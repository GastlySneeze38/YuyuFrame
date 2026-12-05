//! Les polices de secours : celles du système qui ont ce que les nôtres n'ont pas (chinois,
//! japonais, coréen, symboles, émojis en couleur). Un pseudo ou un message de joueur peut en
//! contenir ; sans elles, ses lettres seraient des carrés vides.
//!
//! Chargées **une seule fois**, la première fois qu'une lettre manque, et seulement une courte
//! liste de fichiers connus par système (charger toutes les polices du système lirait des centaines
//! de mégaoctets). Un fichier absent est sauté. `cosmic-text` les essaie ensuite d'elle-même pour
//! chaque lettre que nos polices n'ont pas.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use cosmic_text::FontSystem;

static LOADED: AtomicBool = AtomicBool::new(false);

/// Les fichiers essayés, dans l'ordre.
fn candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if cfg!(target_os = "windows") {
        let dir = std::env::var_os("WINDIR").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("Fonts");
        for f in ["seguiemj.ttf", "seguisym.ttf", "msyh.ttc", "YuGothM.ttc", "malgun.ttf", "Nirmala.ttc", "LeelawUI.ttf", "segoeui.ttf"] {
            out.push(dir.join(f));
        }
    } else if cfg!(target_os = "android") {
        for f in ["NotoColorEmoji.ttf", "NotoSansCJK-Regular.ttc", "NotoSansSymbols-Regular-Subsetted.ttf", "NotoSansThai-Regular.ttf", "NotoNaskhArabic-Regular.ttf"] {
            out.push(PathBuf::from("/system/fonts").join(f));
        }
    } else if cfg!(any(target_os = "macos", target_os = "ios")) {
        for f in ["/System/Library/Fonts/Apple Color Emoji.ttc", "/System/Library/Fonts/PingFang.ttc", "/System/Library/Fonts/Hiragino Sans GB.ttc", "/System/Library/Fonts/AppleSDGothicNeo.ttc"] {
            out.push(PathBuf::from(f));
        }
    } else {
        for f in [
            "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
            "/usr/share/fonts/noto/NotoColorEmoji.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ] {
            out.push(PathBuf::from(f));
        }
    }
    out
}

/// Charge les polices de secours si ce n'est pas déjà fait. Vrai si de nouvelles polices viennent
/// d'arriver (la mise en forme vaut alors d'être refaite).
pub(super) fn load(system: &mut FontSystem) -> bool {
    if LOADED.swap(true, Ordering::Relaxed) {
        return false;
    }
    let before = system.db().len();
    let db = system.db_mut();
    for path in candidates() {
        if path.is_file() {
            // Une police illisible est seulement ignorée par fontdb.
            let _ = db.load_font_file(&path);
        }
    }
    system.db().len() > before
}

#[cfg(test)]
mod tests {
    use crate::text::{layout, Face, TextStyle};

    #[test]
    fn un_pseudo_en_chinois_trouve_ses_lettres_si_le_systeme_les_a() {
        let laid = layout("玩家 名字", &TextStyle::new(14.0, Face::Body), None);
        let has_cjk_font = super::candidates().iter().any(|p| p.is_file() && p.to_string_lossy().to_lowercase().contains("msyh"));
        if has_cjk_font {
            assert!(laid.glyphs.iter().all(|g| g.glyph.glyph_id != 0));
        }
    }
}
