//! Bouton carré de verre portant une icône (`UiIconButton`) : retour, fermeture, aide. Au survol il
//! **grandit** un peu (un changement de couleur passait inaperçu sur du verre) et s'éclaircit. La
//! croix de fermeture (`UiCloseButton`) n'est pas destructrice : elle s'éclaircit, elle ne rougit
//! pas.

use yuyu_graphics::Rect;

use crate::context::{Id, Response, Ui};
use crate::input::Key;
use crate::theme::radius;
use crate::widgets::icons::{self, Icon};
use crate::widgets::surface::{focus_ring, Surface};
use crate::widgets::{fade, grow};

/// Un bouton à icône dans `rect` ; `tip` est sa bulle d'aide (un bouton sans texte en a besoin).
pub fn icon_button(ui: &mut Ui<'_>, id: Id, rect: Rect, icon: Icon, tip: &str) -> Response {
    let theme = ui.theme;
    let p = theme.palette;
    ui.focusable(id);
    let mut r = ui.interact(id, rect);
    if r.focused && ui.input.take_key(Key::Enter) {
        r.clicked = true;
    }
    let grown = grow(rect, rect.w.min(rect.h) * (0.08 * r.hover - 0.05 * r.press));
    let fill = p.panel_bg_alt.mix(p.card_hover, r.hover);
    let border = p.glass_border.mix(p.glass_border_hover, r.hover);
    Surface::field(fill).border(border).radius(radius::SM).draw(ui, grown);
    let color = p.text_secondary.mix(p.text_primary, r.hover);
    let pad = grown.w.min(grown.h) * 0.22;
    let stroke = (grown.w.min(grown.h) * 0.09).max(theme.hairline());
    icons::draw(ui.scene, icon, grow(grown, -pad), fade(color, 0.9 + 0.1 * r.hover), stroke);
    if !tip.is_empty() {
        ui.tooltip(id, tip);
    }
    if r.focused {
        focus_ring(ui, grown, theme.px(radius::SM));
    }
    r
}

/// La croix de fermeture d'un écran.
pub fn close_button(ui: &mut Ui<'_>, id: Id, rect: Rect) -> Response {
    icon_button(ui, id, rect, Icon::Close, "Fermer")
}
