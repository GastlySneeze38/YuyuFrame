//! Le choix d'un raccourci (`UiKeybindButton`) : un clic le met à l'écoute, la touche (ou le bouton
//! de souris) suivante devient le raccourci. Échap annule, Retour arrière ou Suppr l'effacent. On
//! garde le **nom** de vanilla (`key.keyboard.f`, `key.mouse.4`), le même sur toutes les versions.
//!
//! Pendant l'écoute, le composant prend toutes les touches ([`Ui::capture_keys`]) et l'hôte les
//! lui laisse ([`crate::ui::UiState::capturing_keys`]) : Échap ne doit pas fermer l'écran, ni la
//! touche du menu le rouvrir.

use crate::{Face, Rect};

use crate::ui::anim::breathe;
use crate::ui::context::{Id, Response, Ui};
use crate::ui::input::{key_label, Key};
use crate::ui::theme::{Radius, Text};
use crate::ui::widgets::button::{paint, Variant};
use crate::ui::widgets::fade;
use crate::ui::widgets::label::{self, Align};
use crate::ui::widgets::surface::focus_ring;

/// À l'écoute d'une touche.
#[derive(Default)]
struct Listening(bool);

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
    if listening {
        ui.capture_keys();
    }
    let glow = if listening { 0.5 + 0.5 * breathe(ui.time(), 1.2, 0.0) } else { r.hover };
    paint(ui, rect, Variant::Secondary, glow, r.press, true);
    let (shown, color) = if listening { ("Appuie sur une touche…".to_string(), p.accent_light()) } else { (key_label(value), p.text_primary) };
    let color = if listening { fade(color, 0.7 + 0.3 * glow) } else { color };
    label::line(ui, rect, &shown, theme.text(Text::Label, Face::Body), color, Align::Center);
    if r.focused {
        focus_ring(ui, rect, theme.radius(Radius::Sm));
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::context::{id, UiState};
    use crate::ui::input::{Button, Event, InputQueue};
    use crate::ui::theme::Theme;
    use crate::Scene;

    fn frame(state: &mut UiState, q: &mut InputQueue, value: &mut String) -> Response {
        let theme = Theme::default();
        let mut scene = Scene::new([400.0, 200.0]);
        let mut ui = Ui::begin(&mut scene, &theme, q.frame(None, 1.0 / 60.0), state);
        let r = keybind(&mut ui, id("raccourci"), Rect::new(10.0, 10.0, 120.0, 24.0), value);
        ui.finish();
        r
    }

    fn click(state: &mut UiState, q: &mut InputQueue, value: &mut String) {
        q.push(Event::Pointer([50.0, 20.0]));
        q.push(Event::Press(Button::Primary));
        q.push(Event::Release(Button::Primary));
        frame(state, q, value);
    }

    #[test]
    fn a_l_ecoute_il_prend_toutes_les_touches() {
        let mut state = UiState::default();
        let mut q = InputQueue::default();
        let mut value = String::from("key.keyboard.r");
        frame(&mut state, &mut q, &mut value);
        assert!(!state.capturing_keys());
        click(&mut state, &mut q, &mut value);
        assert!(state.capturing_keys() && state.wants_escape(), "l'hôte doit tout laisser, Échap compris");
        q.push(Event::Key("key.keyboard.f".into()));
        assert!(frame(&mut state, &mut q, &mut value).changed);
        assert_eq!(value, "key.keyboard.f");
        assert!(!state.capturing_keys(), "fini dès la touche reçue");
        click(&mut state, &mut q, &mut value);
        q.push(Event::Key("key.keyboard.escape".into()));
        frame(&mut state, &mut q, &mut value);
        assert_eq!(value, "key.keyboard.f", "Échap annule sans rien changer");
        assert!(!state.capturing_keys());
    }
}
