//! Le panneau titré (`UiPanel`) qui regroupe des réglages liés, et le séparateur
//! (`DividerWidget`).

use crate::{Face, Fill, Quad, Rect};

use crate::ui::context::Ui;
use crate::ui::theme::{space, Text};
use crate::ui::widgets::surface::Surface;

/// Un panneau de verre avec son titre ; rend le rectangle du contenu, sous le titre.
pub fn panel(ui: &mut Ui<'_>, rect: Rect, title: &str) -> Rect {
    let theme = ui.theme;
    let p = theme.palette;
    Surface::panel(theme).draw(ui, rect);
    let pad = theme.space(space::S14);
    let mut top = rect.y + pad;
    if !title.is_empty() {
        let style = theme.text(Text::Heading, Face::Strong).max_lines(1);
        let laid = ui.text(title, &style, Some((rect.w - 2.0 * pad).max(1.0)));
        ui.scene.push_text([rect.x + pad, top], &laid, p.text_primary);
        top += laid.size[1] + theme.space(space::S8);
    }
    Rect::new(rect.x + pad, top, (rect.w - 2.0 * pad).max(0.0), (rect.y + rect.h - pad - top).max(0.0))
}

/// Un trait horizontal d'un pixel de l'écran, à la hauteur `y`, de `x` sur `w`.
pub fn divider(ui: &mut Ui<'_>, x: f32, y: f32, w: f32) {
    let theme = ui.theme;
    ui.scene.push(Quad::new(Rect::new(x, y, w, theme.hairline()), Fill::Solid(theme.palette.divider_strong)));
}
