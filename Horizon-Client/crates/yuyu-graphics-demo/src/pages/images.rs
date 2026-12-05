//! La page des images : icônes SVG, images distantes, et une grille de 1 200 icônes qui défile
//! pour forcer l'atlas à en sortir.

use std::collections::HashMap;

use yuyu_graphics::{Color, DrawStats, Face, Fill, Image, ImageQuad, Quad, Rect, Remote, RemoteImages, Scene, TextCache, TextStyle};

use crate::ui::{say, AMBER, CARD, CARD_HIGH, GREEN, LINE, MUTED, RED, TEXT, VIOLET};

/// Les icônes 64×64 qui défilent : assez pour que l'atlas doive en sortir.
const GRID_ICONS: usize = 1200;

/// Les icônes SVG de la page : traits blancs (teintés au dessin), et un logo en couleurs.
const SVG_ICONS: [(&str, &str); 6] = [
    ("Accueil", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 11 12 3l9 8"/><path d="M5 10v10h5v-6h4v6h5V10"/></svg>"##),
    ("Réglages", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="3.5"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1 7 17M17 7l2.1-2.1"/></svg>"##),
    ("Compte", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="8" r="4"/><path d="M4 21c1.5-4 4.5-6 8-6s6.5 2 8 6"/></svg>"##),
    ("Favori", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="#fff"><path d="M12 2.5l2.9 6 6.6.8-4.9 4.6 1.3 6.6L12 17.3l-5.9 3.2 1.3-6.6L2.5 9.3l6.6-.8z"/></svg>"##),
    ("Jouer", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="#fff"><path d="M7 4.5v15a1 1 0 0 0 1.5.9l12-7.5a1 1 0 0 0 0-1.8l-12-7.5A1 1 0 0 0 7 4.5z"/></svg>"##),
    ("Logo", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#A78BFA"/><stop offset="1" stop-color="#6D28D9"/></linearGradient></defs><rect x="2" y="2" width="44" height="44" rx="12" fill="url(#g)"/><path d="M14 13l10 12 10-12M24 25v11" fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"##),
];

/// Les images distantes de la page : une tête de joueur, l'icône d'un mod, une adresse refusée.
const REMOTE: [(&str, &str); 3] = [
    ("Tête (mc-heads)", "https://mc-heads.net/avatar/MHF_Steve/64"),
    ("Icône (Modrinth)", "https://cdn.modrinth.com/data/AANobbMI/icon.png"),
    ("Adresse refusée", "http://exemple.invalid/image.png"),
];

/// Une icône de la grille, faite de pixels : un carré arrondi en dégradé et une forme blanche.
fn grid_icon(i: usize) -> Image {
    const S: usize = 64;
    let hue = (i * 47 % 360) as f32;
    let (r1, g1, b1) = hsv(hue, 0.65, 0.95);
    let (r2, g2, b2) = hsv((hue + 50.0) % 360.0, 0.8, 0.55);
    let mut px = vec![0u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let (fx, fy) = (x as f32 + 0.5 - 32.0, y as f32 + 0.5 - 32.0);
            // Carré arrondi (rayon 14), bord adouci.
            let q = (fx.abs() - 30.0 + 14.0, fy.abs() - 30.0 + 14.0);
            let d = (q.0.max(0.0).hypot(q.1.max(0.0))) + q.0.max(q.1).min(0.0) - 14.0;
            let a = (0.5 - d).clamp(0.0, 1.0);
            let t = (x + y) as f32 / (2.0 * S as f32);
            let mut c = [r1 + (r2 - r1) * t, g1 + (g2 - g1) * t, b1 + (b2 - b1) * t];
            let shape = match i % 4 {
                0 => 12.0 - fx.hypot(fy),
                1 => 14.0 - (fx.abs() + fy.abs()),
                2 => 5.0 - fx.abs().min(fy.abs()).max((fx.abs().max(fy.abs())) - 15.0),
                _ => 4.0 - (fx.hypot(fy) - 11.0).abs(),
            };
            let white = shape.clamp(0.0, 1.0);
            for v in &mut c {
                *v += (1.0 - *v) * white;
            }
            let at = (y * S + x) * 4;
            px[at] = (c[0] * 255.0) as u8;
            px[at + 1] = (c[1] * 255.0) as u8;
            px[at + 2] = (c[2] * 255.0) as u8;
            px[at + 3] = (a * 255.0) as u8;
        }
    }
    Image::from_rgba(S as u32, S as u32, px).expect("icône de la grille")
}

fn hsv(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (r + m, g + m, b + m)
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    scene: &mut Scene,
    area: Rect,
    time: f32,
    texts: &mut TextCache,
    remote: &RemoteImages,
    icons: &mut Vec<(&'static str, Image)>,
    grid: &mut HashMap<usize, Image>,
    stats: Option<DrawStats>,
) {
    if icons.is_empty() {
        for (name, svg) in SVG_ICONS {
            if let Ok(image) = Image::svg(svg.as_bytes()) {
                icons.push((name, image));
            }
        }
    }
    let left_w = (area.w * 0.48).max(80.0);
    let x0 = area.x;
    let mut y = area.y + 2.0;

    // 1. Les icônes SVG, rendues à chaque taille (nettes), teintes différentes.
    y += say(scene, texts, [x0, y], "Icônes SVG — rendues à la taille du dessin", 8.5, Face::Strong, VIOLET)[1] + 4.0;
    let tints = [TEXT, VIOLET, GREEN, AMBER, Color::argb(0xFF22D3EE), Color::argb(0xFFFFFFFF)];
    let mut x = x0;
    for (k, (_, image)) in icons.iter().enumerate() {
        let tint = if k == 5 { Color::argb(0xFFFFFFFF) } else { tints[k % tints.len()] };
        scene.push_image(ImageQuad::new(Rect::new(x, y, 24.0, 24.0), image).tint(tint));
        x += 30.0;
    }
    y += 30.0;
    let mut x = x0;
    for size in [8.0, 12.0, 16.0, 32.0, 48.0] {
        if let Some((_, logo)) = icons.last() {
            scene.push_image(ImageQuad::new(Rect::new(x, y + 48.0 - size, size, size), logo));
        }
        x += size + 8.0;
    }
    // Une icône estompée et une qui grandit et rétrécit (rendue à chaque taille).
    if let Some((_, star)) = icons.get(3) {
        scene.push_image(ImageQuad::new(Rect::new(x, y + 24.0, 24.0, 24.0), star).tint(AMBER.with_alpha(0.35)));
        let s = 16.0 + ((time * 1.5).sin() * 0.5 + 0.5) * 24.0;
        scene.push_image(ImageQuad::new(Rect::new(x + 32.0 + (40.0 - s) / 2.0, y + 48.0 - s, s, s), star).tint(AMBER));
    }
    y += 58.0;

    // 2. Les images distantes : chargées sur un autre fil, dessinées quand elles arrivent.
    y += say(scene, texts, [x0, y], "Images distantes", 8.5, Face::Strong, VIOLET)[1] + 4.0;
    let mut x = x0;
    for (k, (name, url)) in REMOTE.iter().enumerate() {
        let slot = Rect::new(x, y, 40.0, 40.0);
        let radius = if k == 0 { 20.0 } else { 9.0 };
        let (state, color) = match remote.get(url) {
            Remote::Ready(image) => {
                scene.push_image(ImageQuad::new(slot, &image).radius(radius));
                (format!("prête, {}×{}", image.size()[0], image.size()[1]), GREEN)
            }
            Remote::Loading => {
                let pulse = (time * 4.0).sin() * 0.15 + 0.35;
                scene.push(Quad::new(slot, Fill::Solid(CARD_HIGH.with_alpha(pulse + 0.5))).radius(radius));
                ("chargement…".to_string(), MUTED)
            }
            Remote::Failed(why) => {
                scene.push(Quad::new(slot, Fill::Solid(CARD)).radius(radius).border(1.0, RED.with_alpha(0.6)));
                (format!("échec : {why}"), RED)
            }
        };
        say(scene, texts, [x, y + 43.0], name, 6.5, Face::Strong, TEXT);
        let laid = texts.get(&state, &TextStyle::new(6.0, Face::Body), Some((left_w / 3.0 - 6.0).max(20.0)));
        scene.push_text([x, y + 52.0], &laid, color);
        x += left_w / 3.0;
    }

    // 3. La grille qui défile : 1 200 icônes, beaucoup plus que l'atlas n'en garde.
    let gx = area.x + left_w + 14.0;
    let gw = (area.x + area.w - gx).max(40.0);
    let mut gy = area.y + 2.0;
    gy += say(scene, texts, [gx, gy], "Atlas : 1 200 icônes de 64 px qui défilent", 8.5, Face::Strong, VIOLET)[1] + 2.0;
    let atlas = match stats {
        Some(s) => format!("Atlas des images : {} page(s) de 1026 texels · {} sorties pour faire de la place", s.image_pages, s.image_evictions),
        None => "Moteur de repli : chaque icône est remplacée par sa couleur moyenne".to_string(),
    };
    let laid = texts.get(&atlas, &TextStyle::new(6.5, Face::Body), Some(gw));
    scene.push_text([gx, gy], &laid, MUTED);
    gy += laid.size[1] + 4.0;
    let frame = Rect::new(gx, gy, gw, (area.y + area.h - gy).max(20.0));
    scene.push(Quad::new(frame, Fill::Solid(CARD)).radius(12.0).border(1.0, LINE));
    const CELL: f32 = 20.0;
    let cols = ((frame.w - 8.0) / CELL).floor().max(1.0) as usize;
    let offset = time * 3.0 * CELL;
    let first_row = (offset / CELL).floor() as usize;
    let rows = (frame.h / CELL).ceil() as usize + 1;
    let mut visible = Vec::with_capacity(cols * rows);
    scene.push_clip_rounded(frame.inset(1.0), 11.0);
    for r in 0..rows {
        let row_index = first_row + r;
        let y = frame.y + 4.0 + row_index as f32 * CELL - offset;
        for c in 0..cols {
            let index = (row_index * cols + c) % GRID_ICONS;
            visible.push(index);
            let image = grid.entry(index).or_insert_with(|| grid_icon(index));
            scene.push_image(ImageQuad::new(Rect::new(frame.x + 4.0 + c as f32 * CELL, y, CELL - 3.0, CELL - 3.0), image));
        }
    }
    scene.pop_clip();
    grid.retain(|index, _| visible.contains(index));
}
