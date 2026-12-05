//! L'écran du client, ouvert par sa touche (feuille de route, phase 1.5). Pour l'instant un cadre
//! et un texte dessinés par le `DrawContext` d'Horizon : la bibliothèque graphique le remplacera
//! (phase 2).
//!
//! C'est un écran de mod d'Horizon (`mod_screen_open`) : le jeu libère la souris, lui donne les
//! entrées, et Échap le ferme de lui-même.

use mod_api::DrawContext;

/// L'identifiant de l'écran : celui du mod, seul écran de mod qu'il ouvre.
pub const ID: &str = "yuyuframe";

/// La touche déclarée dans les commandes du jeu.
pub const KEY_ID: &str = "menu";
/// Maj droite, comme le menu de l'agent Java.
pub const DEFAULT_KEY: &str = "key.keyboard.right.shift";

/// Dessine l'écran sur toute la fenêtre.
pub fn draw(draw: &mut dyn DrawContext) {
    let [width, height] = draw.size();
    let (w, h) = (260.0_f32.min(width - 20.0), 90.0_f32);
    let (x, y) = (((width - w) / 2.0).floor(), ((height - h) / 2.0).floor());
    // Voile, panneau, liseré violet en haut.
    draw.fill([0.0, 0.0, width, height], 0x8C00_0000);
    draw.fill([x, y, w, h], 0xF018_1622);
    draw.fill([x, y, w, 2.0], 0xFF8B_5CF6);
    centered(draw, "YuyuFrame", x, y + 24.0, w, 0xFFFF_FFFF);
    centered(draw, "Client Horizon — phase 1", x, y + 44.0, w, 0xFFB8_B4C8);
    centered(draw, "Échap pour fermer", x, y + 66.0, w, 0xFF8A_8698);
}

fn centered(draw: &mut dyn DrawContext, text: &str, x: f32, y: f32, w: f32, argb: u32) {
    let tw = draw.text_width(text);
    draw.text(text, [(x + (w - tw) / 2.0).floor(), y], argb, true);
}
