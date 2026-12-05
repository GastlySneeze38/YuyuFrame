//! La page de démonstration des quads : la même dans le jeu et dans l'aperçu hors jeu, pour
//! comparer les deux moteurs (GPU, repli) et les portes (feuille-de-route.md § 2.3, page Quads).
//!
//! Les cas limites y sont : rayons différents par coin, contours, ombres, dégradés de 2 à 8
//! arrêts, radial, très petits et très grands rectangles, couleurs translucides.

use crate::scene::{Color, Fill, Quad, Rect, Scene, Shadow};

const VIOLET: Color = Color::argb(0xFF8B5CF6);
const PANEL: Color = Color::argb(0xF0181622);
const TEXT: Color = Color::argb(0xFFE8E6F0);

/// Remplit `scene` (taille de l'interface `size`, en pixels d'interface) avec la page. `time` en
/// secondes : une seule pièce bouge, pour voir que l'image est bien refaite à chaque image.
pub fn quads_page(scene: &mut Scene, size: [f32; 2], time: f32) {
    scene.reset(size);
    let [w, h] = size;
    // Le panneau de la page, centré, avec son ombre.
    let pw = (w - 40.0).min(420.0);
    let ph = (h - 40.0).min(250.0);
    let px = (w - pw) / 2.0;
    let py = (h - ph) / 2.0;
    scene.push(
        Quad::new(Rect::new(px, py, pw, ph), Fill::Solid(PANEL))
            .radius(10.0)
            .border(1.0, Color::argb(0x40FFFFFF))
            .shadow(Shadow { offset: [0.0, 6.0], blur: 24.0, spread: 0.0, color: Color::argb(0xA0000000) }),
    );
    // Barre de titre en dégradé, coins du haut seulement.
    scene.push(Quad::new(
        Rect::new(px, py, pw, 22.0),
        Fill::Linear { angle: 0.0, stops: vec![(0.0, VIOLET), (1.0, Color::argb(0xFF5B8DEF))] },
    ).radii([10.0, 10.0, 0.0, 0.0]));

    let x0 = px + 14.0;
    let mut y = py + 34.0;
    let cell = ((pw - 28.0 - 4.0 * 10.0) / 5.0).max(10.0);

    // 1. Les rayons : nul, petit, grand, un par coin, pilule.
    let radii = [[0.0; 4], [3.0; 4], [12.0; 4], [0.0, 14.0, 2.0, 8.0], [cell; 4]];
    for (i, r) in radii.iter().enumerate() {
        let x = x0 + i as f32 * (cell + 10.0);
        scene.push(Quad::new(Rect::new(x, y, cell, 34.0), Fill::Solid(Color::argb(0xFF2A2540))).radii(*r).border(1.5, VIOLET));
    }
    y += 46.0;

    // 2. Les dégradés : 2, 4 et 8 arrêts, diagonal, radial.
    let rainbow: Vec<(f32, Color)> = [0xFFFF5555u32, 0xFFFFAA33, 0xFFFFEE44, 0xFF55DD66, 0xFF33CCEE, 0xFF5577FF, 0xFFAA55FF, 0xFFFF55CC]
        .iter()
        .enumerate()
        .map(|(i, c)| (i as f32 / 7.0, Color::argb(*c)))
        .collect();
    let fills = [
        Fill::Linear { angle: 0.0, stops: vec![(0.0, VIOLET), (1.0, Color::argb(0xFF22D3EE))] },
        Fill::Linear { angle: std::f32::consts::FRAC_PI_2, stops: vec![(0.0, Color::argb(0xFFF97316)), (0.33, Color::argb(0xFFEF4444)), (0.66, VIOLET), (1.0, Color::argb(0xFF1E1B4B))] },
        Fill::Linear { angle: 0.0, stops: rainbow },
        Fill::Linear { angle: std::f32::consts::FRAC_PI_4, stops: vec![(0.0, Color::argb(0xFF10B981)), (1.0, Color::argb(0x0010B981))] },
        Fill::Radial { stops: vec![(0.0, Color::argb(0xFFFFFFFF)), (0.5, VIOLET), (1.0, Color::argb(0xFF0B0A12))] },
    ];
    for (i, fill) in fills.into_iter().enumerate() {
        let x = x0 + i as f32 * (cell + 10.0);
        scene.push(Quad::new(Rect::new(x, y, cell, 34.0), fill).radius(6.0));
    }
    y += 46.0;

    // 3. Les ombres : nette, floue, colorée, étalée, sous un rectangle translucide.
    let shadows = [
        Shadow { offset: [2.0, 2.0], blur: 0.0, spread: 0.0, color: Color::argb(0xFF000000) },
        Shadow { offset: [0.0, 4.0], blur: 12.0, spread: 0.0, color: Color::argb(0xC0000000) },
        Shadow { offset: [0.0, 0.0], blur: 14.0, spread: 2.0, color: VIOLET.with_alpha(0.9) },
        Shadow { offset: [0.0, 0.0], blur: 2.0, spread: 4.0, color: Color::argb(0x8022D3EE) },
        Shadow { offset: [3.0, 5.0], blur: 8.0, spread: 0.0, color: Color::argb(0xFF000000) },
    ];
    for (i, shadow) in shadows.into_iter().enumerate() {
        let x = x0 + i as f32 * (cell + 10.0);
        let fill = if i == 4 { Color::argb(0x60FFFFFF) } else { Color::argb(0xFF2A2540) };
        scene.push(Quad::new(Rect::new(x, y, cell, 34.0), Fill::Solid(fill)).radius(8.0).shadow(shadow));
    }
    y += 50.0;

    // 4. Les extrêmes : rectangles d'un pixel et d'un demi-pixel, contour plus épais que la
    // moitié, et un curseur qui bouge.
    for i in 0..12 {
        let s = 0.5 + i as f32 * 0.5;
        scene.push(Quad::new(Rect::new(x0 + i as f32 * 8.0, y, s, s), Fill::Solid(TEXT)));
    }
    scene.push(Quad::new(Rect::new(x0 + 110.0, y - 4.0, 24.0, 14.0), Fill::Solid(Color::argb(0xFF2A2540))).radius(4.0).border(20.0, Color::argb(0xFFEF4444)));
    let track = Rect::new(x0 + 150.0, y + 1.0, pw - 28.0 - 150.0, 6.0);
    scene.push(Quad::new(track, Fill::Solid(Color::argb(0xFF2A2540))).radius(3.0));
    let t = (time * 0.6).sin() * 0.5 + 0.5;
    let knob_x = track.x + t * (track.w - 14.0);
    scene.push(
        Quad::new(Rect::new(knob_x, track.y - 4.0, 14.0, 14.0), Fill::Solid(VIOLET))
            .radius(7.0)
            .shadow(Shadow { offset: [0.0, 2.0], blur: 6.0, spread: 0.0, color: Color::argb(0x90000000) }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_page_tient_dans_l_ecran() {
        for size in [[320.0, 240.0], [960.0, 540.0], [200.0, 150.0]] {
            let mut scene = Scene::default();
            quads_page(&mut scene, size, 1.0);
            assert!(scene.len() > 20);
            for item in scene.items() {
                let crate::scene::Primitive::Quad(q) = item;
                assert!(q.rect.x >= 0.0 && q.rect.y >= 0.0, "{q:?}");
            }
        }
    }
}
