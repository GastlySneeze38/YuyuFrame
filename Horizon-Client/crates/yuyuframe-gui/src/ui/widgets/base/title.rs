//! Les grands titres (`DisplayTitle` du client Java) : la police des titres ([`Face::Display`]), et
//! pour le titre d'une page son contour **doublé** derrière lui, décalé vers le haut à droite d'un
//! vingtième de lettre (le `.display.doubled` du site). À l'entrée, le contour suit le texte de
//! peu, arrive d'un peu plus loin et se pose ([`replay`] la rejoue au changement de page).

use std::sync::Arc;

use crate::scene::{Path, PathStyle};
use crate::ui::context::{Id, Ui};
use crate::{Color, Face, TextStyle};

/// Le décalage du contour posé, et celui d'où il arrive, en part de la taille.
const OFFSET_EM: f32 = 0.055;
const ENTER_OFFSET_EM: f32 = 0.2;
/// Le contour arrive après le texte, et se pose en ce temps.
const ENTER_DELAY_S: f32 = 0.12;
const ENTER_S: f32 = 0.6;

/// Ce que le titre garde : son contour (à refaire si le texte ou la taille changent) et l'heure de
/// son entrée.
#[derive(Default)]
struct TitleMemory {
    key: (String, u32),
    outline: Option<Arc<Path>>,
    entered: Option<f32>,
}

/// Un grand titre, coin haut-gauche en `at`, de taille `size` ; `doubled` : avec son contour (le
/// titre d'une page ; pas celui d'une section). Couleur du texte du thème. Rend sa taille.
pub fn display_title(ui: &mut Ui<'_>, id: Id, at: [f32; 2], text: &str, size: f32, doubled: bool) -> [f32; 2] {
    let color = ui.theme.palette.text_primary;
    display_title_colored(ui, id, at, text, size, doubled, color)
}

/// [`display_title`] dans la couleur `color` (claire sur un fond sombre, l'encre sur un fond clair :
/// voir la clarté du fond, `GpuRenderer::backdrop_tone`).
pub fn display_title_colored(ui: &mut Ui<'_>, id: Id, at: [f32; 2], text: &str, size: f32, doubled: bool, color: Color) -> [f32; 2] {
    let laid = ui.text(text, &TextStyle::new(size, Face::Display).line_height(1.1), None);
    if doubled {
        let now = ui.time();
        let memory = ui.memory::<TitleMemory>(id);
        let key = (text.to_string(), size.to_bits());
        if memory.key != key || memory.outline.is_none() {
            memory.key = key;
            memory.outline = Some(Arc::new(crate::text::outline(&laid)));
        }
        let entered = *memory.entered.get_or_insert(now);
        let outline = memory.outline.clone().expect("posé juste au-dessus");
        let p = (((now - entered) - ENTER_DELAY_S) / ENTER_S).clamp(0.0, 1.0);
        // Se pose sans rebond (sortie cubique).
        let p = 1.0 - (1.0 - p).powi(3);
        if p > 0.0 {
            let off = size * (OFFSET_EM + (ENTER_OFFSET_EM - OFFSET_EM) * (1.0 - p));
            let width = (size * 0.028).max(ui.theme.hairline() * 1.5);
            ui.scene.push_path([at[0] + off, at[1] - off], &outline, PathStyle::stroke(width).round(), color.with_alpha(color.a * p));
        }
    }
    ui.scene.push_text(at, &laid, color);
    laid.size
}

/// Rejoue l'entrée du titre `id` (au changement de page).
pub fn replay(ui: &mut Ui<'_>, id: Id) {
    ui.memory::<TitleMemory>(id).entered = None;
}
