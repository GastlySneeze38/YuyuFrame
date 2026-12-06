//! Ce qui est sous le pointeur : les zones de clic de l'image **précédente** (`Scene::push_hit`),
//! celle que le joueur voit. La scène les range dans l'ordre du dessin, donc la plus haute gagne,
//! découpes, calques et modales compris. Aussi : qui a reçu l'appui (un clic, c'est enfoncé
//! **et** relâché sur le même composant), depuis quand le survol est tenu, et à qui va la molette
//! (la zone qui défile la plus haute, sauf si une liste ou une modale l'arrête avant).

use std::collections::HashSet;

use crate::{Rect, Scene};

use super::id::{Id, SCRIM};
use super::Ui;
use crate::ui::input::{Button, Input};

#[derive(Default)]
pub(crate) struct Pointer {
    /// Les zones de clic de l'image précédente, du bas vers le haut.
    hits: Vec<(Id, Rect)>,
    /// Ceux qui prennent la molette, ceux qui l'arrêtent (une liste déroulée, une modale).
    wheel_ids: HashSet<Id>,
    opaque_ids: HashSet<Id>,
    next_wheel_ids: HashSet<Id>,
    next_opaque_ids: HashSet<Id>,
    pub(crate) hovered: Option<Id>,
    hover_time: f32,
    wheel_target: Option<Id>,
    /// Le composant sur lequel le bouton principal a été enfoncé.
    pub(crate) active: Option<Id>,
}

impl Pointer {
    /// Le début d'une image : ce qui est survolé, à qui va la molette. Rend ce qui est survolé.
    pub(crate) fn begin(&mut self, input: &Input) -> Option<Id> {
        let hovered = input.pointer.and_then(|p| self.hit_at(p));
        if hovered == self.hovered {
            self.hover_time += input.dt;
        } else {
            self.hovered = hovered;
            self.hover_time = 0.0;
        }
        self.wheel_target = input.pointer.and_then(|p| self.wheel_at(p));
        hovered
    }

    /// La fin d'une image : les zones gardées pour la suivante.
    pub(crate) fn end(&mut self, scene: &Scene, input: &Input) {
        self.hits = scene.hits().iter().map(|h| (h.id, h.rect)).collect();
        self.wheel_ids = std::mem::take(&mut self.next_wheel_ids);
        self.opaque_ids = std::mem::take(&mut self.next_opaque_ids);
        if !input.is_down(Button::Primary) && !input.was_pressed(Button::Primary) {
            self.active = None;
        }
    }

    pub(crate) fn reset(&mut self) {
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

impl Ui<'_> {
    /// Ce composant prend la molette quand le pointeur est sur lui (une zone qui défile) ; rend
    /// les crans qui lui reviennent.
    pub fn take_wheel(&mut self, id: Id) -> f32 {
        self.state.pointer.next_wheel_ids.insert(id);
        if self.state.pointer.wheel_target == Some(id) && self.input.wheel != 0.0 {
            std::mem::take(&mut self.input.wheel)
        } else {
            0.0
        }
    }

    /// Cette zone arrête la molette et le survol de ce qui est dessous (le fond d'une liste
    /// déroulée, d'une modale) : à poser avant son contenu.
    pub fn block(&mut self, id: Id, rect: Rect) {
        self.scene.push_hit(id, rect);
        self.state.pointer.next_opaque_ids.insert(id);
    }

    /// Le survol de `id` est tenu depuis au moins `delay` secondes.
    pub fn hover_held(&self, id: Id, delay: f32) -> bool {
        self.state.pointer.hovered == Some(id) && self.state.pointer.hover_time >= delay
    }
}

#[cfg(test)]
mod tests {
    use super::super::{id, Response, UiState};
    use super::*;
    use crate::ui::input::{Event, InputQueue};
    use crate::ui::theme::Theme;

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
}
