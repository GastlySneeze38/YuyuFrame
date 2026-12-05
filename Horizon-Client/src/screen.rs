//! L'écran du client, ouvert par sa touche. Pour l'instant la page de démonstration de la
//! bibliothèque graphique (feuille de route, phase 2.3, page Quads) : la même que dans l'aperçu
//! hors jeu, dessinée par le GPU quand la porte est ouverte, sinon par le moteur de repli.
//!
//! C'est un écran de mod d'Horizon (`mod_screen_open`) : le jeu libère la souris, lui donne les
//! entrées, et Échap le ferme de lui-même.

use std::sync::OnceLock;
use std::time::Instant;

use mod_api::DrawContext;
use yuyu_graphics::{fallback, Color, Fill, Quad, Rect, Scene};

use crate::canvas::DrawCanvas;
use crate::gpu;

/// L'identifiant de l'écran : celui du mod, seul écran de mod qu'il ouvre.
pub const ID: &str = "yuyuframe";

/// La touche déclarée dans les commandes du jeu.
pub const KEY_ID: &str = "menu";
/// Maj droite, comme le menu de l'agent Java.
pub const DEFAULT_KEY: &str = "key.keyboard.right.shift";

/// Le temps de la page (le curseur qui bouge), depuis la première image.
fn time() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32()
}

/// Dessine l'écran sur toute la fenêtre.
pub fn draw(draw: &mut dyn DrawContext) {
    let size = draw.size();
    let mut page = Scene::default();
    yuyu_graphics::demo::quads_page(&mut page, size, time());
    // Le voile fait partie de la scène : dessiné par le `DrawContext`, il passerait par-dessus le
    // GPU (la porte dessine sous les écrans du jeu).
    let mut scene = Scene::new(size);
    scene.push(Quad::new(Rect::new(0.0, 0.0, size[0], size[1]), Fill::Solid(Color::argb(0x8C00_0000))));
    scene.extend(&page);
    let engine = match gpu::offer(scene) {
        None => "GPU",
        Some(scene) => {
            fallback::paint(&scene, &mut DrawCanvas(draw));
            "repli"
        }
    };
    // Le texte, toujours par le jeu, par-dessus : même place que la barre de titre de la page.
    let pw = (size[0] - 40.0).min(420.0);
    let ph = (size[1] - 40.0).min(250.0);
    let (px, py) = ((size[0] - pw) / 2.0, (size[1] - ph) / 2.0);
    centered(draw, "YuyuFrame — bibliothèque graphique", px, py + 7.0, pw, 0xFFFF_FFFF);
    let door = gpu::DOOR.unwrap_or("aucune");
    let footer = format!("Moteur : {engine} · porte : {door} · Échap pour fermer");
    centered(draw, &footer, px, py + ph - 16.0, pw, 0xFF8A_8698);
}

fn centered(draw: &mut dyn DrawContext, text: &str, x: f32, y: f32, w: f32, argb: u32) {
    let tw = draw.text_width(text);
    draw.text(text, [(x + (w - tw) / 2.0).floor(), y], argb, true);
}
