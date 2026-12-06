//! La case à cocher : une petite surface, la coche tracée qui apparaît, un libellé à droite qu'on
//! peut cliquer aussi.

use crate::{Face, Fill, Quad, Rect};

use crate::ui::context::{Id, Response, Ui};
use crate::ui::input::Key;
use crate::ui::theme::{space, Radius, Text};
use crate::ui::widgets::icons::{self, Icon};
use crate::ui::widgets::label::{self, Align};
use crate::ui::widgets::surface::focus_ring;
use crate::ui::widgets::{fade, grow};

/// Une case dans `rect` (la case est un carré de la hauteur du rectangle, le libellé occupe le
/// reste).
pub fn checkbox(ui: &mut Ui<'_>, id: Id, rect: Rect, label: &str, value: &mut bool) -> Response {
    let theme = ui.theme;
    let p = theme.palette;
    ui.focusable(id);
    let mut r = ui.interact(id, rect);
    if r.focused && (ui.input.take_key(Key::Enter) || ui.input.typed == " ") {
        r.clicked = true;
        ui.input.typed.clear();
    }
    if r.clicked {
        *value = !*value;
        r.changed = true;
    }
    let t = ui.animate(id, if *value { 1.0 } else { 0.0 }, theme.motion.unfold);
    let side = rect.h.min(theme.px(18.0)).min(rect.w);
    let bx = Rect::new(rect.x, rect.y + (rect.h - side) / 2.0, side, side);
    let b = grow(bx, -side * theme.effects.press_inset * r.press);
    let rr = theme.radius(Radius::Xs) * 2.0;
    let off = p.panel_bg_alt.mix(p.card_hover, r.hover);
    let fill = off.mix(p.accent, t);
    let border = p.glass_border.mix(p.glass_border_hover, r.hover).mix(p.accent_light(), t);
    ui.scene.push(Quad::new(b, Fill::Solid(fill)).radius(rr).border(theme.hairline(), border));
    if t > 0.02 {
        let s = b.w * (0.6 + 0.4 * t);
        let c = Rect::new(b.x + (b.w - s) / 2.0, b.y + (b.h - s) / 2.0, s, s);
        icons::draw(ui.scene, Icon::Check, c, fade(p.text_on_accent, t), (b.w * 0.12).max(theme.hairline()));
    }
    if !label.is_empty() {
        let gap = theme.space(space::S8);
        let lr = Rect::new(bx.x + side + gap, rect.y, (rect.w - side - gap).max(0.0), rect.h);
        let color = p.text_secondary.mix(p.text_primary, r.hover.max(t * 0.5));
        label::line(ui, lr, label, theme.text(Text::Label, Face::Body), color, Align::Left);
    }
    if r.focused {
        focus_ring(ui, bx, rr);
    }
    r
}
