//! Les entrées d'une image, passées aux composants comme un **pointeur** : la souris aujourd'hui,
//! le doigt en phase 6 (feuille-de-route.md § 3.2). L'hôte (l'accroche du jeu) remplit un
//! [`Input`] par image ; les composants n'y lisent que des fronts (appuyé, relâché) et la position,
//! jamais l'API du jeu.

/// Un bouton du pointeur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Primary,
    Secondary,
    Middle,
}

/// Les touches dont l'interface a besoin (le texte tapé passe à part, [`Input::typed`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Escape,
    Tab,
    Enter,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
}

/// Ce qui s'est passé pendant une image.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    /// La position du pointeur, en pixels d'interface ; `None` hors de la fenêtre (ou doigt levé).
    pub pointer: Option<[f32; 2]>,
    /// Les boutons tenus enfoncés pendant cette image.
    pub down: Vec<Button>,
    /// Ceux enfoncés pendant cette image (fronts montants).
    pub pressed: Vec<Button>,
    /// Ceux relâchés pendant cette image.
    pub released: Vec<Button>,
    /// Un double clic du bouton principal.
    pub double_click: bool,
    /// Les crans de molette (positifs vers le haut), et le défilement fin d'un pavé tactile.
    pub wheel: f32,
    /// Les touches appuyées pendant cette image (répétition comprise).
    pub keys: Vec<Key>,
    pub shift: bool,
    pub ctrl: bool,
    /// Le texte tapé pendant cette image.
    pub typed: String,
    /// Le temps écoulé depuis l'image précédente, en secondes.
    pub dt: f32,
}

impl Input {
    pub fn is_down(&self, button: Button) -> bool {
        self.down.contains(&button)
    }

    pub fn was_pressed(&self, button: Button) -> bool {
        self.pressed.contains(&button)
    }

    pub fn was_released(&self, button: Button) -> bool {
        self.released.contains(&button)
    }

    /// Un clic du bouton principal (au relâché, comme un bouton du jeu).
    pub fn clicked(&self) -> bool {
        self.was_released(Button::Primary)
    }

    pub fn key(&self, key: Key) -> bool {
        self.keys.contains(&key)
    }

    /// Le pointeur est-il dans `rect` ?
    pub fn over(&self, rect: yuyu_graphics::Rect) -> bool {
        self.pointer.is_some_and(|p| rect.contains(p))
    }

    /// Consomme le clic : ce qui est dessous ne le verra pas (une liste déroulée prend le clic
    /// qui la ferme).
    pub fn consume_click(&mut self) {
        self.pressed.retain(|b| *b != Button::Primary);
        self.released.retain(|b| *b != Button::Primary);
        self.double_click = false;
    }
}
