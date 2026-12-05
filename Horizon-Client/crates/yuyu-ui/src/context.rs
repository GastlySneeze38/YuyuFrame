//! Le contexte d'une image d'interface : ce qui est sous le pointeur, ce qui a été cliqué, et ce
//! que chaque composant garde d'une image à l'autre (ses animations, son état).
//!
//! **Ce qui est sous le pointeur** se lit dans les zones de clic de l'image **précédente**
//! (`Scene::push_hit`), celle que le joueur voit : la scène les range dans l'ordre du dessin, donc
//! la plus haute gagne, découpes, calques et modales compris. Un composant n'a qu'à poser sa zone
//! ([`Ui::interact`]) : il est survolé quand il est au-dessus, et seulement alors. C'est le modèle
//! de GPUI (une image de retard, invisible).
//!
//! Le déroulé d'une image :
//!
//! ```text
//! let input = queue.frame(pointeur, dt);
//! let mut ui = Ui::begin(&mut scene, &theme, input, &mut state);
//! … les composants de l'écran …
//! ui.finish();   // modales et bulles par-dessus, zones gardées pour l'image suivante
//! ```

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use yuyu_graphics::{Rect, Scene, TextCache, TextLayout, TextStyle};

use crate::anim::{Follow, Transition, UI_OUT};
use crate::focus::Focus;
use crate::input::{Button, Input, Key};
use crate::overlay::{Overlay, OverlayStack};
use crate::theme::{motion, Theme};

/// L'identifiant d'un composant : stable d'une image à l'autre, choisi par l'écran.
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

/// Une image sans ce composant pendant ce nombre d'images : on oublie son état.
const FORGET_FRAMES: u64 = 120;
/// Le survol tenu avant qu'une bulle d'aide s'ouvre.
pub const TOOLTIP_DELAY_S: f32 = 0.5;

/// Les animations communes à tout ce qui se clique (`UiInteractive`).
struct Anim {
    hover: Follow,
    press: Follow,
    /// L'éclat du clic.
    pulse: Transition,
    pulsing: bool,
    /// L'onde d'un bouton : secondes depuis le clic.
    ripple: Option<f32>,
    /// Une valeur libre qui suit sa cible (interrupteur, indicateur d'onglet…).
    value: Follow,
    seen: u64,
}

impl Anim {
    fn new(frame: u64) -> Self {
        Self {
            hover: Follow::new(0.0, motion::HOVER),
            press: Follow::with_speeds(0.0, motion::PRESS, motion::RELEASE),
            pulse: Transition::with(motion::CLICK_PULSE_S, 0.0, UI_OUT, UI_OUT),
            pulsing: false,
            ripple: None,
            value: Follow::new(f32::NAN, motion::UNFOLD),
            seen: frame,
        }
    }
}

/// Ce qu'un composant apprend de son interaction pendant l'image.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Response {
    pub id: Id,
    pub rect: Rect,
    /// Le pointeur est dessus, et rien d'autre n'est au-dessus.
    pub hovered: bool,
    /// Le bouton principal a été enfoncé dessus et l'est encore (même si le pointeur en sort :
    /// un curseur qu'on tire).
    pub held: bool,
    /// Le bouton principal a été enfoncé dessus pendant cette image.
    pub pressed: bool,
    /// Enfoncé dessus puis relâché dessus : le clic.
    pub clicked: bool,
    pub right_clicked: bool,
    pub double_clicked: bool,
    /// Le survol animé, de 0 à 1.
    pub hover: f32,
    /// L'enfoncement animé, de 0 à 1.
    pub press: f32,
    /// L'éclat du clic en cours (0 à 1), s'il y en a un.
    pub pulse: Option<f32>,
    /// Le composant a le focus au clavier.
    pub focused: bool,
    pub enabled: bool,
    /// La valeur du composant a changé pendant cette image (interrupteur, curseur, champ…).
    pub changed: bool,
    /// Validé par Entrée (un champ de texte).
    pub submitted: bool,
}

/// Ce que l'interface garde d'une image à l'autre. Un par écran.
pub struct UiState {
    /// Les zones de clic de l'image précédente, du bas vers le haut.
    hits: Vec<(Id, Rect)>,
    /// Ceux qui prennent la molette, ceux qui l'arrêtent (une liste déroulée, une modale).
    wheel_ids: HashSet<Id>,
    opaque_ids: HashSet<Id>,
    next_wheel_ids: HashSet<Id>,
    next_opaque_ids: HashSet<Id>,
    hovered: Option<Id>,
    hover_time: f32,
    wheel_target: Option<Id>,
    /// Le composant sur lequel le bouton principal a été enfoncé.
    active: Option<Id>,
    anims: HashMap<Id, Anim>,
    values: HashMap<Id, (Box<dyn Any + Send>, u64)>,
    frame: u64,
    time: f32,
    pub focus: Focus,
    pub overlays: OverlayStack,
    pending: Vec<(Id, Box<dyn Overlay>)>,
    closing: Vec<Id>,
    tooltip: Option<(String, [f32; 2])>,
    /// Le texte sélectionné du champ qui a le focus : ce que Ctrl+C copierait (l'hôte le met dans
    /// le presse-papiers pendant l'événement de la touche, seul moment où le jeu le permet).
    selection: Option<String>,
    pub texts: TextCache,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            hits: Vec::new(),
            wheel_ids: HashSet::new(),
            opaque_ids: HashSet::new(),
            next_wheel_ids: HashSet::new(),
            next_opaque_ids: HashSet::new(),
            hovered: None,
            hover_time: 0.0,
            wheel_target: None,
            active: None,
            anims: HashMap::new(),
            values: HashMap::new(),
            frame: 0,
            time: 0.0,
            focus: Focus::default(),
            overlays: OverlayStack::default(),
            pending: Vec::new(),
            closing: Vec::new(),
            tooltip: None,
            selection: None,
            texts: TextCache::default(),
        }
    }
}

impl UiState {
    /// Ce qui est sous le pointeur (d'après l'image précédente).
    pub fn hovered(&self) -> Option<Id> {
        self.hovered
    }

    /// L'écran veut-il Échap (une modale, une liste ouverte, un champ qui a le focus) ? Sinon,
    /// Échap est à l'hôte (fermer l'écran).
    pub fn wants_escape(&self) -> bool {
        !self.overlays.is_empty() || !self.pending.is_empty() || self.focus.focused().is_some() || self.listening()
    }

    /// Un composant attend une touche (choix d'un raccourci) : l'hôte doit tout lui laisser.
    pub fn listening(&self) -> bool {
        self.values.values().any(|(v, _)| v.downcast_ref::<crate::widgets::keybind::Listening>().is_some_and(|l| l.0))
    }

    /// Ce que Ctrl+C ou Ctrl+X copierait.
    pub fn selection(&self) -> Option<&str> {
        self.selection.as_deref()
    }

    /// Le temps de l'interface, en secondes.
    pub fn time(&self) -> f32 {
        self.time
    }

    /// Oublie le pointeur et ce qui était enfoncé (l'écran s'est fermé).
    pub fn reset_pointer(&mut self) {
        self.hovered = None;
        self.active = None;
        self.hits.clear();
    }

    fn hit_at(&self, at: [f32; 2]) -> Option<Id> {
        self.hits.iter().rev().find(|(_, r)| r.contains(at)).map(|(id, _)| *id)
    }

    fn wheel_at(&self, at: [f32; 2]) -> Option<Id> {
        for (id, r) in self.hits.iter().rev() {
            if !r.contains(at) {
                continue;
            }
            if self.wheel_ids.contains(id) {
                return Some(*id);
            }
            if *id == SCRIM || self.opaque_ids.contains(id) {
                return None;
            }
        }
        None
    }
}

/// Une image d'interface en cours.
pub struct Ui<'a> {
    pub scene: &'a mut Scene,
    pub theme: &'a Theme,
    pub input: Input,
    pub state: &'a mut UiState,
    /// Le clavier et la molette mis de côté pour la pile des modales.
    reserved: Option<Input>,
}

impl<'a> Ui<'a> {
    /// Commence l'image : ce qui est sous le pointeur, le clic, Échap et Tab.
    pub fn begin(scene: &'a mut Scene, theme: &'a Theme, mut input: Input, state: &'a mut UiState) -> Self {
        state.frame += 1;
        state.time += input.dt;
        state.tooltip = None;
        state.selection = None;
        let hovered = input.pointer.and_then(|p| state.hit_at(p));
        if hovered == state.hovered {
            state.hover_time += input.dt;
        } else {
            state.hovered = hovered;
            state.hover_time = 0.0;
        }
        state.wheel_target = input.pointer.and_then(|p| state.wheel_at(p));
        // Échap rend d'abord le focus d'un champ (même dans une modale), avant de fermer quoi que
        // ce soit.
        if state.focus.focused().is_some() && input.take_key(Key::Escape) {
            state.focus.set(None);
        }
        // Puis la pile : Échap ferme le plus haut, un clic à côté ferme ce qui se ferme ainsi (et
        // ne retombe pas dessous).
        state.overlays.input(&mut input);
        if input.was_pressed(Button::Primary) {
            state.active = hovered;
            // Un clic ailleurs que sur ce qui a le focus le lui retire.
            if state.focus.focused().is_some() && state.focus.focused() != hovered {
                state.focus.set(None);
            }
        }
        state.focus.begin_frame();
        let reserved = state.overlays.blocks_input().then(|| input.take_keyboard());
        if reserved.is_none() {
            state.focus.input(&mut input);
        }
        Self { scene, theme, input, state, reserved }
    }

    /// Le temps écoulé depuis l'image précédente.
    pub fn dt(&self) -> f32 {
        self.input.dt
    }

    /// Le temps de l'interface, en secondes (ce qui bouge sans fin : respiration, spinner).
    pub fn time(&self) -> f32 {
        self.state.time
    }

    /// Pose la zone de `id` et dit ce qui lui arrive : survol, appui, clic, animations.
    pub fn interact(&mut self, id: Id, rect: Rect) -> Response {
        self.interact_with(id, rect, true)
    }

    /// [`Ui::interact`], ou un composant inactif (`enabled` faux : dessiné, jamais survolé ni cliqué).
    pub fn interact_with(&mut self, id: Id, rect: Rect, enabled: bool) -> Response {
        self.scene.push_hit(id, rect);
        let frame = self.state.frame;
        let hovered = enabled && self.state.hovered == Some(id);
        let active = enabled && self.state.active == Some(id);
        let held = active && self.input.is_down(Button::Primary);
        let pressed = active && self.input.was_pressed(Button::Primary);
        let clicked = active && hovered && self.input.was_released(Button::Primary);
        let right_clicked = hovered && self.input.was_released(Button::Secondary);
        let double_clicked = hovered && self.input.double_click;
        let focused = self.state.focus.is_focused(id);
        let dt = self.input.dt;
        let anim = self.state.anims.entry(id).or_insert_with(|| Anim::new(frame));
        anim.seen = frame;
        anim.hover.set_target(if hovered { 1.0 } else { 0.0 });
        anim.press.set_target(if hovered && held { 1.0 } else { 0.0 });
        let hover = anim.hover.advance(dt);
        let press = anim.press.advance(dt);
        if clicked {
            anim.pulse.replay();
            anim.ripple = Some(0.0);
        }
        let pulse_value = anim.pulse.advance(dt);
        anim.pulsing = !anim.pulse.is_finished();
        if let Some(r) = &mut anim.ripple {
            *r += dt;
        }
        Response {
            id,
            rect,
            hovered,
            held,
            pressed,
            clicked,
            right_clicked,
            double_clicked,
            hover,
            press,
            pulse: anim.pulsing.then_some(pulse_value),
            focused,
            enabled,
            changed: false,
            submitted: false,
        }
    }

    /// L'onde d'un clic : secondes depuis le clic, tant qu'elle dure `duration`.
    pub fn ripple(&mut self, id: Id, duration: f32) -> Option<f32> {
        let anim = self.state.anims.get_mut(&id)?;
        match anim.ripple {
            Some(t) if t < duration => Some(t / duration),
            Some(_) => {
                anim.ripple = None;
                None
            }
            None => None,
        }
    }

    /// Une valeur animée propre au composant, qui rejoint `target` à la vitesse `speed` (la
    /// première fois, elle y est déjà).
    pub fn animate(&mut self, id: Id, target: f32, speed: f32) -> f32 {
        let frame = self.state.frame;
        let dt = self.input.dt;
        let anim = self.state.anims.entry(id).or_insert_with(|| Anim::new(frame));
        anim.seen = frame;
        if anim.value.get().is_nan() {
            anim.value = Follow::new(target, speed);
        }
        anim.value.set_target(target);
        anim.value.advance(dt)
    }

    /// L'état propre d'un composant (texte d'un champ, liste ouverte…), créé au premier appel.
    pub fn memory<T: Default + Send + 'static>(&mut self, id: Id) -> &mut T {
        let frame = self.state.frame;
        let entry = self.state.values.entry(id).or_insert_with(|| (Box::new(T::default()), frame));
        if !entry.0.is::<T>() {
            *entry = (Box::new(T::default()), frame);
        }
        entry.1 = frame;
        entry.0.downcast_mut::<T>().expect("type vérifié")
    }

    /// Ce composant prend la molette quand le pointeur est sur lui (une zone qui défile) ; rend
    /// les crans qui lui reviennent.
    pub fn take_wheel(&mut self, id: Id) -> f32 {
        self.state.next_wheel_ids.insert(id);
        if self.state.wheel_target == Some(id) && self.input.wheel != 0.0 {
            std::mem::take(&mut self.input.wheel)
        } else {
            0.0
        }
    }

    /// Cette zone arrête la molette et le survol de ce qui est dessous (le fond d'une liste
    /// déroulée, d'une modale) : à poser avant son contenu.
    pub fn block(&mut self, id: Id, rect: Rect) {
        self.scene.push_hit(id, rect);
        self.state.next_opaque_ids.insert(id);
    }

    /// Un composant qui prend le focus au clavier (Tab), dans l'ordre de l'écran.
    pub fn focusable(&mut self, id: Id) {
        self.state.focus.register(id);
    }

    /// Donne ou retire le focus.
    pub fn set_focus(&mut self, id: Option<Id>) {
        self.state.focus.set(id);
    }

    /// Le survol de `id` est tenu depuis au moins `delay` secondes.
    pub fn hover_held(&self, id: Id, delay: f32) -> bool {
        self.state.hovered == Some(id) && self.state.hover_time >= delay
    }

    /// Une bulle d'aide pour `id`, si son survol est tenu : dessinée en dernier, près du pointeur.
    pub fn tooltip(&mut self, id: Id, text: &str) {
        if self.hover_held(id, TOOLTIP_DELAY_S)
            && let Some(p) = self.input.pointer
        {
            self.state.tooltip = Some((text.to_string(), p));
        }
    }

    /// Le texte que Ctrl+C copierait (le champ qui a le focus le dit à chaque image).
    pub fn set_selection(&mut self, text: Option<String>) {
        self.state.selection = text;
    }

    /// Ouvre un élément flottant (liste déroulée, modale) sous le numéro `id`.
    pub fn open_overlay(&mut self, id: Id, overlay: Box<dyn Overlay>) {
        // Le focus d'un champ dessous ne doit pas recevoir les touches de la modale.
        if overlay.modal() {
            self.state.focus.set(None);
        }
        self.state.pending.push((id, overlay));
    }

    pub fn close_overlay(&mut self, id: Id) {
        self.state.closing.push(id);
        self.state.pending.retain(|(p, _)| *p != id);
    }

    pub fn is_overlay_open(&self, id: Id) -> bool {
        self.state.overlays.is_open(id) || self.state.pending.iter().any(|(p, _)| *p == id)
    }

    /// Du texte mis en forme (gardé tant qu'il sert).
    pub fn text(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> Arc<TextLayout> {
        self.state.texts.get(text, style, max_width)
    }

    /// Termine l'image : la pile des éléments flottants et la bulle d'aide par-dessus tout, puis
    /// les zones gardées pour l'image suivante.
    pub fn finish(mut self) {
        // La pile se dessine avec le clavier qui lui était réservé.
        if let Some(reserved) = self.reserved.take() {
            self.input.restore_keyboard(reserved);
        }
        let mut stack = std::mem::take(&mut self.state.overlays);
        for (id, overlay) in std::mem::take(&mut self.state.pending) {
            stack.open(id, overlay);
        }
        stack.draw(&mut self);
        for (id, overlay) in std::mem::take(&mut self.state.pending) {
            stack.open(id, overlay);
        }
        for id in std::mem::take(&mut self.state.closing) {
            stack.close(id);
        }
        self.state.overlays = stack;
        if let Some((text, at)) = self.state.tooltip.take() {
            crate::widgets::tooltip::draw(&mut self, &text, at);
        }
        let state = &mut *self.state;
        state.hits = self.scene.hits().iter().map(|h| (h.id, h.rect)).collect();
        state.wheel_ids = std::mem::take(&mut state.next_wheel_ids);
        state.opaque_ids = std::mem::take(&mut state.next_opaque_ids);
        if !self.input.is_down(Button::Primary) && !self.input.was_pressed(Button::Primary) {
            state.active = None;
        }
        let frame = state.frame;
        state.anims.retain(|_, a| frame - a.seen <= FORGET_FRAMES);
        state.values.retain(|_, (_, seen)| frame - *seen <= FORGET_FRAMES);
        state.texts.end_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Event, InputQueue};

    fn frame(state: &mut UiState, queue: &mut InputQueue, draw: impl FnOnce(&mut Ui<'_>)) {
        let theme = Theme::default();
        let mut scene = Scene::new([200.0, 200.0]);
        let input = queue.frame(None, 1.0 / 60.0);
        let mut ui = Ui::begin(&mut scene, &theme, input, state);
        draw(&mut ui);
        ui.finish();
    }

    #[test]
    fn le_survol_et_le_clic_suivent_la_zone_la_plus_haute() {
        let mut state = UiState::default();
        let mut q = InputQueue::default();
        let (a, b) = (id("a"), id("b"));
        let both = |ui: &mut Ui<'_>| -> (Response, Response) { (ui.interact(a, Rect::new(0.0, 0.0, 100.0, 100.0)), ui.interact(b, Rect::new(50.0, 50.0, 100.0, 100.0))) };
        frame(&mut state, &mut q, |ui| {
            both(ui);
        });
        q.push(Event::Pointer([60.0, 60.0]));
        let mut seen = None;
        frame(&mut state, &mut q, |ui| seen = Some(both(ui)));
        let (ra, rb) = seen.unwrap();
        assert!(!ra.hovered && rb.hovered, "b est au-dessus");
        q.push(Event::Press(Button::Primary));
        frame(&mut state, &mut q, |ui| {
            both(ui);
        });
        q.push(Event::Release(Button::Primary));
        frame(&mut state, &mut q, |ui| seen = Some(both(ui)));
        let (ra, rb) = seen.unwrap();
        assert!(rb.clicked && !ra.clicked);
    }

    #[test]
    fn un_clic_qui_glisse_hors_du_bouton_ne_compte_pas() {
        let mut state = UiState::default();
        let mut q = InputQueue::default();
        let a = id("a");
        let r = Rect::new(0.0, 0.0, 50.0, 50.0);
        q.push(Event::Pointer([10.0, 10.0]));
        frame(&mut state, &mut q, |ui| {
            ui.interact(a, r);
        });
        q.push(Event::Press(Button::Primary));
        frame(&mut state, &mut q, |ui| assert!(ui.interact(a, r).pressed));
        q.push(Event::Pointer([120.0, 120.0]));
        frame(&mut state, &mut q, |ui| assert!(ui.interact(a, r).held, "tenu même dehors"));
        q.push(Event::Release(Button::Primary));
        frame(&mut state, &mut q, |ui| assert!(!ui.interact(a, r).clicked));
    }

    #[test]
    fn la_molette_va_a_la_zone_qui_defile_sous_le_pointeur() {
        let mut state = UiState::default();
        let mut q = InputQueue::default();
        let (list, row, menu) = (id("liste"), id("ligne"), id("menu"));
        let draw = |ui: &mut Ui<'_>, menu_open: bool| -> f32 {
            ui.scene.push_hit(list, Rect::new(0.0, 0.0, 100.0, 100.0));
            let w = ui.take_wheel(list);
            ui.interact(row, Rect::new(0.0, 0.0, 100.0, 20.0));
            if menu_open {
                ui.block(menu, Rect::new(0.0, 0.0, 60.0, 60.0));
            }
            w
        };
        frame(&mut state, &mut q, |ui| {
            draw(ui, false);
        });
        q.push(Event::Pointer([10.0, 10.0]));
        q.push(Event::Wheel(1.0));
        frame(&mut state, &mut q, |ui| assert_eq!(draw(ui, true), 1.0, "à travers la ligne"));
        q.push(Event::Wheel(1.0));
        frame(&mut state, &mut q, |ui| assert_eq!(draw(ui, true), 0.0, "arrêtée par le menu"));
    }

    #[test]
    fn les_identifiants() {
        assert_eq!(id("a"), id("a"));
        assert_ne!(id("a"), id("b"));
        assert_ne!(id_with(id("a"), 1), id_with(id("a"), 2));
        assert_ne!(id("a"), SCRIM);
    }
}
