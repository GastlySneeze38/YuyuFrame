//! Le curseur numérique (`UiSlider`) : piste, remplissage d'accent, bouton rond, et la valeur lue
//! à droite (pour ne pas avoir à deviner la position exacte). Le glissement continue quand le
//! pointeur sort du composant ; les flèches le règlent au clavier quand il a le focus.

use crate::{Face, Fill, Quad, Rect};

use crate::ui::context::{id_with, Id, Response, Ui};
use crate::ui::input::Key;
use crate::ui::theme::Text;
use crate::ui::widgets::grow;
use crate::ui::widgets::label::{self, Align};
use crate::ui::widgets::surface::focus_ring;

/// Un curseur de `min` à `max` par pas de `step` (0 = continu) dans `rect` ; `changed` dit si la
/// valeur a bougé pendant cette image.
pub fn slider(ui: &mut Ui<'_>, id: Id, rect: Rect, value: &mut f32, min: f32, max: f32, step: f32) -> Response {
    let theme = ui.theme;
    let p = theme.palette;
    ui.focusable(id);
    let readout_w = theme.px(44.0);
    let track_w = (rect.w - readout_w).max(rect.h);
    let track_rect = Rect::new(rect.x, rect.y, track_w, rect.h);
    let mut r = ui.interact(id, track_rect);
    let span = (max - min).max(f32::EPSILON);
    let before = *value;
    let knob_r = theme.px(8.0).min(rect.h / 2.0);
    let usable = (track_w - 2.0 * knob_r).max(1.0);
    if r.held
        && let Some(at) = ui.input.pointer
    {
        let t = ((at[0] - rect.x - knob_r) / usable).clamp(0.0, 1.0);
        *value = snap(min + t * span, min, max, step);
    }
    if r.focused {
        let unit = if step > 0.0 { step } else { span / 100.0 };
        if ui.input.take_key(Key::Left) || ui.input.take_key(Key::Down) {
            *value = snap(*value - unit, min, max, step);
        }
        if ui.input.take_key(Key::Right) || ui.input.take_key(Key::Up) {
            *value = snap(*value + unit, min, max, step);
        }
        if ui.input.take_key(Key::Home) {
            *value = min;
        }
        if ui.input.take_key(Key::End) {
            *value = max;
        }
    }
    r.changed = *value != before;
    let drag = ui.animate(id_with(id, 1), if r.held { 1.0 } else { 0.0 }, theme.motion.press);
    let t = ((*value - min) / span).clamp(0.0, 1.0);
    let cy = rect.y + rect.h / 2.0;
    let th = theme.px(5.0);
    ui.scene.push(Quad::new(Rect::new(rect.x, cy - th / 2.0, track_w, th), Fill::Solid(p.track_off)).radius(th / 2.0));
    let kx = rect.x + knob_r + t * usable;
    let fill = p.accent.mix(p.accent_light(), r.hover.max(drag));
    ui.scene.push(Quad::new(Rect::new(rect.x, cy - th / 2.0, kx - rect.x, th), Fill::Solid(fill)).radius(th / 2.0));
    let hover = r.hover.max(drag);
    if hover > 0.01 && theme.effects.hover_glow {
        let halo = knob_r + theme.px(5.0) * r.hover + theme.px(3.0) * drag;
        ui.scene.push(Quad::new(Rect::new(kx - halo, cy - halo, 2.0 * halo, 2.0 * halo), Fill::Solid(p.accent.with_alpha(0.18 * r.hover + 0.12 * drag))).radius(halo));
    }
    let k = Rect::new(kx - knob_r, cy - knob_r, 2.0 * knob_r, 2.0 * knob_r);
    ui.scene.push(Quad::new(k, Fill::Solid(p.text_primary)).radius(knob_r).shadow(theme.shadow(p.shadow_soft, 1.0, 3.0)));
    let shown = format_value(*value, step);
    let color = p.text_secondary.mix(p.accent_light(), drag);
    label::line(ui, Rect::new(rect.x + track_w, rect.y, readout_w, rect.h), &shown, theme.text(Text::Value, Face::Body).tabular(), color, Align::Right);
    if r.focused {
        focus_ring(ui, grow(k, theme.px(1.0)), knob_r);
    }
    r
}

/// La valeur ramenée au pas et aux bornes.
pub fn snap(v: f32, min: f32, max: f32, step: f32) -> f32 {
    let v = if step > 0.0 { min + ((v - min) / step).round() * step } else { v };
    v.clamp(min.min(max), max.max(min))
}

/// Entier si le pas l'est, sinon une ou deux décimales, virgule décimale.
pub fn format_value(v: f32, step: f32) -> String {
    let s = if step >= 1.0 || step == 0.0 && v.fract() == 0.0 {
        format!("{v:.0}")
    } else if step >= 0.1 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    };
    s.replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_pas_et_les_bornes() {
        assert_eq!(snap(0.37, 0.0, 1.0, 0.25), 0.25);
        assert_eq!(snap(7.0, 0.0, 5.0, 1.0), 5.0);
        assert_eq!(snap(-1.0, 0.0, 5.0, 0.0), 0.0);
        assert_eq!(format_value(3.0, 1.0), "3");
        assert_eq!(format_value(0.5, 0.1), "0,5");
        assert_eq!(format_value(0.25, 0.05), "0,25");
    }
}
