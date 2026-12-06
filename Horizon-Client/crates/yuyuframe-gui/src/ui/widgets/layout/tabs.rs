//! Les onglets, deux formes :
//!
//! - [`tabs`] : une barre de pastilles, l'indicateur d'accent qui **glisse** d'un onglet à l'autre
//!   (position et largeur animées), le libellé qui s'éclaircit au survol ;
//! - [`nav_item`] (`UiTabItem`) : une ligne d'une colonne de navigation, fond d'accent et liseré
//!   quand elle est active, éclaircie au survol, libellé qui glisse un peu à droite.

use crate::{Face, Fill, Quad, Rect, TextStyle};

use crate::ui::context::{id_with, Id, Response, Ui};
use crate::ui::input::Key;
use crate::ui::theme::{space, Radius, Text};
use crate::ui::widgets::fade;
use crate::ui::widgets::label::{self, Align};
use crate::ui::widgets::surface::focus_ring;

/// La largeur de chaque onglet de la barre (libellé et marges), pour placer la barre.
pub fn widths(ui: &mut Ui<'_>, labels: &[&str], style: TextStyle) -> Vec<f32> {
    let pad = ui.theme.space(space::S12);
    labels.iter().map(|l| label::width(ui, l, style) + 2.0 * pad).collect()
}

/// Une barre d'onglets commençant en `at`, de hauteur `height` ; `changed` dit si `selected` a
/// changé (clic, ou ←/→ quand la barre a le focus). Rend aussi le rectangle de la barre.
pub fn tabs(ui: &mut Ui<'_>, id: Id, at: [f32; 2], height: f32, labels: &[&str], selected: &mut usize) -> (Response, Rect) {
    let theme = ui.theme;
    let p = theme.palette;
    let style = theme.text(Text::Button, Face::Strong);
    let gap = theme.space(space::S3);
    let w = widths(ui, labels, style);
    let total: f32 = w.iter().sum::<f32>() + gap * labels.len().saturating_sub(1) as f32;
    let bar = Rect::new(at[0], at[1], total, height);
    ui.focusable(id);
    let mut r = ui.interact(id, Rect::new(0.0, 0.0, 0.0, 0.0));
    r.rect = bar;
    let before = *selected;
    let n = labels.len();
    if r.focused && n > 0 {
        if ui.input.take_key(Key::Right) {
            *selected = (*selected + 1) % n;
        }
        if ui.input.take_key(Key::Left) {
            *selected = (*selected + n - 1) % n;
        }
    }
    let mut rects = Vec::with_capacity(n);
    let mut x = at[0];
    for (i, width) in w.iter().enumerate() {
        let rect = Rect::new(x, at[1], *width, height);
        let tr = ui.interact(id_with(id, i as u64 + 1), rect);
        if tr.clicked {
            *selected = i;
        }
        rects.push((rect, tr));
        x += width + gap;
    }
    r.changed = *selected != before;
    // Les fonds au repos, puis l'indicateur qui glisse, puis les libellés.
    for (rect, tr) in &rects {
        ui.scene.push(Quad::new(*rect, Fill::Solid(p.panel_bg_alt.mix(p.card_hover, tr.hover))).radius(height / 2.0));
    }
    if let Some((target, _)) = rects.get(*selected) {
        let ix = ui.animate(id_with(id, 1000), target.x, theme.motion.unfold);
        let iw = ui.animate(id_with(id, 1001), target.w, theme.motion.unfold);
        let fill = Fill::Linear { angle: 0.0, stops: vec![(0.0, p.accent), (1.0, p.accent_light())] };
        let ind = Rect::new(ix, at[1], iw, height);
        let mut quad = Quad::new(ind, fill).radius(height / 2.0);
        if theme.effects.hover_glow {
            quad = quad.shadow(theme.shadow(p.accent.with_alpha(0.35), 2.0, 8.0));
        }
        ui.scene.push(quad);
        if r.focused {
            focus_ring(ui, ind, height / 2.0);
        }
    }
    for (i, ((rect, tr), l)) in rects.iter().zip(labels).enumerate() {
        let active = i == *selected;
        let color = if active { p.text_on_accent } else { p.text_muted.mix(p.text_primary, tr.hover) };
        let lift = tr.press * theme.px(0.5);
        label::line(ui, Rect::new(rect.x, rect.y + lift, rect.w, rect.h), l, style, color, Align::Center);
    }
    (r, bar)
}

/// Une ligne de navigation (colonne d'onglets) dans `rect`.
pub fn nav_item(ui: &mut Ui<'_>, id: Id, rect: Rect, label: &str, active: bool) -> Response {
    let theme = ui.theme;
    let p = theme.palette;
    ui.focusable(id);
    let mut r = ui.interact(id, rect);
    if r.focused && ui.input.take_key(Key::Enter) {
        r.clicked = true;
    }
    let on = ui.animate(id_with(id, 1), if active { 1.0 } else { 0.0 }, theme.motion.unfold);
    let rr = theme.radius(Radius::Sm);
    if on > 0.01 {
        ui.scene.push(Quad::new(rect, Fill::Solid(fade(p.sidebar_active, on))).radius(rr));
        let bar_h = rect.h * 0.55 * on;
        let bw = theme.px(3.0);
        ui.scene.push(Quad::new(Rect::new(rect.x, rect.y + (rect.h - bar_h) / 2.0, bw, bar_h), Fill::Solid(p.accent_light())).radius(bw / 2.0));
    }
    if !active {
        ui.scene.push(Quad::new(rect, Fill::Solid(fade(p.sidebar_hover, r.hover))).radius(rr));
    }
    let pad = theme.space(space::S12) + theme.space(space::S2) * r.hover;
    let color = p.text_secondary.mix(p.text_primary, r.hover.max(on));
    label::line(ui, Rect::new(rect.x + pad, rect.y, rect.w - pad - theme.space(space::S8), rect.h), label, theme.text(Text::Item, Face::Body), color, Align::Left);
    if r.focused {
        focus_ring(ui, rect, rr);
    }
    r
}
