//! Le moteur de repli de la bibliothèque graphique branché sur le `DrawContext` du jeu : ce que
//! le jeu sait dessiner, en pixels d'interface.

use mod_api::DrawContext;
use yuyuframe_gui::engine::fallback::Canvas;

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

    fn text(&mut self, text: &str, at: [f32; 2], argb: u32) {
        self.0.text(text, at, argb, false);
    }

    fn text_width(&mut self, text: &str) -> f32 {
        self.0.text_width(text)
    }

    fn push_clip(&mut self, rect: [f32; 4]) {
        // Refusé seulement pour un rectangle non fini ou une 65e découpe : rien à faire de plus.
        let _ = self.0.push_clip(rect);
    }

    fn pop_clip(&mut self) {
        let _ = self.0.pop_clip();
    }
}
