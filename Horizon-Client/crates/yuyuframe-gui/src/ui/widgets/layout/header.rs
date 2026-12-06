//! La barre de titre commune à tous les écrans (`UiScreenHeader`) : retour à gauche, titre, croix à
//! droite. Partout au même endroit, à la même taille — la main cherche le retour au même endroit
//! d'un écran à l'autre. Le titre est posé sur le décor, avec une ombre : lisible sur un ciel clair.

use crate::{Face, Rect};

use crate::ui::context::{id_with, Id, Ui};
use crate::ui::theme::{space, Text};
use crate::ui::widgets::icon_button::{close_button, icon_button};
use crate::ui::widgets::icons::Icon;

/// Ce qui a été cliqué dans la barre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeaderResponse {
    pub back: bool,
    pub close: bool,
}

/// La barre dans `rect` ; `back` dit s'il y a un retour (pas sur l'écran racine).
pub fn header(ui: &mut Ui<'_>, id: Id, rect: Rect, title: &str, back: bool) -> HeaderResponse {
    let theme = ui.theme;
    let p = theme.palette;
    let side = rect.h.min(theme.px(30.0));
    let y = rect.y + (rect.h - side) / 2.0;
    let mut out = HeaderResponse::default();
    let mut x = rect.x;
    if back {
        out.back = icon_button(ui, id_with(id, 1), Rect::new(x, y, side, side), Icon::Back, "Retour").clicked;
        x += side + theme.space(space::S10);
    }
    out.close = close_button(ui, id_with(id, 2), Rect::new(rect.x + rect.w - side, y, side, side)).clicked;
    let style = theme.text(Text::Title, Face::Display).max_lines(1);
    let laid = ui.text(title, &style, Some((rect.x + rect.w - side - theme.space(space::S10) - x).max(1.0)));
    let ty = rect.y + (rect.h - laid.size[1]) / 2.0;
    let s = theme.px(1.0).max(theme.hairline());
    ui.scene.push_text_shadowed([x, ty], &laid, p.text_primary, p.text_shadow, [s, s]);
    out
}
