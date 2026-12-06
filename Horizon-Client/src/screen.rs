//! L'écran du client, ouvert par sa touche. Pour l'instant l'écran de tests de la bibliothèque
//! graphique (feuille de route, phase 2.3 : huit pages dont les composants, et le compteur de
//! l'image précédente en pied) : le même que dans l'aperçu hors jeu, dessiné par le GPU quand la
//! porte est ouverte, sinon par le moteur de repli.
//!
//! C'est un écran de mod d'Horizon (`mod_screen_open`) : le jeu libère la souris et lui donne les
//! entrées. **Les entrées** : les accroches de l'écran (souris, molette, touches, texte tapé)
//! poussent chaque événement dans une file (`yuyuframe_gui::ui::InputQueue`) ; au dessin, la file devient
//! l'entrée de l'image, avec la position du pointeur que le jeu donne à l'écran. Ce qui est sous
//! la souris se lit dans les zones de clic de la scène (`yuyuframe_gui::ui::Ui`).
//!
//! Chaque accroche dit si elle **prend** l'événement (le jeu ne le voit pas) : la souris et la
//! molette toujours ; une touche si l'écran s'en sert (un champ qui a le focus, un raccourci à
//! l'écoute, les touches de l'interface) ; Échap seulement si l'écran en veut (fermer une fenêtre,
//! une liste, rendre le focus) — sinon le jeu ferme l'écran.
//!
//! Le presse-papiers ne s'ouvre que pendant l'événement d'une touche : Ctrl+V le lit à ce
//! moment-là, Ctrl+C et Ctrl+X y mettent la sélection du champ telle que l'image d'avant l'a laissée.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use mod_api::{ClientHost, DrawContext};
use yuyuframe_gui::engine::fallback;
use yuyuframe_gui::{Color, Fill, Quad, Rect, Scene};
use yuyuframe_gui_demo::{Demo, FrameInfo};
use yuyuframe_gui::ui::input::key_from_name;
use yuyuframe_gui::ui::{Button, Event, InputQueue};

use crate::canvas::DrawCanvas;
use crate::gpu;

/// L'identifiant de l'écran : celui du mod, seul écran de mod qu'il ouvre.
pub const ID: &str = "yuyuframe";

/// La touche déclarée dans les commandes du jeu.
pub const KEY_ID: &str = "menu";
/// Maj droite, comme le menu de l'agent Java.
pub const DEFAULT_KEY: &str = "key.keyboard.right.shift";

/// L'écran de tests et ce qu'il garde d'une image à l'autre (sa page, ses textes mis en forme,
/// l'état de ses composants). Il porte le thème de YuyuFrame (les autres s'essaient depuis sa page
/// Composants).
static DEMO: LazyLock<Mutex<Demo>> = LazyLock::new(|| {
    let mut demo = Demo::new();
    demo.set_themes(yuyu_client::theme::choices());
    Mutex::new(demo)
});

/// Les entrées reçues depuis l'image précédente.
static INPUT: LazyLock<Mutex<InputQueue>> = LazyLock::new(|| Mutex::new(InputQueue::default()));

/// L'image précédente est passée par le GPU : ce que dit le pied de l'écran (on ne sait quel moteur
/// dessine l'image en cours qu'après l'avoir proposée à la porte).
static LAST_GPU: AtomicBool = AtomicBool::new(false);

/// L'instant de l'image précédente (le temps écoulé des animations).
static LAST_FRAME: Mutex<Option<Instant>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Le temps de l'écran (ce qui bouge), depuis la première image.
fn time() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32()
}

/// Un bouton de souris enfoncé sur l'écran (index GLFW, modificateurs GLFW). Toujours pris.
pub fn mouse_pressed(button: i32, modifiers: u32) {
    let mut q = lock(&INPUT);
    q.push_glfw_modifiers(modifiers);
    match Button::from_glfw(button) {
        Some(b) => q.push(Event::Press(b)),
        None => q.push(Event::OtherButton(button)),
    }
}

/// Un bouton relâché. Toujours pris.
pub fn mouse_released(button: i32, modifiers: u32) {
    let mut q = lock(&INPUT);
    q.push_glfw_modifiers(modifiers);
    if let Some(b) = Button::from_glfw(button) {
        q.push(Event::Release(b));
    }
}

/// La molette (crans, positifs vers le haut). Toujours prise.
pub fn scrolled(y: f64) {
    if y.is_finite() && y != 0.0 {
        lock(&INPUT).push(Event::Wheel(y as f32));
    }
}

/// Une touche appuyée (nom de vanilla : `key.keyboard.right`…). Rend vrai si l'écran la prend.
pub fn key(host: &dyn ClientHost, name: &str, modifiers: u32) -> bool {
    let ctrl = modifiers & 2 != 0;
    let (wants_escape, capturing, typing, selection) = {
        let demo = lock(&DEMO);
        (demo.wants_escape(), demo.capturing_keys(), demo.typing(), demo.selection().map(str::to_string))
    };
    let escape = name == "key.keyboard.escape";
    if escape && !wants_escape {
        // Rien d'ouvert dans l'écran : Échap est au jeu, qui ferme l'écran.
        return false;
    }
    let mut q = lock(&INPUT);
    q.push_glfw_modifiers(modifiers);
    if ctrl && typing {
        match name {
            "key.keyboard.v" => {
                if let Some(text) = host.clipboard_text() {
                    q.push(Event::Paste(text));
                }
            }
            "key.keyboard.c" | "key.keyboard.x" => {
                if let Some(text) = selection.filter(|s| !s.is_empty()) {
                    let _ = host.set_clipboard_text(&text);
                }
            }
            _ => {}
        }
    }
    q.push(Event::Key(name.to_string()));
    // Prise si l'écran s'en sert ; sinon le jeu la voit aussi (la touche du menu, les touches de
    // capture d'écran sont passées avant nous de toute façon).
    escape || capturing || typing || key_from_name(name, ctrl).is_some()
}

/// Un caractère tapé. Pris seulement si un champ a le focus.
pub fn typed(c: char) -> bool {
    let typing = lock(&DEMO).typing();
    if typing && !c.is_control() {
        lock(&INPUT).push(Event::Text(c.to_string()));
    }
    typing
}

/// L'écran s'est fermé : rien de ce qui était enfoncé ne compte plus.
pub fn closed() {
    lock(&INPUT).reset();
    lock(&DEMO).reset_input();
    *lock(&LAST_FRAME) = None;
}

/// Dessine l'écran sur toute la fenêtre. `pointer` : la souris en pixels d'interface, telle que le
/// jeu la donne à l'écran ; `gui_scale` : pixels de l'écran par pixel d'interface.
pub fn draw(draw: &mut dyn DrawContext, pointer: [f32; 2], gui_scale: f32) {
    let size = draw.size();
    let on_gpu = LAST_GPU.load(Ordering::Relaxed);
    let engine = if on_gpu { "GPU" } else { "repli" };
    let door = format!("{} · Échap pour fermer", gpu::DOOR.unwrap_or("aucune"));
    let info = FrameInfo { engine, door: &door, stats: if on_gpu { gpu::last_stats() } else { None }, gui_scale };
    let dt = {
        let mut last = lock(&LAST_FRAME);
        let now = Instant::now();
        let dt = last.map_or(0.0, |l| now.duration_since(l).as_secs_f32());
        *last = Some(now);
        dt
    };
    let input = lock(&INPUT).frame(Some(pointer), dt);

    // Le voile fait partie de la scène : dessiné par le `DrawContext`, il passerait par-dessus le
    // GPU (la porte dessine sous les écrans du jeu). Le verre, lui, ne voit que le jeu derrière.
    let mut scene = Scene::new(size);
    scene.push(Quad::new(Rect::new(0.0, 0.0, size[0], size[1]), Fill::Solid(Color::argb(0x8C00_0000))));
    lock(&DEMO).draw(&mut scene, size, time(), &info, input);
    match gpu::offer(scene) {
        None => LAST_GPU.store(true, Ordering::Relaxed),
        Some(scene) => {
            LAST_GPU.store(false, Ordering::Relaxed);
            fallback::paint(&scene, &mut DrawCanvas(draw));
        }
    }
}
