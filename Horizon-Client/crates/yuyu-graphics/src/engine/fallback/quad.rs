//! Un quad avec les formes unies du jeu : coins en éventails de quadrilatères, contour par
//! superposition, ombre en trois couches translucides, dégradé vertical sans coins par le jeu, les
//! autres dégradés réduits à leur couleur moyenne.

use super::Canvas;
use crate::geometry::Rect;
use crate::paint::Fill;
use crate::scene::Quad;

pub(super) fn paint_quad(quad: &Quad, canvas: &mut dyn Canvas) {
    let radii = quad.clamped_radii();
    if let Some(shadow) = quad.shadow.filter(|s| s.color.a > 0.0) {
        // Trois couches qui s'élargissent et s'effacent : assez pour lire une ombre.
        const LAYERS: usize = 3;
        for i in 0..LAYERS {
            let t = (i + 1) as f32 / LAYERS as f32;
            let grow = shadow.spread + shadow.blur * 0.5 * t;
            let rect = Rect::new(
                quad.rect.x + shadow.offset[0] - grow,
                quad.rect.y + shadow.offset[1] - grow,
                quad.rect.w + grow * 2.0,
                quad.rect.h + grow * 2.0,
            );
            let color = shadow.color.with_alpha(shadow.color.a / LAYERS as f32 * (1.0 - t * 0.5));
            rounded(canvas, rect, radii.map(|r| r + grow), color.to_argb());
        }
    }
    match &quad.border {
        Some(border) if border.width > 0.0 && border.color.a > 0.0 => {
            rounded(canvas, quad.rect, radii, border.color.to_argb());
            let w = border.width.min(quad.rect.w / 2.0).min(quad.rect.h / 2.0);
            let inner = Rect::new(quad.rect.x + w, quad.rect.y + w, quad.rect.w - 2.0 * w, quad.rect.h - 2.0 * w);
            fill(canvas, &quad.fill, inner, radii.map(|r| (r - w).max(0.0)));
        }
        _ => fill(canvas, &quad.fill, quad.rect, radii),
    }
}

fn fill(canvas: &mut dyn Canvas, fill: &Fill, rect: Rect, radii: [f32; 4]) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    // Le seul dégradé que le jeu dessine : vertical, sur un rectangle à angles droits.
    if let Fill::Linear { angle, .. } = fill {
        let vertical = (angle - std::f32::consts::FRAC_PI_2).abs() < 0.01;
        if vertical && radii.iter().all(|r| *r == 0.0) {
            let stops = fill.stops();
            if let (Some((_, top)), Some((_, bottom))) = (stops.first(), stops.last()) {
                canvas.fill_gradient([rect.x, rect.y, rect.w, rect.h], top.to_argb(), bottom.to_argb());
                return;
            }
        }
    }
    let color = fill.average();
    if color.a > 0.0 {
        rounded(canvas, rect, radii, color.to_argb());
    }
}

/// Un rectangle arrondi plein : une croix de trois rectangles et un éventail par coin.
fn rounded(canvas: &mut dyn Canvas, rect: Rect, radii: [f32; 4], argb: u32) {
    let max = (rect.w.min(rect.h) / 2.0).max(0.0);
    let [tl, tr, br, bl] = radii.map(|r| r.clamp(0.0, max));
    if tl == 0.0 && tr == 0.0 && br == 0.0 && bl == 0.0 {
        canvas.fill([rect.x, rect.y, rect.w, rect.h], argb);
        return;
    }
    let (x0, y0, x1, y1) = (rect.x, rect.y, rect.x + rect.w, rect.y + rect.h);
    // Bande du milieu, de haut en bas, entre les coins de gauche et de droite.
    let left = tl.max(bl);
    let right = tr.max(br);
    canvas.fill([x0 + left, y0, rect.w - left - right, rect.h], argb);
    // Colonnes de gauche et de droite, entre leurs deux coins.
    canvas.fill([x0, y0 + tl, left, rect.h - tl - bl], argb);
    canvas.fill([x1 - right, y0 + tr, right, rect.h - tr - br], argb);
    // Ce que les coins de taille différente laissent dans les colonnes.
    if tl < left {
        canvas.fill([x0 + tl, y0, left - tl, tl], argb);
    }
    if bl < left {
        canvas.fill([x0 + bl, y1 - bl, left - bl, bl], argb);
    }
    if tr < right {
        canvas.fill([x1 - right, y0, right - tr, tr], argb);
    }
    if br < right {
        canvas.fill([x1 - right, y1 - br, right - br, br], argb);
    }
    corner(canvas, [x0 + tl, y0 + tl], tl, std::f32::consts::PI, argb);
    corner(canvas, [x1 - tr, y0 + tr], tr, std::f32::consts::FRAC_PI_2 * 3.0, argb);
    corner(canvas, [x1 - br, y1 - br], br, 0.0, argb);
    corner(canvas, [x0 + bl, y1 - bl], bl, std::f32::consts::FRAC_PI_2, argb);
}

/// Un quart de disque de centre `c`, de l'angle `from` à `from + π/2` (y vers le bas).
fn corner(canvas: &mut dyn Canvas, c: [f32; 2], r: f32, from: f32, argb: u32) {
    if r <= 0.0 {
        return;
    }
    // Assez de segments pour que l'arrondi ne se voie pas en facettes, sans exploser le nombre
    // de formes : 2 pour un petit coin, 12 au plus.
    let segments = ((r / 1.5).ceil() as usize).clamp(2, 12);
    let step = std::f32::consts::FRAC_PI_2 / segments as f32;
    let point = |a: f32| [c[0] + r * a.cos(), c[1] + r * a.sin()];
    // Deux segments par quadrilatère : un éventail de quadrilatères plutôt que de triangles.
    let mut i = 0;
    while i < segments {
        let a0 = point(from + step * i as f32);
        let a1 = point(from + step * (i + 1) as f32);
        let a2 = point(from + step * (i + 2).min(segments) as f32);
        canvas.quad([c, a0, a1, a2], argb);
        i += 2;
    }
}
