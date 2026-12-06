//! La bulle d'aide du thème (`UiTooltip`) : demandée par un composant survolé assez longtemps
//! ([`crate::ui::Ui::tooltip`]), dessinée **en dernier** par le contexte, par-dessus tout et jamais
//! découpée. En bas à droite du pointeur, basculée de l'autre côté si elle sortirait de l'écran.
//!
//! C'est le dessin par défaut de [`crate::ui::UiState::tooltip_painter`] : un écran peut en donner
//! un autre de même forme ([`crate::ui::context::TooltipPainter`]).

use crate::{Face, Fill, Quad, Rect};

use super::{space, Radius, Text};
use crate::ui::context::Ui;

/// Dessine la bulle `label` près du pointeur `at`.
pub fn paint(ui: &mut Ui<'_>, label: &str, at: [f32; 2]) {
    let theme = ui.theme;
    let p = theme.palette;
    let pad = theme.space(space::S8);
    let style = theme.text(Text::Small, Face::Body);
    let laid = ui.text(label, &style, Some(theme.px(260.0)));
    let w = laid.size[0] + 2.0 * pad;
    let h = laid.size[1] + 2.0 * pad * 0.75;
    let screen = ui.scene.size();
    let off = theme.space(space::S12);
    let mut x = at[0] + off;
    let mut y = at[1] + off;
    if x + w > screen[0] {
        x = (at[0] - off - w).max(0.0);
    }
    if y + h > screen[1] {
        y = (at[1] - off - h).max(0.0);
    }
    let rect = Rect::new(x, y, w, h);
    let shadow = theme.shadow(p.shadow_floating, 4.0, 14.0);
    ui.scene.push(Quad::new(rect, Fill::Solid(p.glass_tint.with_alpha(0.96))).radius(theme.radius(Radius::Sm)).border(theme.hairline(), p.glass_border_hover).shadow(shadow));
    ui.scene.push_text([x + pad, y + pad * 0.75], &laid, p.text_primary);
}
