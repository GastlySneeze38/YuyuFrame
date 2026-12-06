//! L'interrupteur (`UiToggle`) : piste arrondie qui passe du gris à l'accent, bouton rond qui
//! glisse, halo au survol si le thème en a. Un clic (ou Entrée, Espace par le texte tapé) le
//! bascule.

use std::f32::consts::FRAC_PI_2;

use crate::{Fill, Quad, Rect};

use crate::ui::context::{Id, Response, Ui};
use crate::ui::input::Key;
use crate::ui::widgets::surface::focus_ring;
use crate::ui::widgets::{fade, grow};

/// La taille d'un interrupteur, en pixels du client Java (44 × 24).
pub const SIZE: [f32; 2] = [44.0, 24.0];

/// Un interrupteur dans `rect` ; `value` est basculé par un clic (`clicked` le dit).
pub fn toggle(ui: &mut Ui<'_>, id: Id, rect: Rect, value: &mut bool) -> Response {
    toggle_with(ui, id, rect, value, true)
}

pub fn toggle_with(ui: &mut Ui<'_>, id: Id, rect: Rect, value: &mut bool, enabled: bool) -> Response {
    let theme = ui.theme;
    let p = theme.palette;
    ui.focusable(id);
    let mut r = ui.interact_with(id, rect, enabled);
    if r.focused && enabled && (ui.input.take_key(Key::Enter) || ui.input.typed == " ") {
        r.clicked = true;
        ui.input.typed.clear();
    }
    if r.clicked {
        *value = !*value;
        r.changed = true;
    }
    let t = ui.animate(id, if *value { 1.0 } else { 0.0 }, theme.motion.unfold);
    let alpha = if enabled { 1.0 } else { 0.5 };
    let h = rect.h;
    let top = if enabled { p.track_off.mix(p.accent_light(), t) } else { p.track_off };
    let bottom = if enabled { p.track_off.mix(p.accent, t) } else { p.track_off };
    let track = Fill::Linear { angle: FRAC_PI_2, stops: vec![(0.0, fade(top, alpha)), (1.0, fade(bottom, alpha))] };
    ui.scene.push(Quad::new(rect, track).radius(h / 2.0));
    let m = theme.px(2.0).max(theme.hairline());
    let d = h - 2.0 * m;
    // À l'appui le bouton s'étire un peu vers où il va.
    let stretch = d * 0.25 * r.press;
    let x = rect.x + m + t * (rect.w - 2.0 * m - d) - stretch * t;
    let knob = Rect::new(x, rect.y + m, d + stretch, d);
    if r.hover > 0.01 && theme.effects.hover_glow {
        let halo = theme.px(4.0) * r.hover;
        ui.scene.push(Quad::new(grow(knob, halo), Fill::Solid(p.accent.with_alpha(0.28 * r.hover * alpha))).radius(d / 2.0 + halo));
    }
    let knob_color = if enabled { p.text_primary } else { p.text_muted };
    ui.scene.push(Quad::new(knob, Fill::Solid(knob_color)).radius(d / 2.0).shadow(theme.shadow(p.shadow_soft, 1.0, 3.0)));
    if r.focused {
        focus_ring(ui, rect, h / 2.0);
    }
    r
}
