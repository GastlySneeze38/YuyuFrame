//! La page des calques : chaque calque est poussé dans l'ordre où il doit apparaître, texte compris.

use yuyu_graphics::layout::style::{column, grow, padding, row, sized, text as text_style};
use yuyu_graphics::layout::taffy::prelude::{length, NodeId, Size, Style};
use yuyu_graphics::{Color, Face, Fill, Layout, Quad, Rect, Scene, Shadow, TextCache, TextStyle};

use crate::ui::{label, AMBER, CARD, GREEN, LINE, MUTED, RED, TEXT, VIOLET};

pub fn draw(scene: &mut Scene, area: Rect, time: f32, texts: &mut TextCache) {
    // 1. Un panneau d'amis, mis en page par Taffy.
    const FRIENDS: [(&str, &str, bool); 8] = [
        ("Ghasty", "En duel · masse · 3 – 1", true),
        ("Mireille", "Sur play.yuyuframe.eu", true),
        ("Nikolaï", "Dans le menu principal", true),
        ("Zoé", "Absente depuis 12 min", false),
        ("Paweł", "Survie · 26.3", true),
        ("Léonie", "En jeu sur Horizon", true),
        ("Hugo", "Hors ligne", false),
        ("Ana", "Hors ligne", false),
    ];
    let panel_w = (area.w * 0.52).max(60.0);
    let mut layout = Layout::new();
    let heading = layout.text(text_style(), "Amis — 5 en ligne", TextStyle::new(9.0, Face::Strong));
    let mut rows = vec![heading];
    let mut entries = Vec::new();
    for (name, status, online) in FRIENDS {
        let dot = layout.leaf(sized(6.0, 6.0));
        let name_node = layout.text(text_style(), name, TextStyle::new(8.0, Face::Strong));
        let status_node = layout.text(grow(text_style()), status, TextStyle::new(7.0, Face::Body));
        let line = layout.node(row(6.0), &[dot, name_node, status_node]);
        rows.push(line);
        entries.push((dot, name_node, status_node, online));
    }
    let panel = layout.node(Style { size: Size { width: length(panel_w), height: length(area.h) }, ..padding(column(5.0), 10.0) }, &rows);
    let root = layout.node(Style { size: Size { width: length(area.w), height: length(area.h) }, ..row(0.0) }, &[panel]);
    layout.compute(root, [area.w, area.h], texts);
    let offset = |r: Rect| Rect::new(r.x + area.x, r.y + area.y, r.w, r.h);

    scene.push(Quad::new(offset(layout.rect(panel)), Fill::Solid(CARD)).radius(10.0).border(1.0, LINE));
    let place = |scene: &mut Scene, layout: &Layout, texts: &mut TextCache, node: NodeId, color: Color| {
        if let Some(laid) = layout.text_of(node, texts) {
            let r = offset(layout.rect(node));
            scene.push_text([r.x, r.y], &laid, color);
        }
    };
    place(scene, &layout, texts, heading, TEXT);
    for (dot, name, status, online) in &entries {
        scene.push(Quad::new(offset(layout.rect(*dot)), Fill::Solid(if *online { GREEN } else { MUTED })).radius(3.0));
        place(scene, &layout, texts, *name, if *online { TEXT } else { MUTED });
        place(scene, &layout, texts, *status, MUTED);
    }

    // 2. Une liste déroulante par-dessus le panneau, sur le texte des statuts.
    let menu_items = ["Inviter sur mon serveur", "Voir le profil", "Rejoindre la partie", "Retirer des amis"];
    let menu = Rect::new(area.x + panel_w * 0.42, area.y + 30.0, 118.0, 12.0 + menu_items.len() as f32 * 15.0);
    scene.push(
        Quad::new(menu, Fill::Solid(Color::argb(0xFF14121E)))
            .radius(8.0)
            .border(1.0, Color::argb(0x50FFFFFF))
            .shadow(Shadow { offset: [0.0, 6.0], blur: 18.0, spread: 0.0, color: Color::argb(0xC0000000) }),
    );
    for (i, item) in menu_items.iter().enumerate() {
        let y = menu.y + 6.0 + i as f32 * 15.0;
        if i == 1 {
            scene.push(Quad::new(Rect::new(menu.x + 4.0, y, menu.w - 8.0, 14.0), Fill::Solid(VIOLET.with_alpha(0.35))).radius(5.0));
        }
        let color = if i == 3 { RED } else { TEXT };
        let laid = label(texts, item, 8.0, Face::Body);
        scene.push_text([menu.x + 10.0, y + (14.0 - laid.size[1]) / 2.0], &laid, color);
    }

    // 3. Trois cartes empilées, et une quatrième qui glisse entre la deuxième et la troisième.
    let stack_x = area.x + panel_w + 18.0;
    let stack_w = (area.x + area.w - stack_x - 34.0).max(40.0);
    let colors = [Color::argb(0xFF312A4D), Color::argb(0xFF3D2F5E), Color::argb(0xFF4A3670)];
    let card = |scene: &mut Scene, texts: &mut TextCache, i: usize, rect: Rect, fill: Color, title: &str| {
        scene.push(
            Quad::new(rect, Fill::Solid(fill))
                .radius(9.0)
                .border(1.0, Color::argb(0x30FFFFFF))
                .shadow(Shadow { offset: [0.0, 4.0], blur: 12.0, spread: 0.0, color: Color::argb(0x90000000) }),
        );
        let heading = label(texts, title, 9.0, Face::Strong);
        scene.push_text([rect.x + 10.0, rect.y + 8.0], &heading, TEXT);
        let body = texts.get(
            "Le texte de chaque carte est caché par la carte suivante, comme son fond.",
            &TextStyle::new(7.0, Face::Body),
            Some(rect.w - 20.0),
        );
        scene.push_text([rect.x + 10.0, rect.y + 8.0 + heading.size[1] + 3.0], &body, if i == 3 { Color::argb(0xFF1A1530) } else { MUTED });
    };
    let rect_at = |i: f32| Rect::new(stack_x + i * 10.0, area.y + 6.0 + i * 26.0, stack_w, 64.0);
    card(scene, texts, 0, rect_at(0.0), colors[0], "Carte 1, au fond");
    card(scene, texts, 1, rect_at(1.0), colors[1], "Carte 2");
    // La carte qui glisse : au-dessus du panneau et de la 2, sous la 3 ; elle dépasse à gauche.
    let slide = (time * 0.8).sin() * 0.5 + 0.5;
    let moving = Rect::new(stack_x - 46.0 + slide * 36.0, area.y + 6.0 + 1.5 * 26.0, stack_w * 0.7, 58.0);
    card(scene, texts, 3, moving, AMBER, "Entre 2 et 3");
    card(scene, texts, 2, rect_at(2.0), colors[2], "Carte 3, au-dessus");

    // 4. Une bulle par-dessus tout le reste.
    let bubble_text = label(texts, "Ouvre sa fiche : bannière, rang, vitrine", 7.0, Face::Body);
    let bubble = Rect::new(menu.x + menu.w - 20.0, menu.y + 14.0, bubble_text.size[0] + 14.0, bubble_text.size[1] + 8.0);
    scene.push(
        Quad::new(bubble, Fill::Solid(Color::argb(0xFF3B3355)))
            .radius(6.0)
            .border(1.0, Color::argb(0x40FFFFFF))
            .shadow(Shadow { offset: [0.0, 3.0], blur: 10.0, spread: 0.0, color: Color::argb(0xA0000000) }),
    );
    scene.push_text([bubble.x + 7.0, bubble.y + 4.0], &bubble_text, Color::argb(0xFFFFFFFF));
}
