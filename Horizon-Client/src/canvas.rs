//! Le moteur de repli de la bibliothèque graphique branché sur le `DrawContext` du jeu : ce que
//! le jeu sait dessiner, en pixels d'interface.

use mod_api::DrawContext;
use yuyu_graphics::fallback::Canvas;

pub struct DrawCanvas<'a>(pub &'a mut dyn DrawContext);

impl Canvas for DrawCanvas<'_> {
    fn fill(&mut self, rect: [f32; 4], argb: u32) {
        self.0.fill(rect, argb);
    }

    fn quad(&mut self, points: [[f32; 2]; 4], argb: u32) {
        self.0.quad(points, argb);
    }

    fn fill_gradient(&mut self, rect: [f32; 4], top: u32, bottom: u32) {
        self.0.fill_gradient(rect, top, bottom);
    }
}
