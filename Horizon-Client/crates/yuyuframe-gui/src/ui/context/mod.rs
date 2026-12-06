//! Le contexte d'une image d'interface : ce qui est sous le pointeur, ce qui a été cliqué, et ce
//! que chaque composant garde d'une image à l'autre.
//!
//! - [`id`](mod@id) : les identifiants des composants ;
//! - [`response`] : ce qu'un composant apprend de son interaction ;
//! - `pointer` : ce qui est sous le pointeur (les zones de clic de l'image précédente), l'appui,
//!   la molette ;
//! - `memory` : les animations et l'état de chaque composant, oubliés quand il disparaît.
//!
//! **Ce qui est sous le pointeur** se lit dans les zones de clic de l'image **précédente**
//! (`Scene::push_hit`), celle que le joueur voit : la plus haute gagne, découpes, calques et
//! modales compris. Un composant n'a qu'à poser sa zone ([`Ui::interact`]) : il est survolé quand
//! il est au-dessus, et seulement alors. C'est le modèle de GPUI (une image de retard, invisible).
//!
//! Le déroulé d'une image :
//!
//! ```text
//! let input = queue.frame(pointeur, dt);
//! let mut ui = Ui::begin(&mut scene, &theme, input, &mut state);
//! … les composants de l'écran …
//! ui.finish();   // modales et bulles par-dessus, zones gardées pour l'image suivante
//! ```
//!
//! Le contexte ne connaît aucun composant : ce dont un composant a besoin (prendre toutes les
//! touches, une bulle d'aide) passe par des moyens génériques ([`Ui::capture_keys`],
//! [`UiState::tooltip_painter`]).

pub mod id;
mod memory;
mod pointer;
pub mod response;

use std::sync::Arc;

use crate::{Rect, Scene, TextCache, TextLayout, TextStyle};

pub use id::{id, id_with, Id, SCRIM};
pub use memory::FORGET_FRAMES;
pub use response::Response;

use crate::ui::focus::Focus;
use crate::ui::input::{Button, Input, Key};
use crate::ui::overlay::{Overlay, OverlayStack};
use crate::ui::theme::Theme;

/// Le survol tenu avant qu'une bulle d'aide s'ouvre.
pub const TOOLTIP_DELAY_S: f32 = 0.5;

/// Ce qui dessine une bulle d'aide : son texte, et le pointeur près duquel la poser. Celle du
/// thème par défaut ([`crate::ui::theme::tooltip::paint`]).
pub type TooltipPainter = fn(&mut Ui<'_>, &str, [f32; 2]);

/// Ce que l'interface garde d'une image à l'autre. Un par écran.
pub struct UiState {
    pointer: pointer::Pointer,
    memory: memory::Memory,
    time: f32,
    pub focus: Focus,
    pub overlays: OverlayStack,
    pending: Vec<(Id, Box<dyn Overlay>)>,
    closing: Vec<Id>,
    tooltip: Option<(String, [f32; 2])>,
    /// Qui dessine les bulles d'aide (le thème, ou un autre au choix de l'écran).
    pub tooltip_painter: TooltipPainter,
    /// Un composant a pris toutes les touches pendant l'image précédente, et pendant celle-ci.
    capturing: bool,
    next_capturing: bool,
    /// Le texte sélectionné du champ qui a le focus : ce que Ctrl+C copierait (l'hôte le met dans
    /// le presse-papiers pendant l'événement de la touche, seul moment où le jeu le permet).
    selection: Option<String>,
    pub texts: TextCache,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            pointer: pointer::Pointer::default(),
            memory: memory::Memory::default(),
            time: 0.0,
            focus: Focus::default(),
            overlays: OverlayStack::default(),
            pending: Vec::new(),
            closing: Vec::new(),
            tooltip: None,
            tooltip_painter: crate::ui::theme::tooltip::paint,
            capturing: false,
            next_capturing: false,
            selection: None,
            texts: TextCache::default(),
        }
    }
}

impl UiState {
    /// Ce qui est sous le pointeur (d'après l'image précédente).
    pub fn hovered(&self) -> Option<Id> {
        self.pointer.hovered
    }

    /// L'écran veut-il Échap (une modale, une liste ouverte, un champ qui a le focus, un
    /// composant qui prend toutes les touches) ? Sinon, Échap est à l'hôte (fermer l'écran).
    pub fn wants_escape(&self) -> bool {
        !self.overlays.is_empty() || !self.pending.is_empty() || self.focus.focused().is_some() || self.capturing
    }

    /// Un composant prend toutes les touches (le choix d'un raccourci) : l'hôte doit toutes les
    /// lui laisser, Échap et la touche du menu comprises.
    pub fn capturing_keys(&self) -> bool {
        self.capturing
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
        self.pointer.reset();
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
        state.memory.frame += 1;
        state.time += input.dt;
        state.tooltip = None;
        state.selection = None;
        let hovered = state.pointer.begin(&input);
        // Échap rend d'abord le focus d'un champ (même dans une modale), avant de fermer quoi que
        // ce soit ; un composant qui prend toutes les touches le garde pour lui.
        if !state.capturing && state.focus.focused().is_some() && input.take_key(Key::Escape) {
            state.focus.set(None);
        }
        // Puis la pile : Échap ferme le plus haut, un clic à côté ferme ce qui se ferme ainsi (et
        // ne retombe pas dessous).
        if !state.capturing {
            state.overlays.input(&mut input);
        }
        if input.was_pressed(Button::Primary) {
            state.pointer.active = hovered;
            // Un clic ailleurs que sur ce qui a le focus le lui retire.
            if state.focus.focused().is_some() && state.focus.focused() != hovered {
                state.focus.set(None);
            }
        }
        state.focus.begin_frame();
        let reserved = state.overlays.blocks_input().then(|| input.take_keyboard());
        if reserved.is_none() && !state.capturing {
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
        let hovered = enabled && self.state.pointer.hovered == Some(id);
        let active = enabled && self.state.pointer.active == Some(id);
        let held = active && self.input.is_down(Button::Primary);
        let pressed = active && self.input.was_pressed(Button::Primary);
        let dragged = active && self.state.pointer.dragging;
        let clicked = active && hovered && self.input.was_released(Button::Primary) && !dragged;
        let right_clicked = hovered && self.input.was_released(Button::Secondary);
        let double_clicked = hovered && self.input.double_click;
        let focused = self.state.focus.is_focused(id);
        let dt = self.input.dt;
        let anim = self.state.memory.anim(id, &self.theme.motion);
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
            dragged,
            drag_started: dragged && self.state.pointer.drag_began,
            drag_stopped: dragged && self.state.pointer.drag_ended,
            drag_delta: if dragged { self.state.pointer.delta } else { [0.0; 2] },
            drag_origin: if dragged { self.state.pointer.origin } else { None },
        }
    }

    /// Ce composant prend **toutes** les touches pendant cette image et la suivante (le choix
    /// d'un raccourci) : ni Échap ni Tab ne lui échappent, et l'hôte le sait
    /// ([`UiState::capturing_keys`]). À rappeler à chaque image tant que ça dure.
    pub fn capture_keys(&mut self) {
        self.state.next_capturing = true;
    }

    /// Un composant qui prend le focus au clavier (Tab), dans l'ordre de l'écran.
    pub fn focusable(&mut self, id: Id) {
        self.state.focus.register(id);
    }

    /// Donne ou retire le focus.
    pub fn set_focus(&mut self, id: Option<Id>) {
        self.state.focus.set(id);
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

    /// Du texte riche mis en forme (gardé tant qu'il sert).
    pub fn text_rich(&mut self, spans: &[crate::Span], style: &TextStyle, max_width: Option<f32>) -> Arc<TextLayout> {
        self.state.texts.get_rich(spans, style, max_width)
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
            let paint = self.state.tooltip_painter;
            paint(&mut self, &text, at);
        }
        let state = &mut *self.state;
        state.pointer.end(self.scene, &self.input);
        state.capturing = std::mem::take(&mut state.next_capturing);
        state.memory.end();
        state.texts.end_frame();
    }
}
