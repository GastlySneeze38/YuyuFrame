//! La place d'un contenu qui se charge (`UiShapes.skeletonShimmer` du client Java) : une forme
//! pleine de la couleur des pistes, et un reflet qui la traverse en boucle. Le reflet est un
//! dégradé entre deux points posés hors de la forme quand il n'y est pas : un seul quad de plus,
//! sans découpe.

use crate::{Fill, Quad, Rect};

use crate::ui::context::Ui;

/// Le temps d'une traversée du reflet, en secondes.
const PERIOD: f32 = 1.4;

/// Une place d'attente dans `rect`, coins de `radius`.
pub fn skeleton(ui: &mut Ui<'_>, rect: Rect, radius: f32) {
    let p = ui.theme.palette;
    ui.scene.push(Quad::new(rect, Fill::Solid(p.track_off)).radius(radius));
    let phase = (ui.time() / PERIOD).fract();
    ui.scene.push(Quad::new(rect, shimmer(rect, phase, p.text_primary.with_alpha(p.text_primary.a * 0.09))).radius(radius));
}

/// Plusieurs lignes de texte en attente dans `rect`, la dernière plus courte.
pub fn skeleton_lines(ui: &mut Ui<'_>, rect: Rect, lines: usize, line_height: f32) {
    let gap = line_height * 0.6;
    for i in 0..lines {
        let y = rect.y + i as f32 * (line_height + gap);
        if y + line_height > rect.y + rect.h + 0.5 {
            break;
        }
        let w = if i + 1 == lines && lines > 1 { rect.w * 0.6 } else { rect.w };
        skeleton(ui, Rect::new(rect.x, y, w, line_height), line_height / 2.0);
    }
}

/// Le reflet à `phase` (0 à 1) de sa traversée : une bande large de 28 % de la forme (24 pixels
/// au moins), qui part de sa gauche hors de la forme et en ressort à droite.
pub fn shimmer(rect: Rect, phase: f32, highlight: crate::Color) -> Fill {
    let band = (24.0f32.max(rect.w * 0.28) / rect.w.max(1.0)).max(0.001);
    let center = -band + (1.0 + band * 2.0) * phase.clamp(0.0, 1.0);
    let clear = highlight.with_alpha(0.0);
    Fill::LinearBetween {
        from: [center - band / 2.0, 0.5],
        to: [center + band / 2.0, 0.5],
        stops: vec![(0.0, clear), (0.5, highlight), (1.0, clear)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Color;

    #[test]
    fn le_reflet_entre_et_sort_de_la_forme() {
        let rect = Rect::new(0.0, 0.0, 200.0, 20.0);
        let at = |phase: f32| match shimmer(rect, phase, Color::argb(0x20FFFFFF)) {
            Fill::LinearBetween { from, to, .. } => (from[0], to[0]),
            _ => unreachable!(),
        };
        let (_, end) = at(0.0);
        assert!(end <= 0.0, "au départ, tout le reflet est à gauche : {end}");
        let (start, _) = at(1.0);
        assert!(start >= 1.0, "à la fin, tout le reflet est à droite : {start}");
        let (a, b) = at(0.5);
        assert!(a < 0.5 && b > 0.5);
    }
}
