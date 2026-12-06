//! La page des formes : ce que le client Java cuisait en images (anneaux de progression, losanges
//! des paliers, spinner, onde, coche), les dégradés qu'il savait faire et pas nous jusqu'ici, le
//! texte du quotidien (« … », chiffres, traits, texte riche, émoji, ombre, ajustement) et un calque
//! qui entre en zoomant.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use yuyuframe_gui::{Color, Decoration, Face, Fill, LayerStyle, Quad, Rect, Scene, Shadow, Span, TextCache, TextStyle};

use crate::ui::{say, CARD, CARD_HIGH, GREEN, MUTED, TEXT, VIOLET};

const CYAN: Color = Color::argb(0xFF22D3EE);

pub fn draw(scene: &mut Scene, area: Rect, time: f32, texts: &mut TextCache) {
    let x0 = area.x;
    let mut y = area.y + 2.0;

    // 1. Les jauges et les paliers des missions, le spinner, l'onde, la coche.
    let gauge = Fill::Conic { center: [0.5, 0.5], angle: -FRAC_PI_2, stops: vec![(0.0, VIOLET), (1.0, CYAN)] };
    for (i, progress) in [0.25f32, 0.6, 1.0].iter().enumerate() {
        let c = [x0 + 18.0 + i as f32 * 42.0, y + 18.0];
        scene.push(Quad::ring(c, 16.0, 4.0, Fill::Solid(CARD_HIGH)));
        scene.push(Quad::arc(c, 16.0, 4.0, -FRAC_PI_2, progress * TAU, gauge.clone()));
        say(scene, texts, [c[0] - 7.0, c[1] - 5.0], &format!("{}", (progress * 100.0) as u32), 7.0, Face::Strong, TEXT);
    }
    let tiers = x0 + 140.0;
    for i in 0..4 {
        let r = Rect::new(tiers + i as f32 * 22.0, y + 8.0, 18.0, 18.0);
        let quad = if i < 2 { Quad::diamond(r, Fill::Solid(VIOLET)) } else { Quad::diamond(r, Fill::Solid(CARD)).border(1.5, VIOLET) };
        scene.push(quad.radius(2.0));
    }
    let spin = [x0 + 248.0, y + 18.0];
    scene.push(Quad::arc(spin, 12.0, 3.0, time * 5.0, PI * 1.2, Fill::Solid(VIOLET)));
    let ripple = (time * 0.8).fract();
    let ring = [x0 + 290.0, y + 18.0];
    scene.push(Quad::ring(ring, 4.0 + ripple * 14.0, 2.0, Fill::Solid(CYAN.with_alpha(1.0 - ripple))));
    let check = [x0 + 320.0, y + 6.0];
    scene.push(Quad::new(Rect::new(check[0], check[1], 24.0, 24.0), Fill::Solid(GREEN)).radius(12.0));
    scene.push(Quad::segment([check[0] + 6.5, check[1] + 12.5], [check[0] + 10.5, check[1] + 16.5], 2.4, Fill::Solid(Color::argb(0xFF0B0A12))));
    scene.push(Quad::segment([check[0] + 10.5, check[1] + 16.5], [check[0] + 17.5, check[1] + 8.0], 2.4, Fill::Solid(Color::argb(0xFF0B0A12))));
    y += 44.0;

    // 2. Les dégradés : quatre coins, conique, radial placé, entre deux points.
    let cell = ((area.w - 3.0 * 10.0) / 4.0).max(10.0);
    let fills = [
        Fill::Corners([Color::argb(0xFFEF4444), VIOLET, CYAN, Color::argb(0xFFF59E0B)]),
        Fill::Conic { center: [0.5, 0.5], angle: time * 0.5, stops: vec![(0.0, VIOLET), (0.5, CYAN), (1.0, VIOLET)] },
        Fill::RadialAt { center: [1.0, 0.0], radius: [1.0, 1.4], stops: vec![(0.0, VIOLET), (1.0, Color::argb(0xFF0B0A12))] },
        Fill::LinearBetween { from: [0.2, 1.0], to: [0.8, 0.0], stops: vec![(0.0, Color::argb(0xFF10B981)), (1.0, Color::argb(0xFF1E1B4B))] },
    ];
    for (i, fill) in fills.into_iter().enumerate() {
        scene.push(Quad::new(Rect::new(x0 + i as f32 * (cell + 10.0), y, cell, 30.0), fill).radius(6.0));
    }
    y += 40.0;

    // 3. Le texte du quotidien.
    let body = TextStyle::new(8.0, Face::Body);
    let long = texts.get("UnPseudoBeaucoupTropLongPourSaColonne", &body.max_lines(1), Some(90.0));
    scene.push(Quad::new(Rect::new(x0, y - 1.0, 90.0, long.size[1] + 2.0), Fill::Solid(CARD)).radius(3.0));
    scene.push_text([x0, y], &long, TEXT);
    let left = 600.0 - time;
    let countdown = format!("{:02}:{:02}", (left / 60.0) as u32 % 60, left as u32 % 60);
    let clock = texts.get(&countdown, &TextStyle::new(10.0, Face::Strong).tabular(), None);
    scene.push_text([x0 + 100.0, y - 1.0], &clock, TEXT);
    let under = texts.get("souligné", &body.decoration(Decoration::Underline), None);
    scene.push_text([x0 + 140.0, y], &under, TEXT);
    let strike = texts.get("barré", &body.decoration(Decoration::Strikethrough), None);
    scene.push_text([x0 + 180.0, y], &strike, MUTED);
    let rich = texts.get_rich(
        &[Span::new("Lire la "), Span::new("politique").color(VIOLET).decoration(Decoration::Underline).link(1), Span::new(" 😀")],
        &body,
        None,
    );
    scene.push_text([x0 + 215.0, y], &rich, TEXT);
    let shadowed = texts.get("Ombre", &TextStyle::new(10.0, Face::Strong), None);
    scene.push_text_shadowed([x0 + 300.0, y - 1.0], &shadowed, TEXT, Color::argb(0xC0000000), [1.0, 1.0]);
    let wide = TextStyle::new(12.0, Face::Display);
    let fitted = yuyuframe_gui::text::fit("CLASSEMENT DE LA SAISON", &wide, 120.0, 5.0);
    let title = texts.get("CLASSEMENT DE LA SAISON", &fitted, None);
    scene.push_text([x0 + 345.0, y], &title, TEXT);
    y += 22.0;

    // 4. Un calque qui entre et sort en boucle : zoom autour de son centre, fondu, glissé.
    let phase = (time * 0.5).fract();
    let shown = if phase < 0.5 { phase * 2.0 } else { (1.0 - phase) * 2.0 };
    let eased = 1.0 - (1.0 - shown).powi(3);
    let card = Rect::new(x0, y, 220.0, 46.0);
    let pivot = [card.x + card.w / 2.0, card.y + card.h / 2.0];
    scene.push_layer_styled(LayerStyle::new().opacity(eased).zoom(0.92 + 0.08 * eased, pivot, [0.0, (1.0 - eased) * 8.0]));
    scene.push(
        Quad::new(card, Fill::Solid(CARD_HIGH))
            .radius(10.0)
            .border(1.0, Color::argb(0x40FFFFFF))
            .shadow(Shadow { offset: [0.0, 6.0], blur: 16.0, spread: 0.0, color: Color::argb(0xA0000000) }),
    );
    scene.push(Quad::arc([card.x + 23.0, card.y + 23.0], 14.0, 3.0, -FRAC_PI_2, eased * TAU, Fill::Solid(VIOLET)));
    say(scene, texts, [card.x + 46.0, card.y + 10.0], "Une modale qui entre", 9.0, Face::Strong, TEXT);
    say(scene, texts, [card.x + 46.0, card.y + 25.0], "zoom, fondu et glissé d'un calque", 7.0, Face::Body, MUTED);
    scene.pop_layer();
}
