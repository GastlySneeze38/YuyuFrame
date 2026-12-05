//! Un chemin avec les formes unies du jeu : chaque sous-chemin en ligne brisée, tracé en
//! quadrilatères (un par segment) ou rempli en éventail depuis son premier point (juste pour une
//! forme convexe, approché sinon). Ni tirets ni jointures.

use super::Canvas;
use crate::scene::{Composed, PathRun, PathStyle};

pub(super) fn paint_path(run: &PathRun, layer: &Composed, canvas: &mut dyn Canvas) {
    let argb = layer.color(run.color).to_argb();
    let t = layer.transform;
    let place = |p: [f32; 2]| t.point([p[0] + run.at[0], p[1] + run.at[1]]);
    for (line, closed) in run.path.flatten(8) {
        let pts: Vec<[f32; 2]> = line.into_iter().map(place).collect();
        match &run.style {
            PathStyle::Fill { .. } => {
                if pts.len() < 3 {
                    continue;
                }
                for i in 1..pts.len() - 1 {
                    canvas.quad([pts[0], pts[i], pts[i + 1], pts[i + 1]], argb);
                }
            }
            PathStyle::Stroke { width, .. } => {
                let half = t.length(*width) / 2.0;
                let mut segment = |a: [f32; 2], b: [f32; 2]| {
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let len = (dx * dx + dy * dy).sqrt();
                    if len <= 0.0 {
                        return;
                    }
                    let (nx, ny) = (-dy / len * half, dx / len * half);
                    canvas.quad([[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]], argb);
                };
                for w in pts.windows(2) {
                    segment(w[0], w[1]);
                }
                if closed && pts.len() > 2 {
                    segment(pts[pts.len() - 1], pts[0]);
                }
            }
        }
    }
}
