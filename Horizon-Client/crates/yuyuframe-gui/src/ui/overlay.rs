//! La pile des éléments flottants d'un écran (`UiOverlayStack` du client Java) : modales, listes
//! déroulées, bulles. **Une seule par écran** (dans [`crate::ui::UiState`]) ; le dernier ouvert est
//! au-dessus. Elle règle seule :
//!
//! - l'ordre de dessin, et le voile sous une modale, qui prend tous les clics dessous ;
//! - un clic à côté ferme ce qui se ferme ainsi, et ne retombe pas dessous ;
//! - Échap ferme le plus haut (un champ qui a le focus le rend d'abord) ;
//! - le clavier ne va qu'au plus haut ;
//! - l'apparition et la disparition, communes à tous (courbe [`UI_OUT`], durées du thème).
//!
//! Les clics **dans** un élément passent par les zones de clic, comme partout : il est dessiné
//! après l'écran, donc ses zones sont au-dessus. Pendant sa sortie, il est encore dessiné et couvre
//! encore sa surface (le clic qui vient de choisir une ligne d'une liste ne doit pas retomber sur
//! le réglage caché dessous), mais il ne réagit plus.

use crate::{Color, Fill, Quad, Rect};

use crate::ui::anim::UI_OUT;
use crate::ui::context::{Ui, SCRIM};
use crate::ui::input::{Button, Input, Key};
use crate::ui::theme::{Motion, Palette};

/// Un élément flottant.
pub trait Overlay: Send {
    /// Une modale bloque tout ce qui est dessous et pose un voile.
    fn modal(&self) -> bool;
    /// Se dessine, `appear` de 0 (caché) à 1 (ouvert), avec ses zones de clic.
    fn draw(&mut self, ui: &mut Ui<'_>, appear: f32);
    /// Ce qu'il couvre (pour un élément non modal : un clic ailleurs le ferme).
    fn contains(&self, at: [f32; 2]) -> bool {
        let _ = at;
        false
    }
    fn close_on_outside_click(&self) -> bool {
        true
    }
    fn close_on_escape(&self) -> bool {
        true
    }
    /// L'élément demande à se fermer (un bouton d'une modale, une ligne choisie).
    fn done(&self) -> bool {
        false
    }
    fn on_closed(&mut self) {}
    /// La durée de l'apparition (celle des modales du thème par défaut).
    fn enter_seconds(&self, motion: &Motion) -> f32 {
        motion.modal_in_s
    }
    fn exit_seconds(&self, motion: &Motion) -> f32 {
        motion.modal_out_s
    }
    /// Le voile dessous (celui du thème pour une modale, aucun sinon).
    fn scrim(&self, palette: &Palette) -> Option<Color> {
        self.modal().then_some(palette.scrim)
    }
}

struct Entry {
    id: u64,
    overlay: Box<dyn Overlay>,
    /// Secondes depuis l'ouverture, ou depuis la fermeture.
    age: f32,
    closing: bool,
    appear_at_close: f32,
    /// Les durées d'apparition et de disparition, relues du thème à chaque image.
    enter: f32,
    exit: f32,
}

impl Entry {
    fn appear(&self) -> f32 {
        if !self.closing {
            let d = self.enter.max(0.01);
            return UI_OUT.apply((self.age / d).min(1.0));
        }
        let d = self.exit.max(0.01) * self.appear_at_close.max(0.2);
        self.appear_at_close * (1.0 - UI_OUT.apply((self.age / d).min(1.0)))
    }

    fn covers(&self, at: [f32; 2]) -> bool {
        self.overlay.modal() || self.overlay.contains(at)
    }
}

/// La pile.
#[derive(Default)]
pub struct OverlayStack {
    entries: Vec<Entry>,
}

impl OverlayStack {
    /// Ouvre `overlay` sous le numéro `id` (choisi par l'écran) ; déjà ouvert, rien ne change.
    pub fn open(&mut self, id: u64, overlay: Box<dyn Overlay>) {
        if self.is_open(id) {
            return;
        }
        self.entries.retain(|e| e.id != id);
        let motion = Motion::default();
        let (enter, exit) = (overlay.enter_seconds(&motion), overlay.exit_seconds(&motion));
        self.entries.push(Entry { id, overlay, age: 0.0, closing: false, appear_at_close: 0.0, enter, exit });
    }

    pub fn close(&mut self, id: u64) {
        for e in &mut self.entries {
            if e.id == id && !e.closing {
                e.appear_at_close = e.appear();
                e.closing = true;
                e.age = 0.0;
                e.overlay.on_closed();
            }
        }
    }

    pub fn close_all(&mut self) {
        let ids: Vec<u64> = self.entries.iter().map(|e| e.id).collect();
        for id in ids {
            self.close(id);
        }
    }

    pub fn is_open(&self, id: u64) -> bool {
        self.entries.iter().any(|e| e.id == id && !e.closing)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Une modale est-elle ouverte (ou en train de se fermer) ? Le clavier ne va alors plus à
    /// l'écran dessous.
    pub fn blocks_input(&self) -> bool {
        self.entries.iter().any(|e| e.overlay.modal())
    }

    /// Le début de l'image : Échap, et le clic à côté. Rend vrai si la pile a pris quelque chose
    /// (ce qui est dessous ne doit alors pas réagir au clic).
    pub fn input(&mut self, input: &mut Input) -> bool {
        let escaped = input.key(Key::Escape) && self.escape();
        if escaped {
            input.keys.retain(|k| *k != Key::Escape);
        }
        let pressed = input.was_pressed(Button::Primary);
        let Some(at) = input.pointer.filter(|_| pressed) else {
            return escaped;
        };
        let mut closes = Vec::new();
        for e in self.entries.iter().rev() {
            if e.covers(at) {
                break;
            }
            if !e.closing && e.overlay.close_on_outside_click() {
                closes.push(e.id);
            }
        }
        let dismissed = !closes.is_empty();
        for id in closes {
            self.close(id);
        }
        if dismissed {
            input.consume_click();
        }
        escaped || dismissed
    }

    /// Échap : le plus haut qui se ferme ainsi se ferme ; une modale qui ne se ferme pas à Échap
    /// le garde quand même.
    fn escape(&mut self) -> bool {
        let mut close = None;
        for e in self.entries.iter().rev() {
            if e.closing {
                continue;
            }
            if e.overlay.close_on_escape() {
                close = Some(e.id);
                break;
            }
            if e.overlay.modal() {
                return true;
            }
        }
        match close {
            Some(id) => {
                self.close(id);
                true
            }
            None => false,
        }
    }

    /// Avance les apparitions et dessine la pile, au-dessus de l'écran.
    pub fn draw(&mut self, ui: &mut Ui<'_>) {
        let dt = ui.input.dt.clamp(0.0, 0.1);
        let motion = ui.theme.motion;
        for e in &mut self.entries {
            e.age += dt;
            e.enter = e.overlay.enter_seconds(&motion);
            e.exit = e.overlay.exit_seconds(&motion);
        }
        self.entries.retain(|e| !(e.closing && e.appear() <= 0.0));
        let size = ui.scene.size();
        let top = self.entries.iter().rposition(|e| !e.closing);
        let mut done = Vec::new();
        for (i, e) in self.entries.iter_mut().enumerate() {
            let appear = e.appear();
            if let Some(scrim) = e.overlay.scrim(&ui.theme.palette) {
                let a = scrim.a * (appear * 2.0).min(1.0);
                ui.scene.push(Quad::new(Rect::new(0.0, 0.0, size[0], size[1]), Fill::Solid(scrim.with_alpha(a))));
                // Le voile prend les clics : rien ne traverse une modale.
                ui.scene.push_hit(SCRIM, Rect::new(0.0, 0.0, size[0], size[1]));
            }
            // Le clavier ne va qu'au plus haut, et rien ne réagit pendant une sortie.
            let quiet = Some(i) != top;
            let saved = quiet.then(|| ui.input.take_keyboard());
            let pointer = if e.closing { ui.input.pointer.take() } else { None };
            e.overlay.draw(ui, appear);
            if let Some(p) = pointer {
                ui.input.pointer = Some(p);
            }
            if let Some(saved) = saved {
                ui.input.restore_keyboard(saved);
            }
            if !e.closing && e.overlay.done() {
                done.push(e.id);
            }
        }
        for id in done {
            self.close(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::context::{Ui, UiState};
    use crate::ui::input::{Event, InputQueue};
    use crate::ui::theme::Theme;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;
    use crate::Scene;

    struct Probe {
        modal: bool,
        rect: Rect,
        clicks: Arc<AtomicU32>,
    }

    impl Overlay for Probe {
        fn modal(&self) -> bool {
            self.modal
        }
        fn draw(&mut self, ui: &mut Ui<'_>, _: f32) {
            if ui.interact(7, self.rect).clicked {
                self.clicks.fetch_add(1, Ordering::Relaxed);
            }
        }
        fn contains(&self, at: [f32; 2]) -> bool {
            self.rect.contains(at)
        }
    }

    fn frame(state: &mut UiState, q: &mut InputQueue, under: Option<Arc<AtomicU32>>) {
        let theme = Theme::default();
        let mut scene = Scene::new([320.0, 240.0]);
        let mut ui = Ui::begin(&mut scene, &theme, q.frame(None, 1.0 / 60.0), state);
        let r = ui.interact(1, Rect::new(0.0, 0.0, 320.0, 240.0));
        if r.clicked
            && let Some(c) = under
        {
            c.fetch_add(1, Ordering::Relaxed);
        }
        ui.finish();
    }

    fn click(state: &mut UiState, q: &mut InputQueue, at: [f32; 2], under: &Arc<AtomicU32>) {
        q.push(Event::Pointer(at));
        frame(state, q, Some(under.clone()));
        q.push(Event::Press(Button::Primary));
        frame(state, q, Some(under.clone()));
        q.push(Event::Release(Button::Primary));
        frame(state, q, Some(under.clone()));
    }

    #[test]
    fn le_clic_dans_l_element_ne_traverse_pas_et_un_clic_a_cote_le_ferme() {
        let mut state = UiState::default();
        let mut q = InputQueue::default();
        let (inside, under) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        state.overlays.open(2, Box::new(Probe { modal: false, rect: Rect::new(10.0, 10.0, 50.0, 50.0), clicks: inside.clone() }));
        frame(&mut state, &mut q, None);
        click(&mut state, &mut q, [20.0, 20.0], &under);
        assert_eq!((inside.load(Ordering::Relaxed), under.load(Ordering::Relaxed)), (1, 0));
        click(&mut state, &mut q, [200.0, 200.0], &under);
        assert!(!state.overlays.is_open(2));
        assert_eq!(under.load(Ordering::Relaxed), 0, "le clic qui ferme ne retombe pas dessous");
    }

    #[test]
    fn une_modale_bloque_tout_et_echap_la_ferme() {
        let mut state = UiState::default();
        let mut q = InputQueue::default();
        let under = Arc::new(AtomicU32::new(0));
        state.overlays.open(7, Box::new(Probe { modal: true, rect: Rect::new(100.0, 100.0, 50.0, 50.0), clicks: Arc::new(AtomicU32::new(0)) }));
        assert!(state.overlays.blocks_input());
        frame(&mut state, &mut q, None);
        click(&mut state, &mut q, [10.0, 10.0], &under);
        assert_eq!(under.load(Ordering::Relaxed), 0, "le voile prend le clic");
        assert!(state.overlays.is_open(7), "une modale ne se ferme pas au clic à côté");
        q.push(Event::Key("key.keyboard.escape".into()));
        frame(&mut state, &mut q, None);
        assert!(!state.overlays.is_open(7));
        for _ in 0..30 {
            frame(&mut state, &mut q, None);
        }
        assert!(state.overlays.is_empty(), "elle s'efface, puis quitte la pile");
    }
}
