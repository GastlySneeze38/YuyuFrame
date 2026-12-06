//! Le choix d'une couleur (`UiColorPicker`) : un carré saturation × clarté, une barre de teinte,
//! une barre d'opacité sur damier, et la couleur en hexadécimal (`#RRGGBB` ou `#AARRGGBB`) qu'on
//! peut taper. La teinte est gardée à part : un gris garde la teinte d'où il vient.

use std::f32::consts::FRAC_PI_2;

use crate::{Color, Fill, Quad, Rect};

use crate::ui::context::{id_with, Id, Response, Ui};
use crate::ui::theme::{space, Radius};
use crate::ui::widgets::text_field::{text_field, FieldOptions};

/// Ce que le sélecteur garde : la couleur en teinte, saturation, valeur (de 0 à 1).
#[derive(Clone, Debug, Default)]
struct Hsv {
    h: f32,
    s: f32,
    v: f32,
    /// La couleur d'où viennent ces valeurs : si l'écran en donne une autre, on repart d'elle.
    from: Option<u32>,
    hex: String,
}

/// Le sélecteur dans `rect` (environ 1,4 fois plus large que haut) ; `changed` dit si `color`
/// a changé.
pub fn color_picker(ui: &mut Ui<'_>, id: Id, rect: Rect, color: &mut Color) -> Response {
    let theme = ui.theme;
    let p = theme.palette;
    let gap = theme.space(space::S8);
    let field_h = theme.px(26.0);
    let bar_w = theme.px(14.0);
    let side = (rect.h - field_h - gap).min(rect.w - 2.0 * (bar_w + gap)).max(10.0);
    let square = Rect::new(rect.x, rect.y, side, side);
    let hue_bar = Rect::new(square.x + side + gap, rect.y, bar_w, side);
    let alpha_bar = Rect::new(hue_bar.x + bar_w + gap, rect.y, bar_w, side);
    let before = *color;
    let mut hsv = std::mem::take(ui.memory::<Hsv>(id));
    if hsv.from != Some(color.to_argb()) {
        let (h, s, v) = to_hsv(*color);
        // Un gris n'a pas de teinte : on garde la précédente.
        if s > 0.001 && v > 0.001 {
            hsv.h = h;
        }
        hsv.s = s;
        hsv.v = v;
        hsv.hex = to_hex(*color);
    }
    let mut out = ui.interact(id, square);
    let rh = ui.interact(id_with(id, 1), hue_bar);
    let ra = ui.interact(id_with(id, 2), alpha_bar);
    let mut edited = false;
    if let Some(at) = ui.input.pointer {
        if out.held {
            hsv.s = ((at[0] - square.x) / side).clamp(0.0, 1.0);
            hsv.v = 1.0 - ((at[1] - square.y) / side).clamp(0.0, 1.0);
            edited = true;
        }
        if rh.held {
            hsv.h = ((at[1] - hue_bar.y) / side).clamp(0.0, 1.0);
            edited = true;
        }
        if ra.held {
            color.a = 1.0 - ((at[1] - alpha_bar.y) / side).clamp(0.0, 1.0);
            edited = true;
        }
    }
    if edited {
        let a = color.a;
        *color = from_hsv(hsv.h, hsv.s, hsv.v).with_alpha(a);
        hsv.hex = to_hex(*color);
    }
    // Le champ hexadécimal.
    let field = Rect::new(rect.x, rect.y + side + gap, side, field_h);
    let fr = text_field(ui, id_with(id, 3), field, &mut hsv.hex, FieldOptions { placeholder: "#RRGGBB", max_chars: 9 });
    if fr.changed
        && let Some(c) = parse_hex(&hsv.hex)
    {
        *color = c;
        let (h, s, v) = to_hsv(c);
        if s > 0.001 && v > 0.001 {
            hsv.h = h;
        }
        hsv.s = s;
        hsv.v = v;
    }
    hsv.from = Some(color.to_argb());
    out.changed = *color != before;
    let rr = theme.radius(Radius::Xs) * 2.0;
    // Le carré : blanc → teinte de gauche à droite, puis noir de bas en haut.
    let pure = from_hsv(hsv.h, 1.0, 1.0);
    ui.scene.push(Quad::new(square, Fill::Linear { angle: 0.0, stops: vec![(0.0, Color::argb(0xFFFFFFFF)), (1.0, pure)] }).radius(rr));
    ui.scene.push(Quad::new(square, Fill::Linear { angle: FRAC_PI_2, stops: vec![(0.0, Color::TRANSPARENT), (1.0, Color::argb(0xFF000000))] }).radius(rr).border(theme.hairline(), p.glass_border));
    knob(ui, [square.x + hsv.s * side, square.y + (1.0 - hsv.v) * side], from_hsv(hsv.h, hsv.s, hsv.v), out.hover.max(if out.held { 1.0 } else { 0.0 }));
    // La teinte : le tour des couleurs, de haut en bas.
    let stops: Vec<(f32, Color)> = (0..=6).map(|i| (i as f32 / 6.0, from_hsv(i as f32 / 6.0, 1.0, 1.0))).collect();
    ui.scene.push(Quad::new(hue_bar, Fill::Linear { angle: FRAC_PI_2, stops }).radius(bar_w / 2.0).border(theme.hairline(), p.glass_border));
    knob(ui, [hue_bar.x + bar_w / 2.0, hue_bar.y + hsv.h * side], pure, rh.hover.max(if rh.held { 1.0 } else { 0.0 }));
    // L'opacité, sur un damier.
    ui.scene.push_clip_rounded(alpha_bar, bar_w / 2.0);
    let cell = bar_w / 2.0;
    let rows = (side / cell).ceil() as usize;
    for row in 0..rows {
        for col in 0..2 {
            let light = (row + col) % 2 == 0;
            let c = if light { Color::argb(0xFFCCCCCC) } else { Color::argb(0xFF888888) };
            ui.scene.push(Quad::new(Rect::new(alpha_bar.x + col as f32 * cell, alpha_bar.y + row as f32 * cell, cell, cell), Fill::Solid(c)));
        }
    }
    let opaque = color.with_alpha(1.0);
    ui.scene.push(Quad::new(alpha_bar, Fill::Linear { angle: FRAC_PI_2, stops: vec![(0.0, opaque), (1.0, opaque.with_alpha(0.0))] }));
    ui.scene.pop_clip();
    ui.scene.push(Quad::new(alpha_bar, Fill::Solid(Color::TRANSPARENT)).radius(bar_w / 2.0).border(theme.hairline(), p.glass_border));
    knob(ui, [alpha_bar.x + bar_w / 2.0, alpha_bar.y + (1.0 - color.a) * side], *color, ra.hover.max(if ra.held { 1.0 } else { 0.0 }));
    // L'échantillon, à droite du champ.
    let sw = Rect::new(hue_bar.x, field.y, alpha_bar.x + bar_w - hue_bar.x, field_h);
    ui.scene.push(Quad::new(sw, Fill::Solid(*color)).radius(theme.radius(Radius::Sm)).border(theme.hairline(), p.glass_border_hover));
    *ui.memory::<Hsv>(id) = hsv;
    out
}

/// Le bouton rond d'un curseur de couleur, cerclé de blanc.
fn knob(ui: &mut Ui<'_>, at: [f32; 2], color: Color, hover: f32) {
    let theme = ui.theme;
    let r = theme.px(7.0) + theme.px(1.5) * hover;
    let rect = Rect::new(at[0] - r, at[1] - r, 2.0 * r, 2.0 * r);
    let w = theme.px(2.0).max(theme.hairline());
    ui.scene.push(Quad::new(rect, Fill::Solid(color.with_alpha(1.0))).radius(r).border(w, Color::argb(0xFFFFFFFF)).shadow(theme.shadow(Color::argb(0x80000000), 1.0, 4.0)));
}

/// Teinte, saturation, valeur (de 0 à 1) d'une couleur.
pub fn to_hsv(c: Color) -> (f32, f32, f32) {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let d = max - min;
    let h = if d <= 0.0 {
        0.0
    } else if max == c.r {
        ((c.g - c.b) / d).rem_euclid(6.0) / 6.0
    } else if max == c.g {
        ((c.b - c.r) / d + 2.0) / 6.0
    } else {
        ((c.r - c.g) / d + 4.0) / 6.0
    };
    let s = if max <= 0.0 { 0.0 } else { d / max };
    (h, s, max)
}

/// La couleur opaque de teinte, saturation et valeur données (de 0 à 1).
pub fn from_hsv(h: f32, s: f32, v: f32) -> Color {
    let h = (h.rem_euclid(1.0)) * 6.0;
    let i = h.floor();
    let f = h - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as i32 % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Color { r, g, b, a: 1.0 }
}

/// `#RRGGBB`, ou `#AARRGGBB` si elle n'est pas opaque.
pub fn to_hex(c: Color) -> String {
    let argb = c.to_argb();
    if argb >> 24 == 0xFF { format!("#{:06X}", argb & 0xFF_FFFF) } else { format!("#{argb:08X}") }
}

/// Lit `#RGB`, `#RRGGBB` ou `#AARRGGBB` (dièse facultatif).
pub fn parse_hex(text: &str) -> Option<Color> {
    let t = text.trim().trim_start_matches('#');
    if !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()?;
    match t.len() {
        3 => {
            let (r, g, b) = ((v >> 8) & 0xF, (v >> 4) & 0xF, v & 0xF);
            Some(Color::argb(0xFF00_0000 | ((r * 0x11) << 16) | ((g * 0x11) << 8) | (b * 0x11)))
        }
        6 => Some(Color::argb(0xFF00_0000 | v)),
        8 => Some(Color::argb(v)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour_teinte_et_hexadecimal() {
        let violet = Color::argb(0xFF685AD6);
        let (h, s, v) = to_hsv(violet);
        assert_eq!(from_hsv(h, s, v).to_argb(), 0xFF685AD6);
        assert_eq!(to_hex(violet), "#685AD6");
        assert_eq!(to_hex(violet.with_alpha(0.5)), "#80685AD6");
        assert_eq!(parse_hex("#fff").map(|c| c.to_argb()), Some(0xFFFFFFFF));
        assert_eq!(parse_hex("685ad6").map(|c| c.to_argb()), Some(0xFF685AD6));
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#zzzzzz"), None);
    }
}
