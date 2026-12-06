//! LE bouton de l'interface (`UiButton`), en trois variantes — le même geste a le même aspect
//! partout :
//!
//! - [`Variant::Secondary`] (par défaut) : petite surface de verre ;
//! - [`Variant::Primary`] : aplat d'accent, pour LE geste d'un écran (« Inviter », « Terminer ») ;
//! - [`Variant::Danger`] : verre bordé de rouge, pour ce qui supprime.
//!
//! Enfoncement à l'appui, libellé centré (coupé avec « … » s'il ne tient pas, texte complet en
//! bulle d'aide) ; halo d'accent au survol et onde au clic si le thème les a.

use crate::{Color, Face, Fill, Quad, Rect};

use crate::ui::context::{Id, Response, Ui};
use crate::ui::input::Key;
use crate::ui::theme::{space, Radius, Text};
use crate::ui::widgets::label::{self, Align};
use crate::ui::widgets::surface::{focus_ring, Surface};
use crate::ui::widgets::{fade, grow};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Variant {
    Primary,
    #[default]
    Secondary,
    Danger,
}

/// Un bouton ; `clicked` dit s'il a été cliqué (ou validé par Entrée quand il a le focus).
pub fn button(ui: &mut Ui<'_>, id: Id, rect: Rect, label: &str, variant: Variant) -> Response {
    button_with(ui, id, rect, label, variant, true)
}

/// Un bouton qu'on peut rendre inactif.
pub fn button_with(ui: &mut Ui<'_>, id: Id, rect: Rect, label: &str, variant: Variant, enabled: bool) -> Response {
    let theme = ui.theme;
    ui.focusable(id);
    let mut r = ui.interact_with(id, rect, enabled);
    if r.focused && enabled && ui.input.take_key(Key::Enter) {
        r.clicked = true;
    }
    paint(ui, rect, variant, r.hover, r.press, enabled);
    if let Some(t) = ui.ripple(id, theme.motion.ripple_s)
        && theme.effects.ripple
    {
        ripple(ui, rect, theme.radius(Radius::Sm), t);
    }
    let color = label_color(ui, variant, r.hover, enabled);
    let inner = grow(rect, -theme.space(space::S6));
    let laid = label::line(ui, inner, label, theme.text(Text::Label, Face::Body), color, Align::Center);
    if laid.truncated {
        ui.tooltip(id, label);
    }
    if r.focused {
        focus_ring(ui, rect, theme.radius(Radius::Sm));
    }
    r
}

/// Le fond d'un bouton, partagé par tous ceux qui en ont l'air (onglet d'action, bouton dans une
/// bulle) : `hover` et `press` de 0 à 1.
pub fn paint(ui: &mut Ui<'_>, rect: Rect, variant: Variant, hover: f32, press: f32, enabled: bool) {
    let theme = ui.theme;
    let p = theme.palette;
    let r = theme.radius(Radius::Sm);
    let alpha = if enabled { 1.0 } else { 0.45 };
    // Halo qui s'étend au survol : le signal « cliquable ».
    if hover > 0.01 && theme.effects.hover_glow {
        let halo = theme.space(space::S3) * hover;
        let c = if variant == Variant::Danger { p.danger } else { p.accent };
        ui.scene.push(Quad::new(grow(rect, halo), Fill::Solid(c.with_alpha(0.16 * hover))).radius(r + halo));
    }
    // Enfoncé : la surface rentre un peu dans ses bornes.
    let inset = rect.w.min(rect.h) * theme.effects.press_inset * press;
    let b = grow(rect, -inset);
    match variant {
        Variant::Primary => {
            let top = p.accent_light().mix(p.accent, 0.35 * (1.0 - hover));
            let fill = Fill::Linear { angle: std::f32::consts::FRAC_PI_2, stops: vec![(0.0, fade(top, alpha)), (1.0, fade(p.accent.mix(p.accent_light(), hover), alpha))] };
            ui.scene.push(Quad::new(b, fill).radius(r));
        }
        Variant::Secondary | Variant::Danger => {
            let danger = variant == Variant::Danger;
            let fill = p.panel_bg_alt.mix(if danger { p.danger.with_alpha(0.35) } else { p.card_hover }, hover);
            let rest = if danger { p.danger.with_alpha(0.6) } else { p.glass_border };
            let over = if danger { p.danger } else { p.glass_border_hover };
            let border = rest.mix(over, hover).mix(if danger { p.danger } else { p.accent }, press);
            Surface::field(fill).border(border).alpha(alpha).draw(ui, b);
        }
    }
}

fn label_color(ui: &Ui<'_>, variant: Variant, hover: f32, enabled: bool) -> Color {
    let p = ui.theme.palette;
    let c = match variant {
        Variant::Primary => p.text_on_accent,
        Variant::Secondary => p.text_primary,
        Variant::Danger => p.danger.mix(p.text_primary, hover),
    };
    if enabled { c } else { fade(c, 0.5) }
}

/// L'onde d'un clic, partie du centre, `t` de 0 à 1.
pub fn ripple(ui: &mut Ui<'_>, rect: Rect, radius: f32, t: f32) {
    let max = rect.w.min(rect.h) * 0.9;
    let r = max * crate::ui::anim::UI_OUT.apply(t);
    let c = [rect.x + rect.w / 2.0, rect.y + rect.h / 2.0];
    ui.scene.push_clip_rounded(rect, radius);
    ui.scene.push(Quad::new(Rect::new(c[0] - r, c[1] - r, 2.0 * r, 2.0 * r), Fill::Solid(Color::argb(0xFFFFFFFF).with_alpha(0.22 * (1.0 - t)))).radius(r));
    ui.scene.pop_clip();
}
