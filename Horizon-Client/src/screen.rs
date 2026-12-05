//! L'écran du client, ouvert par sa touche. Pour l'instant l'écran de tests de la bibliothèque
//! graphique (feuille de route, phase 2.3 : pages Quads, Scène, Texte, Images, Verre, Échelle, et
//! le compteur de l'image précédente en pied) : le même que dans l'aperçu
//! hors jeu, dessiné par le GPU quand la porte est ouverte, sinon par le moteur de repli. Les
//! flèches (et Tab) changent de page.
//!
//! C'est un écran de mod d'Horizon (`mod_screen_open`) : le jeu libère la souris, lui donne les
//! entrées, et Échap le ferme de lui-même.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::Instant;

use mod_api::DrawContext;
use yuyu_graphics::engine::fallback;
use yuyu_graphics::{Color, Fill, Quad, Rect, Scene};
use yuyu_graphics_demo::{Demo, FrameInfo, Key};

use crate::canvas::DrawCanvas;
use crate::gpu;

/// L'identifiant de l'écran : celui du mod, seul écran de mod qu'il ouvre.
pub const ID: &str = "yuyuframe";

/// La touche déclarée dans les commandes du jeu.
pub const KEY_ID: &str = "menu";
/// Maj droite, comme le menu de l'agent Java.
pub const DEFAULT_KEY: &str = "key.keyboard.right.shift";

/// L'écran de tests et ce qu'il garde d'une image à l'autre (sa page, ses textes mis en forme).
static DEMO: LazyLock<Mutex<Demo>> = LazyLock::new(|| Mutex::new(Demo::new()));

/// L'image précédente est passée par le GPU : ce que dit le pied de l'écran (on ne sait quel moteur
/// dessine l'image en cours qu'après l'avoir proposée à la porte).
static LAST_GPU: AtomicBool = AtomicBool::new(false);

fn demo() -> std::sync::MutexGuard<'static, Demo> {
    DEMO.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Le temps de l'écran (ce qui bouge), depuis la première image.
fn time() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32()
}

/// Une touche pressée pendant que l'écran est ouvert (nom du jeu : `key.keyboard.right`…).
pub fn key(name: &str) {
    let key = match name {
        "key.keyboard.right" | "key.keyboard.tab" => Key::Next,
        "key.keyboard.left" => Key::Previous,
        _ => return,
    };
    demo().key(key);
}

/// Dessine l'écran sur toute la fenêtre.
pub fn draw(draw: &mut dyn DrawContext) {
    let size = draw.size();
    let on_gpu = LAST_GPU.load(Ordering::Relaxed);
    let engine = if on_gpu { "GPU" } else { "repli" };
    let door = format!("{} · Échap pour fermer", gpu::DOOR.unwrap_or("aucune"));
    let info = FrameInfo { engine, door: &door, stats: if on_gpu { gpu::last_stats() } else { None } };

    // Le voile fait partie de la scène : dessiné par le `DrawContext`, il passerait par-dessus le
    // GPU (la porte dessine sous les écrans du jeu). Le verre, lui, ne voit que le jeu derrière.
    let mut scene = Scene::new(size);
    scene.push(Quad::new(Rect::new(0.0, 0.0, size[0], size[1]), Fill::Solid(Color::argb(0x8C00_0000))));
    demo().draw(&mut scene, size, time(), &info);
    match gpu::offer(scene) {
        None => LAST_GPU.store(true, Ordering::Relaxed),
        Some(scene) => {
            LAST_GPU.store(false, Ordering::Relaxed);
            fallback::paint(&scene, &mut DrawCanvas(draw));
        }
    }
}
