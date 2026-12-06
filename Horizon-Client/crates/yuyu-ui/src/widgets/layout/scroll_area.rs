//! La zone qui défile (`UiScrollContainer`) : la molette quand le pointeur est dessus (et pas sur
//! une liste par-dessus), arrivée amortie, barre fine qui s'épaissit au survol, qu'on tire ou dont
//! on clique la piste.
//!
//! ```text
//! let area = scroll_area::begin(ui, id, fenêtre, hauteur_du_contenu);
//! … le contenu, décalé de area.offset vers le haut …
//! scroll_area::end(ui, area);
//! ```

use yuyu_graphics::{Fill, Quad, Rect};

use crate::context::{id_with, Id, Ui};
use crate::input::{Button, Input};
use crate::scroll::{Scroll, STEP};
use crate::theme::motion;
use crate::widgets::fade;

/// Une zone ouverte par [`begin`], à refermer par [`end`].
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub id: Id,
    pub viewport: Rect,
    /// Le décalage du contenu, vers le haut.
    pub offset: f32,
}

/// Ouvre la zone : molette, découpe ; rend le décalage à appliquer au contenu.
pub fn begin(ui: &mut Ui<'_>, id: Id, viewport: Rect, content_height: f32) -> Area {
    let theme = ui.theme;
    ui.scene.push_hit(id, viewport);
    let wheel = ui.take_wheel(id);
    let dt = ui.dt();
    let pointer = ui.input.pointer;
    let scroll = ui.memory::<Scroll>(id);
    scroll.set_extent(content_height, viewport.h);
    let view = Input { pointer, wheel, dt, ..Input::default() };
    scroll.input(&view, viewport, Rect::new(0.0, 0.0, 0.0, 0.0), 0.0, theme.px(STEP));
    let offset = scroll.advance(dt);
    ui.scene.push_clip(viewport);
    Area { id, viewport, offset }
}

/// Referme la zone : la barre, par-dessus le contenu.
pub fn end(ui: &mut Ui<'_>, area: Area) {
    let theme = ui.theme;
    let p = theme.palette;
    ui.scene.pop_clip();
    let v = area.viewport;
    let wide = theme.px(8.0);
    let track = Rect::new(v.x + v.w - wide, v.y, wide, v.h);
    let track_id = id_with(area.id, 1);
    let thumb = ui.memory::<Scroll>(area.id).thumb(track, theme.px(24.0));
    let Some(_) = thumb else { return };
    let r = ui.interact(track_id, track);
    let pointer = ui.input.pointer;
    let down = ui.input.down.clone();
    let pressed = if r.pressed { vec![Button::Primary] } else { Vec::new() };
    let scroll = ui.memory::<Scroll>(area.id);
    let view = Input { pointer, pressed, down, ..Input::default() };
    scroll.input(&view, v, track, theme.px(24.0), theme.px(STEP));
    let dragging = scroll.is_dragging();
    let Some(thumb) = scroll.thumb(track, theme.px(24.0)) else { return };
    let thick = ui.animate(id_with(area.id, 2), if r.hovered || dragging { 1.0 } else { 0.0 }, motion::HOVER);
    let w = theme.px(3.0) + theme.px(3.0) * thick;
    let bar = Rect::new(v.x + v.w - w - theme.px(1.5), thumb.y, w, thumb.h);
    let color = p.text_muted.mix(p.text_secondary, thick);
    ui.scene.push(Quad::new(bar, Fill::Solid(fade(color, 0.55 + 0.35 * thick))).radius(w / 2.0));
}

/// Fait défiler la zone pour montrer la tranche `[top, top + height]` du contenu.
pub fn reveal(ui: &mut Ui<'_>, id: Id, top: f32, height: f32) {
    ui.memory::<Scroll>(id).reveal(top, height);
}
