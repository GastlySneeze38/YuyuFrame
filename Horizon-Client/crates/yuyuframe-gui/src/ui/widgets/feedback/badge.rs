//! La pastille : un petit texte sur un fond arrondi (« Nouveau », « Bêta », un compteur), et le
//! point de statut d'un ami.

use crate::{Color, Face, Fill, Quad, Rect};

use crate::ui::context::Ui;
use crate::ui::theme::{space, Text};

/// Une pastille commençant en `at` (coin haut-gauche), teinte `color` ; rend son rectangle.
pub fn badge(ui: &mut Ui<'_>, at: [f32; 2], label: &str, color: Color) -> Rect {
    let theme = ui.theme;
    let style = theme.text(Text::Caption, Face::Strong);
    let laid = ui.text(label, &style, None);
    let pad = theme.space(space::S6);
    let h = laid.size[1] + theme.space(space::S3) * 2.0;
    let rect = Rect::new(at[0], at[1], laid.size[0] + 2.0 * pad, h);
    ui.scene.push(Quad::new(rect, Fill::Solid(color.with_alpha(0.18))).radius(h / 2.0).border(theme.hairline(), color.with_alpha(0.55)));
    ui.scene.push_text([rect.x + pad, rect.y + (h - laid.size[1]) / 2.0], &laid, color.mix(theme.palette.text_primary, 0.35));
    rect
}

/// Le point de statut (en ligne, absent…) de centre `center`, cerclé du fond `ring`.
pub fn status_dot(ui: &mut Ui<'_>, center: [f32; 2], radius: f32, color: Color, ring: Color) {
    let theme = ui.theme;
    let w = theme.px(2.0).max(theme.hairline());
    let r = radius + w;
    ui.scene.push(Quad::new(Rect::new(center[0] - r, center[1] - r, 2.0 * r, 2.0 * r), Fill::Solid(ring)).radius(r));
    ui.scene.push(Quad::new(Rect::new(center[0] - radius, center[1] - radius, 2.0 * radius, 2.0 * radius), Fill::Solid(color)).radius(radius));
}
