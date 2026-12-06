//! La page de l'échelle : ce qui révèle un décalage d'un demi-pixel ou une échelle mal lue.

use yuyuframe_gui::{Color, DrawStats, Face, Fill, Quad, Rect, Scene, TextCache};

use crate::ui::{say, trim, AMBER, MUTED, TEXT, VIOLET};

pub fn draw(scene: &mut Scene, area: Rect, gui: [f32; 2], time: f32, texts: &mut TextCache, stats: Option<DrawStats>) {
    let x0 = area.x;
    let mut y = area.y + 2.0;
    let (scale, lines) = match stats {
        Some(s) if s.scale > 0.0 => (
            s.scale,
            [
                format!("Échelle : ×{} (un pixel d'interface = {} pixels de l'image)", trim(s.scale), trim(s.scale)),
                format!("Interface : {} × {} · image : {} × {} pixels", trim(gui[0]), trim(gui[1]), s.target[0], s.target[1]),
            ],
        ),
        _ => (
            1.0,
            [
                "Échelle : inconnue (moteur de repli : le jeu dessine à sa propre échelle)".to_string(),
                format!("Interface : {} × {}", trim(gui[0]), trim(gui[1])),
            ],
        ),
    };
    for line in &lines {
        y += say(scene, texts, [x0, y], line, 7.5, Face::Body, TEXT)[1] + 1.0;
    }
    y += 6.0;

    // 1. La règle : un trait tous les 5 pixels d'interface, plus long tous les 10 et 50.
    let ruler_w = (area.w * 0.6).floor();
    scene.push(Quad::new(Rect::new(x0, y + 10.0, ruler_w, 1.0), Fill::Solid(MUTED)));
    let mut at = 0.0;
    while at <= ruler_w {
        let tall = if at % 50.0 == 0.0 { 9.0 } else if at % 10.0 == 0.0 { 5.0 } else { 3.0 };
        scene.push(Quad::new(Rect::new(x0 + at, y + 10.0 - tall, 1.0, tall), Fill::Solid(TEXT)));
        if at % 50.0 == 0.0 {
            say(scene, texts, [x0 + at + 2.0, y - 1.0], &format!("{}", at as u32), 6.0, Face::Body, MUTED);
        }
        at += 5.0;
    }
    y += 18.0;

    // 2. Les traits : un demi, un, un et demi, deux, trois pixels d'interface, et un pixel de
    // l'image (net à toute échelle).
    let px = 1.0 / scale;
    let widths: [(String, f32); 6] = [
        ("1 pixel de l'image".to_string(), px),
        ("0,5".to_string(), 0.5),
        ("1".to_string(), 1.0),
        ("1,5".to_string(), 1.5),
        ("2".to_string(), 2.0),
        ("3".to_string(), 3.0),
    ];
    for (name, width) in &widths {
        scene.push(Quad::new(Rect::new(x0, y + 4.0, 120.0, *width), Fill::Solid(TEXT)));
        scene.push(Quad::new(Rect::new(x0 + 130.0, y, *width, 10.0), Fill::Solid(TEXT)));
        say(scene, texts, [x0 + 140.0, y + 1.0], name, 6.5, Face::Body, MUTED);
        y += 12.0;
    }

    // 3. Le damier au pixel de l'image : gris uniforme si l'échelle est bien lue, moiré sinon.
    let right = x0 + ruler_w + 16.0;
    let board = 48.0f32.min(area.w - ruler_w - 20.0).max(8.0);
    let top = area.y + 30.0;
    say(scene, texts, [right, top - 10.0], "Damier au pixel", 6.5, Face::Strong, MUTED);
    let cells = ((board / px).floor() as usize).min(64);
    for cy in 0..cells {
        for cx in 0..cells {
            if (cx + cy) % 2 == 0 {
                scene.push(Quad::new(Rect::new(right + cx as f32 * px, top + cy as f32 * px, px, px), Fill::Solid(Color::argb(0xFFFFFFFF))));
            }
        }
    }

    // 4. La découpe arrondie : un dégradé qui tourne, découpé par un rectangle à grands coins.
    let clip = Rect::new(right, top + board + 16.0, board.max(40.0) + 30.0, (area.y + area.h - top - board - 18.0).clamp(20.0, 70.0));
    say(scene, texts, [right, clip.y - 10.0], "Découpe arrondie", 6.5, Face::Strong, MUTED);
    scene.push_clip_rounded(clip, 16.0);
    let angle = time * 0.8;
    scene.push(Quad::new(clip, Fill::Linear { angle, stops: vec![(0.0, VIOLET), (0.5, Color::argb(0xFF22D3EE)), (1.0, AMBER)] }));
    for k in 0..6 {
        let x = clip.x - 20.0 + ((time * 20.0 + k as f32 * 18.0) % (clip.w + 40.0));
        scene.push(Quad::new(Rect::new(x, clip.y - 5.0, 6.0, clip.h + 10.0), Fill::Solid(Color::argb(0x80FFFFFF))));
    }
    scene.pop_clip();
    scene.push(Quad::new(clip, Fill::Solid(Color::TRANSPARENT)).radius(16.0).border(1.0, Color::argb(0x80FFFFFF)));
}
