//! La progression : une barre, un anneau (missions, chargement d'une image), et l'attente sans
//! durée connue (spinner). Les valeurs sont animées : une progression qui saute glisse jusqu'à sa
//! nouvelle valeur.

use std::f32::consts::{PI, TAU};

use yuyu_graphics::{Fill, Quad, Rect};

use crate::context::{Id, Ui};
use crate::theme::motion;

/// Une barre de progression dans `rect`, `value` de 0 à 1.
pub fn bar(ui: &mut Ui<'_>, id: Id, rect: Rect, value: f32) {
    let theme = ui.theme;
    let p = theme.palette;
    let t = ui.animate(id, value.clamp(0.0, 1.0), motion::UNFOLD);
    let r = rect.h / 2.0;
    ui.scene.push(Quad::new(rect, Fill::Solid(p.track_off)).radius(r));
    if t > 0.0 {
        let w = (rect.w * t).max(rect.h.min(rect.w));
        let fill = Fill::Linear { angle: 0.0, stops: vec![(0.0, p.accent), (1.0, p.accent_light())] };
        ui.scene.push(Quad::new(Rect::new(rect.x, rect.y, w, rect.h), fill).radius(r));
    }
}

/// Un anneau de progression de centre `center` et de rayon `radius`, `value` de 0 à 1, parti du
/// haut.
pub fn ring(ui: &mut Ui<'_>, id: Id, center: [f32; 2], radius: f32, thickness: f32, value: f32) {
    let theme = ui.theme;
    let p = theme.palette;
    let t = ui.animate(id, value.clamp(0.0, 1.0), motion::UNFOLD);
    ui.scene.push(Quad::ring(center, radius, thickness, Fill::Solid(p.track_off)));
    if t > 0.001 {
        let fill = Fill::Conic { center: [0.5, 0.5], angle: -PI / 2.0, stops: vec![(0.0, p.accent), (t.max(0.01), p.accent_light())] };
        ui.scene.push(Quad::arc(center, radius, thickness, -PI / 2.0, t * TAU, fill));
    }
}

/// L'attente : un arc qui tourne et dont la longueur respire.
pub fn spinner(ui: &mut Ui<'_>, center: [f32; 2], radius: f32, thickness: f32) {
    let theme = ui.theme;
    let p = theme.palette;
    let time = ui.time();
    let start = time * TAU * 0.9;
    let sweep = TAU * (0.18 + 0.22 * (1.0 + (time * 2.4).sin()) / 2.0);
    ui.scene.push(Quad::ring(center, radius, thickness, Fill::Solid(p.track_off.with_alpha(0.6))));
    ui.scene.push(Quad::arc(center, radius, thickness, start, sweep, Fill::Solid(p.accent_light())));
}
