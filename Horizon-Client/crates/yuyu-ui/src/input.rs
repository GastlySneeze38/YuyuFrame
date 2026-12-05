//! Les entrées, passées aux composants comme un **pointeur** : la souris aujourd'hui, le doigt en
//! phase 6 (feuille-de-route.md § 3.2).
//!
//! Deux temps :
//!
//! 1. l'hôte (les accroches du jeu, la fenêtre de l'aperçu) pousse les événements **au fil de
//!    l'eau** dans une [`InputQueue`] : bouton enfoncé, relâché, molette, touche, texte tapé ;
//! 2. au moment de dessiner, [`InputQueue::frame`] en fait l'[`Input`] de l'image : les fronts
//!    (enfoncé, relâché), ce qui est tenu, la position du pointeur, le temps écoulé.
//!
//! Les composants ne lisent que l'[`Input`], jamais l'API du jeu. Le jeu et l'aperçu nomment les
//! touches de la même façon (les noms de vanilla, `key.keyboard.e`) : [`key_from_name`] en tire
//! les touches dont l'interface a besoin, [`key_label`] le libellé d'un raccourci.

/// Un bouton du pointeur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Primary,
    Secondary,
    Middle,
}

impl Button {
    /// L'index GLFW d'un bouton (0 gauche, 1 droit, 2 milieu), celui que donne le jeu.
    pub fn from_glfw(index: i32) -> Option<Button> {
        match index {
            0 => Some(Button::Primary),
            1 => Some(Button::Secondary),
            2 => Some(Button::Middle),
            _ => None,
        }
    }
}

/// Les touches dont l'interface a besoin (le texte tapé passe à part, [`Input::typed`]).
/// `SelectAll`, `Copy` et `Cut` sont Ctrl+A, Ctrl+C et Ctrl+X ; le collage arrive tout fait
/// ([`Input::paste`]) : seul l'hôte peut lire le presse-papiers.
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
    PageUp,
    PageDown,
    SelectAll,
    Copy,
    Cut,
}

/// La touche d'interface d'un nom de vanilla (`key.keyboard.left`), Ctrl tenu ou non.
pub fn key_from_name(name: &str, ctrl: bool) -> Option<Key> {
    let short = name.strip_prefix("key.keyboard.")?;
    Some(match short {
        "escape" => Key::Escape,
        "tab" => Key::Tab,
        "enter" | "keypad.enter" => Key::Enter,
        "backspace" => Key::Backspace,
        "delete" => Key::Delete,
        "left" => Key::Left,
        "right" => Key::Right,
        "up" => Key::Up,
        "down" => Key::Down,
        "home" => Key::Home,
        "end" => Key::End,
        "page.up" => Key::PageUp,
        "page.down" => Key::PageDown,
        "a" if ctrl => Key::SelectAll,
        "c" if ctrl => Key::Copy,
        "x" if ctrl => Key::Cut,
        _ => return None,
    })
}

/// Le libellé d'une touche ou d'un bouton de souris, d'après son nom de vanilla
/// (`key.keyboard.right.shift` → « Maj droite », `key.mouse.4` → « Souris 4 »).
pub fn key_label(name: &str) -> String {
    if let Some(n) = name.strip_prefix("key.mouse.") {
        return match n {
            "left" | "1" => "Clic gauche".into(),
            "right" | "2" => "Clic droit".into(),
            "middle" | "3" => "Clic molette".into(),
            other => format!("Souris {other}"),
        };
    }
    let Some(short) = name.strip_prefix("key.keyboard.") else {
        return name.to_string();
    };
    let named = match short {
        "unknown" => "Aucune",
        "escape" => "Échap",
        "tab" => "Tab",
        "enter" => "Entrée",
        "backspace" => "Retour arrière",
        "delete" => "Suppr",
        "insert" => "Inser",
        "space" => "Espace",
        "left" => "←",
        "right" => "→",
        "up" => "↑",
        "down" => "↓",
        "home" => "Début",
        "end" => "Fin",
        "page.up" => "Page préc.",
        "page.down" => "Page suiv.",
        "caps.lock" => "Verr. maj",
        "left.shift" => "Maj gauche",
        "right.shift" => "Maj droite",
        "left.control" => "Ctrl gauche",
        "right.control" => "Ctrl droit",
        "left.alt" => "Alt",
        "right.alt" => "Alt Gr",
        "left.win" | "right.win" => "Windows",
        "menu" => "Menu",
        _ => "",
    };
    if !named.is_empty() {
        return named.to_string();
    }
    if let Some(pad) = short.strip_prefix("keypad.") {
        return format!("Pavé {}", pad.to_uppercase());
    }
    short.to_uppercase()
}

/// Ce qui s'est passé pendant une image.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    /// La position du pointeur, en pixels d'interface ; `None` hors de la fenêtre (ou doigt levé).
    pub pointer: Option<[f32; 2]>,
    /// Les boutons tenus enfoncés à la fin de cette image.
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
    /// Toutes les touches et tous les boutons appuyés, sous leur nom de vanilla
    /// (`key.keyboard.f`, `key.mouse.4`) : pour choisir un raccourci.
    pub raw: Vec<String>,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Le texte tapé pendant cette image.
    pub typed: String,
    /// Le texte collé (Ctrl+V), lu par l'hôte dans le presse-papiers.
    pub paste: Option<String>,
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

    /// Prend la touche : rend vrai si elle était là, et personne d'autre ne la verra.
    pub fn take_key(&mut self, key: Key) -> bool {
        let had = self.key(key);
        self.keys.retain(|k| *k != key);
        had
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

    /// Le clavier et la molette, retirés (ils vont à une modale, pas à l'écran dessous).
    pub fn take_keyboard(&mut self) -> Input {
        Input {
            keys: std::mem::take(&mut self.keys),
            raw: std::mem::take(&mut self.raw),
            typed: std::mem::take(&mut self.typed),
            paste: self.paste.take(),
            wheel: std::mem::take(&mut self.wheel),
            ..Input::default()
        }
    }

    /// Remet ce que [`Input::take_keyboard`] avait retiré.
    pub fn restore_keyboard(&mut self, taken: Input) {
        self.keys.extend(taken.keys);
        self.raw.extend(taken.raw);
        self.typed.push_str(&taken.typed);
        if taken.paste.is_some() {
            self.paste = taken.paste;
        }
        self.wheel += taken.wheel;
    }
}

/// Un événement brut, tel que l'hôte le reçoit.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Le pointeur, en pixels d'interface.
    Pointer([f32; 2]),
    /// Le pointeur a quitté la fenêtre.
    PointerLeft,
    Press(Button),
    Release(Button),
    /// Un bouton de souris sans rôle dans l'interface (4, 5…), pour choisir un raccourci.
    OtherButton(i32),
    /// Des crans de molette, positifs vers le haut.
    Wheel(f32),
    /// Une touche appuyée (ou répétée), sous son nom de vanilla.
    Key(String),
    /// Du texte tapé.
    Text(String),
    /// Le contenu du presse-papiers, collé.
    Paste(String),
    /// Les touches de modification tenues.
    Modifiers { shift: bool, ctrl: bool, alt: bool },
}

/// Deux clics à moins de ce délai et de cette distance font un double clic.
const DOUBLE_CLICK_S: f32 = 0.4;
const DOUBLE_CLICK_PX: f32 = 6.0;

/// Les événements reçus entre deux images, et ce qui dure d'une image à l'autre (boutons tenus,
/// dernier clic).
#[derive(Clone, Debug, Default)]
pub struct InputQueue {
    events: Vec<Event>,
    down: Vec<Button>,
    pointer: Option<[f32; 2]>,
    shift: bool,
    ctrl: bool,
    alt: bool,
    time: f32,
    last_click: Option<(f32, [f32; 2])>,
}

impl InputQueue {
    pub fn push(&mut self, event: Event) {
        // Plus de quelques centaines d'événements entre deux images : l'écran ne dessine plus
        // (fenêtre réduite) ; on garde les derniers.
        if self.events.len() >= 512 {
            self.events.drain(..256);
        }
        self.events.push(event);
    }

    /// Les modificateurs au format de GLFW (Maj 1, Ctrl 2, Alt 4), ceux que donne le jeu.
    pub fn push_glfw_modifiers(&mut self, bits: u32) {
        self.push(Event::Modifiers { shift: bits & 1 != 0, ctrl: bits & 2 != 0, alt: bits & 4 != 0 });
    }

    /// Ctrl est-il tenu (d'après les derniers événements) ?
    pub fn ctrl(&self) -> bool {
        self.events.iter().rev().find_map(|e| if let Event::Modifiers { ctrl, .. } = e { Some(*ctrl) } else { None }).unwrap_or(self.ctrl)
    }

    /// Un bouton est-il tenu ?
    pub fn is_down(&self, button: Button) -> bool {
        self.down.contains(&button)
    }

    /// L'entrée de l'image : tout ce qui est arrivé depuis la précédente. `pointer` remplace la
    /// position connue quand l'hôte la lit au moment du dessin (le jeu la donne avec l'écran).
    pub fn frame(&mut self, pointer: Option<[f32; 2]>, dt: f32) -> Input {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.time += dt;
        let mut input = Input { dt, ..Input::default() };
        for event in std::mem::take(&mut self.events) {
            match event {
                Event::Pointer(p) => self.pointer = Some(p),
                Event::PointerLeft => self.pointer = None,
                Event::Press(b) => {
                    if !self.down.contains(&b) {
                        self.down.push(b);
                    }
                    input.pressed.push(b);
                    input.raw.push(match b {
                        Button::Primary => "key.mouse.left".into(),
                        Button::Secondary => "key.mouse.right".into(),
                        Button::Middle => "key.mouse.middle".into(),
                    });
                    if b == Button::Primary
                        && let Some(at) = self.pointer
                    {
                        let double = self.last_click.is_some_and(|(t, p)| self.time - t <= DOUBLE_CLICK_S && (p[0] - at[0]).abs() <= DOUBLE_CLICK_PX && (p[1] - at[1]).abs() <= DOUBLE_CLICK_PX);
                        input.double_click |= double;
                        // Un triple clic ne fait pas deux doubles.
                        self.last_click = if double { None } else { Some((self.time, at)) };
                    }
                }
                Event::Release(b) => {
                    self.down.retain(|d| *d != b);
                    input.released.push(b);
                }
                Event::OtherButton(n) => input.raw.push(format!("key.mouse.{}", n + 1)),
                Event::Wheel(w) => input.wheel += w,
                Event::Key(name) => {
                    if let Some(key) = key_from_name(&name, self.ctrl) {
                        input.keys.push(key);
                    }
                    input.raw.push(name);
                }
                Event::Text(t) => input.typed.push_str(&t),
                Event::Paste(t) => input.paste = Some(t),
                Event::Modifiers { shift, ctrl, alt } => {
                    self.shift = shift;
                    self.ctrl = ctrl;
                    self.alt = alt;
                }
            }
        }
        if let Some(p) = pointer {
            self.pointer = Some(p);
        }
        input.pointer = self.pointer;
        input.down = self.down.clone();
        input.shift = self.shift;
        input.ctrl = self.ctrl;
        input.alt = self.alt;
        input
    }

    /// Oublie ce qui est tenu (l'écran s'est fermé : le relâché n'arrivera pas).
    pub fn reset(&mut self) {
        self.events.clear();
        self.down.clear();
        self.last_click = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_fronts_et_ce_qui_est_tenu() {
        let mut q = InputQueue::default();
        q.push(Event::Pointer([10.0, 10.0]));
        q.push(Event::Press(Button::Primary));
        let a = q.frame(None, 0.016);
        assert!(a.was_pressed(Button::Primary) && a.is_down(Button::Primary) && !a.clicked());
        let b = q.frame(Some([12.0, 10.0]), 0.016);
        assert!(!b.was_pressed(Button::Primary) && b.is_down(Button::Primary), "tenu, sans nouveau front");
        assert_eq!(b.pointer, Some([12.0, 10.0]));
        q.push(Event::Release(Button::Primary));
        let c = q.frame(None, 0.016);
        assert!(c.clicked() && !c.is_down(Button::Primary));
    }

    #[test]
    fn appui_et_relache_dans_la_meme_image() {
        let mut q = InputQueue::default();
        q.push(Event::Pointer([1.0, 1.0]));
        q.push(Event::Press(Button::Primary));
        q.push(Event::Release(Button::Primary));
        let a = q.frame(None, 0.016);
        assert!(a.was_pressed(Button::Primary) && a.clicked() && !a.is_down(Button::Primary));
    }

    #[test]
    fn double_clic_et_pas_de_triple() {
        let mut q = InputQueue::default();
        q.push(Event::Pointer([5.0, 5.0]));
        for _ in 0..2 {
            q.push(Event::Press(Button::Primary));
            q.push(Event::Release(Button::Primary));
        }
        assert!(q.frame(None, 0.1).double_click);
        q.push(Event::Press(Button::Primary));
        assert!(!q.frame(None, 0.1).double_click, "le troisième repart de zéro");
        q.push(Event::Press(Button::Primary));
        assert!(!q.frame(None, 1.0).double_click, "trop tard");
    }

    #[test]
    fn les_touches_et_les_raccourcis() {
        let mut q = InputQueue::default();
        q.push_glfw_modifiers(2);
        q.push(Event::Key("key.keyboard.c".into()));
        q.push(Event::Key("key.keyboard.left".into()));
        q.push(Event::Text("é".into()));
        let a = q.frame(None, 0.0);
        assert_eq!(a.keys, vec![Key::Copy, Key::Left]);
        assert_eq!(a.raw, vec!["key.keyboard.c".to_string(), "key.keyboard.left".to_string()]);
        assert!(a.ctrl && a.typed == "é");
        assert_eq!(key_from_name("key.keyboard.c", false), None);
        assert_eq!(key_label("key.keyboard.right.shift"), "Maj droite");
        assert_eq!(key_label("key.keyboard.f"), "F");
        assert_eq!(key_label("key.mouse.4"), "Souris 4");
    }
}
