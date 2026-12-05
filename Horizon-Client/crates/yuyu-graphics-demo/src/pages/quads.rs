//! La page des quads : rayons, dégradés, ombres, extrêmes.

use yuyu_graphics::{Color, Fill, Quad, Rect, Scene, Shadow};

use crate::ui::{CARD_HIGH, TEXT, VIOLET};

pub fn draw(scene: &mut Scene, area: Rect, time: f32) {
    let x0 = area.x;
    let mut y = area.y + 2.0;
    let cell = ((area.w - 4.0 * 10.0) / 5.0).max(10.0);

    // 1. Les rayons : nul, petit, grand, un par coin, pilule.
    let radii = [[0.0; 4], [3.0; 4], [12.0; 4], [0.0, 14.0, 2.0, 8.0], [cell; 4]];
    for (i, r) in radii.iter().enumerate() {
        let x = x0 + i as f32 * (cell + 10.0);
        scene.push(Quad::new(Rect::new(x, y, cell, 34.0), Fill::Solid(CARD_HIGH)).radii(*r).border(1.5, VIOLET));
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
        let fill = if i == 4 { Color::argb(0x60FFFFFF) } else { CARD_HIGH };
        scene.push(Quad::new(Rect::new(x, y, cell, 34.0), Fill::Solid(fill)).radius(8.0).shadow(shadow));
    }
    y += 50.0;

    // 4. Les extrêmes : rectangles d'un pixel et d'un demi-pixel, contour plus épais que la
    // moitié, et un curseur qui bouge.
    for i in 0..12 {
        let s = 0.5 + i as f32 * 0.5;
        scene.push(Quad::new(Rect::new(x0 + i as f32 * 8.0, y, s, s), Fill::Solid(TEXT)));
    }
    scene.push(Quad::new(Rect::new(x0 + 110.0, y - 4.0, 24.0, 14.0), Fill::Solid(CARD_HIGH)).radius(4.0).border(20.0, Color::argb(0xFFEF4444)));
    let track = Rect::new(x0 + 150.0, y + 1.0, (area.w - 150.0).max(20.0), 6.0);
    scene.push(Quad::new(track, Fill::Solid(CARD_HIGH)).radius(3.0));
    let t = (time * 0.6).sin() * 0.5 + 0.5;
    let knob_x = track.x + t * (track.w - 14.0);
    scene.push(
        Quad::new(Rect::new(knob_x, track.y - 4.0, 14.0, 14.0), Fill::Solid(VIOLET))
            .radius(7.0)
            .shadow(Shadow { offset: [0.0, 2.0], blur: 6.0, spread: 0.0, color: Color::argb(0x90000000) }),
    );
}
