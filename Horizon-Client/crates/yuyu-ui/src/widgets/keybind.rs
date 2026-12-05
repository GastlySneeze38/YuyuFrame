//! Le choix d'un raccourci (`UiKeybindButton`) : un clic le met à l'écoute, la touche (ou le bouton
//! de souris) suivante devient le raccourci. Échap annule, Retour arrière ou Suppr l'effacent. On
//! garde le **nom** de vanilla (`key.keyboard.f`, `key.mouse.4`), le même sur toutes les versions.
//!
//! Pendant l'écoute, l'hôte laisse toutes les touches à l'écran (`UiState::listening`) : Échap ne
//! doit pas fermer l'écran, ni la touche du menu le rouvrir.

use yuyu_graphics::{Face, Rect};

use super::button::{paint, Variant};
use super::label::{self, Align};
use super::surface::focus_ring;
use super::fade;
use crate::anim::breathe;
use crate::context::{Id, Response, Ui};
use crate::input::{key_label, Key};
use crate::theme::{radius, text};

/// À l'écoute d'une touche.
#[derive(Default)]
pub struct Listening(pub bool);

/// Le nom d'un raccourci effacé.
pub const NONE: &str = "key.keyboard.unknown";

/// Le bouton dans `rect` ; `changed` dit si le raccourci a changé.
pub fn keybind(ui: &mut Ui<'_>, id: Id, rect: Rect, value: &mut String) -> Response {
    let theme = ui.theme;
    let p = theme.palette;
    ui.focusable(id);
    let mut r = ui.interact(id, rect);
    let listening = ui.memory::<Listening>(id).0;
    if listening {
        // Le clic qui a lancé l'écoute est déjà passé : la première touche ou le premier bouton
        // qui arrive est le raccourci.
        let raw = std::mem::take(&mut ui.input.raw);
        if let Some(name) = raw.into_iter().next() {
            match name.as_str() {
                "key.keyboard.escape" => {}
                "key.keyboard.backspace" | "key.keyboard.delete" => *value = NONE.to_string(),
                _ => *value = name,
            }
            ui.memory::<Listening>(id).0 = false;
            r.changed = true;
            ui.input.keys.clear();
            ui.input.consume_click();
        }
    } else if r.clicked || (r.focused && ui.input.take_key(Key::Enter)) {
        ui.memory::<Listening>(id).0 = true;
        ui.input.raw.clear();
    }
    let listening = ui.memory::<Listening>(id).0;
    let glow = if listening { 0.5 + 0.5 * breathe(ui.time(), 1.2, 0.0) } else { r.hover };
    paint(ui, rect, Variant::Secondary, glow, r.press, true);
    let (shown, color) = if listening { ("Appuie sur une touche…".to_string(), p.accent_light()) } else { (key_label(value), p.text_primary) };
    let color = if listening { fade(color, 0.7 + 0.3 * glow) } else { color };
    label::line(ui, rect, &shown, theme.text(text::LABEL, Face::Body), color, Align::Center);
    if r.focused {
        focus_ring(ui, rect, theme.px(radius::SM));
    }
    r
}
