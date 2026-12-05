//! La pile des éléments flottants d'un écran (`UiOverlayStack` du client Java) : modales, listes
//! déroulées, bulles. **Une seule par écran** ; le dernier ouvert est au-dessus. Elle règle seule :
//!
//! - l'ordre de dessin, et le voile sous une modale ;
//! - à qui va un clic : le plus haut élément qui le couvre le prend, une modale prend tout, rien
//!   ne traverse ; un clic à côté ferme ce qui se ferme ainsi, et ne retombe pas dessous ;
//! - Échap : rend d'abord le focus d'un champ, sinon ferme le plus haut ;
//! - l'apparition et la disparition, communes à tous (courbe [`UI_OUT`], durées du thème).
//!
//! Pendant sa sortie, un élément est encore dessiné et couvre encore sa surface (le clic qui vient
//! de choisir une ligne d'une liste ne doit pas retomber sur le réglage caché dessous), mais il ne
//! réagit plus.

use yuyu_graphics::{Color, Fill, Quad, Rect, Scene};

use super::anim::UI_OUT;
use super::input::{Input, Key};
use super::theme::{fixed, motion, Theme};

/// Un élément flottant.
pub trait Overlay {
    /// Une modale bloque tout ce qui est dessous et pose un voile.
    fn modal(&self) -> bool;
    /// Se dessine, `appear` de 0 (caché) à 1 (ouvert). `input` n'a pas de pointeur si une modale
    /// est au-dessus.
    fn draw(&mut self, scene: &mut Scene, theme: &Theme, input: &Input, appear: f32);
    /// Ce qu'il couvre (pour un élément non modal).
    fn contains(&self, at: [f32; 2]) -> bool {
        let _ = at;
        false
    }
    /// Les entrées de l'image, quand il est le premier à pouvoir les prendre.
    fn handle(&mut self, input: &mut Input) {
        let _ = input;
    }
    fn close_on_outside_click(&self) -> bool {
        true
    }
    fn close_on_escape(&self) -> bool {
        true
    }
    /// Échap : un champ qui a le focus le rend et garde l'élément ouvert (vrai).
    fn release_focus(&mut self) -> bool {
        false
    }
    fn on_closed(&mut self) {}
    fn enter_seconds(&self) -> f32 {
        motion::MODAL_IN_S
    }
    fn exit_seconds(&self) -> f32 {
        motion::MODAL_OUT_S
    }
    fn scrim(&self) -> Option<Color> {
        self.modal().then_some(fixed::SCRIM)
    }
}

struct Entry {
    id: u64,
    overlay: Box<dyn Overlay>,
    /// Secondes depuis l'ouverture, ou depuis la fermeture.
    age: f32,
    closing: bool,
    appear_at_close: f32,
}

impl Entry {
    fn appear(&self) -> f32 {
        if !self.closing {
            let d = self.overlay.enter_seconds().max(0.01);
            return UI_OUT.apply((self.age / d).min(1.0));
        }
        let d = self.overlay.exit_seconds().max(0.01) * self.appear_at_close.max(0.2);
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
        self.entries.push(Entry { id, overlay, age: 0.0, closing: false, appear_at_close: 0.0 });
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

    /// Une modale est-elle ouverte (ou en train de se fermer) ?
    pub fn blocks_input(&self) -> bool {
        self.entries.iter().any(|e| e.overlay.modal())
    }

    /// Les entrées de l'image : d'abord la pile, du haut vers le bas. Rend vrai si la pile les a
    /// prises (ce qui est dessous ne doit alors pas réagir au clic).
    pub fn input(&mut self, input: &mut Input) -> bool {
        let escaped = input.key(Key::Escape) && self.escape();
        if escaped {
            input.keys.retain(|k| *k != Key::Escape);
        }
        let clicked = input.clicked() || input.was_pressed(super::input::Button::Primary);
        let at = input.pointer;
        let mut dismissed = false;
        let mut taken = escaped;
        let mut closes = Vec::new();
        for e in self.entries.iter_mut().rev() {
            let covers = at.is_some_and(|p| e.covers(p));
            if e.closing {
                if covers {
                    taken = true;
                    break;
                }
                continue;
            }
            if !covers {
                if clicked && e.overlay.close_on_outside_click() {
                    closes.push(e.id);
                    dismissed = true;
                }
                continue;
            }
            e.overlay.handle(input);
            taken = true;
            break;
        }
        for id in closes {
            self.close(id);
        }
        if taken || (clicked && dismissed) {
            input.consume_click();
            input.wheel = 0.0;
            return true;
        }
        false
    }

    /// Échap : un champ rend son focus, sinon le plus haut qui se ferme ainsi se ferme ; une modale
    /// qui ne se ferme pas à Échap le garde quand même.
    fn escape(&mut self) -> bool {
        let mut close = None;
        for e in self.entries.iter_mut().rev() {
            if e.closing {
                continue;
            }
            if e.overlay.release_focus() {
                return true;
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

    /// Avance les apparitions de `dt` secondes et dessine la pile, au-dessus de l'écran.
    pub fn draw(&mut self, scene: &mut Scene, theme: &Theme, input: &Input) {
        for e in &mut self.entries {
            e.age += input.dt.clamp(0.0, 0.1);
        }
        self.entries.retain(|e| !(e.closing && e.appear() <= 0.0));
        let size = scene.size();
        let count = self.entries.len();
        for i in 0..count {
            let covered = self.entries[i + 1..].iter().any(|e| e.overlay.modal());
            let e = &mut self.entries[i];
            let appear = e.appear();
            if let Some(scrim) = e.overlay.scrim() {
                let a = scrim.a * (appear * 2.0).min(1.0);
                scene.push(Quad::new(Rect::new(0.0, 0.0, size[0], size[1]), Fill::Solid(scrim.with_alpha(a))));
                // Le voile prend les clics : rien ne traverse une modale.
                scene.push_hit(u64::MAX, Rect::new(0.0, 0.0, size[0], size[1]));
            }
            let view = if covered { Input { pointer: None, ..input.clone() } } else { input.clone() };
            e.overlay.draw(scene, theme, &view, appear);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::input::Button;
    use std::cell::Cell;
    use std::rc::Rc;

    struct Probe {
        modal: bool,
        rect: Rect,
        clicks: Rc<Cell<u32>>,
    }

    impl Overlay for Probe {
        fn modal(&self) -> bool {
            self.modal
        }
        fn draw(&mut self, scene: &mut Scene, _: &Theme, _: &Input, _: f32) {
            scene.push(Quad::new(self.rect, Fill::Solid(Color::TRANSPARENT)));
        }
        fn contains(&self, at: [f32; 2]) -> bool {
            self.rect.contains(at)
        }
        fn handle(&mut self, input: &mut Input) {
            if input.clicked() {
                self.clicks.set(self.clicks.get() + 1);
            }
        }
    }

    fn click(at: [f32; 2]) -> Input {
        Input { pointer: Some(at), released: vec![Button::Primary], dt: 1.0 / 60.0, ..Input::default() }
    }

    #[test]
    fn le_plus_haut_prend_le_clic_et_un_clic_a_cote_ferme() {
        let mut stack = OverlayStack::default();
        let (a, b) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        stack.open(1, Box::new(Probe { modal: false, rect: Rect::new(0.0, 0.0, 100.0, 100.0), clicks: a.clone() }));
        stack.open(2, Box::new(Probe { modal: false, rect: Rect::new(50.0, 50.0, 100.0, 100.0), clicks: b.clone() }));
        assert!(stack.input(&mut click([60.0, 60.0])));
        assert_eq!((a.get(), b.get()), (0, 1), "le dessus prend le clic où les deux se recouvrent");
        // À côté de tout : les deux se ferment, et le clic ne retombe pas dessous.
        let mut outside = click([300.0, 300.0]);
        assert!(stack.input(&mut outside));
        assert!(!outside.clicked());
        assert!(!stack.is_open(1) && !stack.is_open(2));
    }

    #[test]
    fn une_modale_bloque_tout_et_echap_la_ferme() {
        let mut stack = OverlayStack::default();
        let clicks = Rc::new(Cell::new(0));
        let probe = || Box::new(Probe { modal: true, rect: Rect::new(100.0, 100.0, 50.0, 50.0), clicks: clicks.clone() });
        stack.open(7, probe());
        assert!(stack.blocks_input());
        let mut escape = Input { keys: vec![Key::Escape], ..Input::default() };
        assert!(stack.input(&mut escape));
        assert!(!stack.is_open(7));
        // Elle s'efface, puis quitte la pile.
        let mut scene = Scene::new([320.0, 240.0]);
        for _ in 0..30 {
            stack.draw(&mut scene, &Theme::default(), &Input { dt: 1.0 / 60.0, ..Input::default() });
        }
        assert!(stack.is_empty());
    }

    #[test]
    fn le_voile_d_une_modale_couvre_les_zones_de_clic_dessous() {
        let mut stack = OverlayStack::default();
        stack.open(1, Box::new(Probe { modal: true, rect: Rect::new(10.0, 10.0, 20.0, 20.0), clicks: Rc::new(Cell::new(0)) }));
        let mut scene = Scene::new([320.0, 240.0]);
        scene.push_hit(5, Rect::new(200.0, 200.0, 40.0, 40.0));
        stack.draw(&mut scene, &Theme::default(), &Input::default());
        assert_eq!(scene.hit_at([210.0, 210.0]), Some(u64::MAX));
    }
}
