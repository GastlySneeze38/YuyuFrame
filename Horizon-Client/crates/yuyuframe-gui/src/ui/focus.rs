//! Le focus au clavier (`UiFocusable` et Tab du client Java). Les composants qui le prennent
//! s'inscrivent pendant qu'ils se dessinent ([`crate::ui::Ui::focusable`]) : aucune liste à tenir à
//! part. Le survol, lui, est lu dans les zones de clic par le contexte.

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
