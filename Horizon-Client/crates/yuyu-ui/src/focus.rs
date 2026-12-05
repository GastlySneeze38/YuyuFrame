//! Le focus au clavier (`UiFocusable` et Tab du client Java) et le survol tenu (les bulles d'aide).
//!
//! Les deux suivent les **zones de clic** de la scène (`Scene::push_hit`) : un composant qui pose
//! sa zone est survolable et, s'il le demande, prend le focus. Aucune liste de composants à tenir
//! à part.

use yuyu_graphics::Scene;

use super::input::{Input, Key};

/// Le tour du focus : les composants qui le prennent s'inscrivent à chaque image, dans l'ordre de
/// l'écran ; Tab passe au suivant, Maj+Tab au précédent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Focus {
    focused: Option<u64>,
    order: Vec<u64>,
    previous: Vec<u64>,
}

impl Focus {
    /// À appeler au début de chaque image.
    pub fn begin_frame(&mut self) {
        self.previous = std::mem::take(&mut self.order);
    }

    /// Un composant qui peut prendre le focus, dans l'ordre de l'écran.
    pub fn register(&mut self, id: u64) {
        self.order.push(id);
    }

    pub fn focused(&self) -> Option<u64> {
        self.focused
    }

    pub fn is_focused(&self, id: u64) -> bool {
        self.focused == Some(id)
    }

    pub fn set(&mut self, id: Option<u64>) {
        self.focused = id;
    }

    /// Tab et Maj+Tab, sur l'ordre de l'image précédente (celle que le joueur voit).
    pub fn input(&mut self, input: &mut Input) {
        if !input.key(Key::Tab) || self.previous.is_empty() {
            return;
        }
        let n = self.previous.len();
        let at = self.focused.and_then(|f| self.previous.iter().position(|id| *id == f));
        let next = match (at, input.shift) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        self.focused = Some(self.previous[next]);
        input.keys.retain(|k| *k != Key::Tab);
    }
}

/// Ce qui est sous le pointeur, et depuis combien de temps : une bulle d'aide s'ouvre après un
/// survol tenu, et reste un instant quand le pointeur passe de l'élément à sa bulle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hover {
    id: Option<u64>,
    held: f32,
}

impl Hover {
    /// Met à jour avec la scène de l'image qu'on vient de dessiner.
    pub fn update(&mut self, scene: &Scene, input: &Input) {
        let id = input.pointer.and_then(|p| scene.hit_at(p));
        if id == self.id {
            self.held += input.dt.max(0.0);
        } else {
            self.id = id;
            self.held = 0.0;
        }
    }

    pub fn id(&self) -> Option<u64> {
        self.id
    }

    pub fn is(&self, id: u64) -> bool {
        self.id == Some(id)
    }

    /// Survolé depuis au moins `delay` secondes.
    pub fn held(&self, id: u64, delay: f32) -> bool {
        self.is(id) && self.held >= delay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yuyu_graphics::Rect;

    #[test]
    fn tab_fait_le_tour() {
        let mut focus = Focus::default();
        for id in [3, 5, 9] {
            focus.register(id);
        }
        focus.begin_frame();
        let mut tab = Input { keys: vec![Key::Tab], ..Input::default() };
        focus.input(&mut tab);
        assert_eq!(focus.focused(), Some(3));
        assert!(!tab.key(Key::Tab), "Tab pris");
        focus.input(&mut Input { keys: vec![Key::Tab], ..Input::default() });
        focus.input(&mut Input { keys: vec![Key::Tab], ..Input::default() });
        focus.input(&mut Input { keys: vec![Key::Tab], ..Input::default() });
        assert_eq!(focus.focused(), Some(3), "après le dernier, le premier");
        focus.input(&mut Input { keys: vec![Key::Tab], shift: true, ..Input::default() });
        assert_eq!(focus.focused(), Some(9));
    }

    #[test]
    fn le_survol_se_tient() {
        let mut scene = Scene::new([100.0, 100.0]);
        scene.push_hit(4, Rect::new(0.0, 0.0, 50.0, 50.0));
        let mut hover = Hover::default();
        let over = Input { pointer: Some([10.0, 10.0]), dt: 0.3, ..Input::default() };
        hover.update(&scene, &over);
        hover.update(&scene, &over);
        assert!(hover.held(4, 0.25) && !hover.held(4, 0.5));
        hover.update(&scene, &Input { pointer: Some([80.0, 80.0]), dt: 0.3, ..Input::default() });
        assert_eq!(hover.id(), None);
    }
}
