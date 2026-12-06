//! La page du verre : trois cartes en verre dépoli et une pilule qui glisse.

use yuyuframe_gui::{Color, DrawStats, Face, Fill, Glass, Quad, Rect, Scene, Shadow, TextCache, TextStyle};

use crate::ui::{label, say, MUTED, VIOLET};

pub fn draw(scene: &mut Scene, area: Rect, time: f32, texts: &mut TextCache, stats: Option<DrawStats>) {
    let x0 = area.x;
    let mut y = area.y + 2.0;
    y += say(scene, texts, [x0, y], "Verre dépoli", 8.5, Face::Strong, VIOLET)[1] + 3.0;
    let status = match stats {
        Some(s) if s.backdrop => format!(
            "Fond lu : l'image du jeu est copiée et floutée une fois ({} passes) pour les {} panneaux. Le flou ne voit que le jeu, pas l'interface dessinée avant.",
            s.blur_passes, s.glass
        ),
        Some(_) => "La porte ne donne pas de fond lisible : les panneaux sont dessinés opaques.".to_string(),
        None => "Moteur de repli : les panneaux sont dessinés opaques.".to_string(),
    };
    let laid = texts.get(&status, &TextStyle::new(7.0, Face::Body), Some(area.w));
    scene.push_text([x0, y], &laid, MUTED);
    y += laid.size[1] + 8.0;

    // Trois cartes, trois voiles : clair, sombre, violet.
    let cards = [("Clair", Color::argb(0x26FFFFFF), "Presque rien devant le monde flouté."), ("Sombre", Color::argb(0x9910101A), "Le voile des panneaux du client."), ("Violet", Color::argb(0x598B5CF6), "Une teinte d'accent, saturée.")];
    // Écartées des bords de la zone de contenu, qui découpe : leurs ombres resteraient coupées net.
    let margin = 8.0;
    let card_w = ((area.w - 2.0 * margin - 2.0 * 10.0) / 3.0).max(30.0);
    let card_h = (area.h * 0.42).clamp(40.0, 90.0);
    for (k, (name, tint, line)) in cards.iter().enumerate() {
        let rect = Rect::new(x0 + margin + k as f32 * (card_w + 10.0), y, card_w, card_h);
        scene.push(Quad::new(rect, Fill::Solid(Color::TRANSPARENT)).radius(10.0).shadow(Shadow { offset: [0.0, 4.0], blur: 14.0, spread: 0.0, color: Color::argb(0x80000000) }));
        scene.push_glass(Glass::new(rect).radius(10.0).tint(*tint).blur(14.0).border(1.0, Color::argb(0x4DFFFFFF)));
        say(scene, texts, [rect.x + 10.0, rect.y + 8.0], name, 10.0, Face::Display, Color::argb(0xFFFFFFFF));
        let body = texts.get(line, &TextStyle::new(7.0, Face::Body), Some(rect.w - 20.0));
        scene.push_text([rect.x + 10.0, rect.y + 26.0], &body, Color::argb(0xE6FFFFFF));
    }
    y += card_h + 12.0;

    // Une pilule qui glisse : le flou suit ce qui est derrière elle à chaque image.
    let track = Rect::new(x0, y, area.w, (area.y + area.h - y).max(20.0));
    let pill_w = 120.0f32.min(track.w);
    let t = (time * 0.7).sin() * 0.5 + 0.5;
    let pill = Rect::new(track.x + t * (track.w - pill_w), track.y + 4.0, pill_w, 26.0);
    scene.push_glass(Glass::new(pill).radius(13.0).tint(Color::argb(0x3DFFFFFF)).blur(10.0).border(1.0, Color::argb(0x66FFFFFF)));
    let label_size = label(texts, "Je glisse", 8.0, Face::Strong).size;
    say(scene, texts, [pill.x + (pill.w - label_size[0]) / 2.0, pill.y + (pill.h - label_size[1]) / 2.0], "Je glisse", 8.0, Face::Strong, Color::argb(0xFFFFFFFF));
}
