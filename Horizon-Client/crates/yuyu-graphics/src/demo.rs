//! L'écran de tests de la bibliothèque (feuille-de-route.md § 2.3) : le même dans le jeu et dans
//! l'aperçu hors jeu, pour comparer les moteurs (GPU, repli) et les portes.
//!
//! Trois pages, mises en page par Taffy ([`crate::layout`]), texte compris :
//!
//! - **Quads** : rayons différents par coin, contours, ombres, dégradés de 2 à 8 arrêts, radial,
//!   très petits rectangles, couleurs translucides ;
//! - **Scène** : des calques superposés — une liste déroulante par-dessus un panneau texté, une
//!   bulle par-dessus la liste, une carte qui glisse entre deux autres. Si le texte était dessiné
//!   dans un lot à part, celui du panneau traverserait la liste ;
//! - **Texte** : tailles, graisses, langues (accents, polonais, cyrillique), retour à la ligne,
//!   alignements, et un texte qui défile dans un cadre découpé.

use std::sync::Arc;

use crate::layout::style::{column, grow, padding, row, sized, text as text_style};
use crate::layout::taffy::prelude::{length, AlignItems, JustifyContent, NodeId, Size, Style};
use crate::layout::Layout;
use crate::scene::{Color, Fill, Quad, Rect, Scene, Shadow};
use crate::text::{Face, TextAlign, TextCache, TextLayout, TextStyle};

const VIOLET: Color = Color::argb(0xFF8B5CF6);
const PANEL: Color = Color::argb(0xF0181622);
const CARD: Color = Color::argb(0xFF221E33);
const CARD_HIGH: Color = Color::argb(0xFF2E2846);
const TEXT: Color = Color::argb(0xFFE8E6F0);
const MUTED: Color = Color::argb(0xFF8A8698);
const LINE: Color = Color::argb(0x30FFFFFF);
const GREEN: Color = Color::argb(0xFF34D399);
const AMBER: Color = Color::argb(0xFFFBBF24);

/// Une page de l'écran de tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Quads,
    Scene,
    Text,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Quads, Page::Scene, Page::Text];

    pub fn title(self) -> &'static str {
        match self {
            Page::Quads => "Quads",
            Page::Scene => "Scène",
            Page::Text => "Texte",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }
}

/// Une touche qui change de page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Next,
    Previous,
}

/// L'écran de tests et ce qu'il garde d'une image à l'autre (la page, les textes mis en forme).
#[derive(Default)]
pub struct Demo {
    page: Option<Page>,
    texts: TextCache,
}

impl Demo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn page(&self) -> Page {
        self.page.unwrap_or(Page::Quads)
    }

    pub fn set_page(&mut self, page: Page) {
        self.page = Some(page);
    }

    pub fn key(&mut self, key: Key) {
        let n = Page::ALL.len();
        let i = self.page().index();
        let next = match key {
            Key::Next => (i + 1) % n,
            Key::Previous => (i + n - 1) % n,
        };
        self.page = Some(Page::ALL[next]);
    }

    /// Ajoute l'écran à `scene` (taille de l'interface `size`). `time` en secondes (ce qui bouge),
    /// `footer` : ce que l'hôte veut afficher en bas (le moteur, la porte).
    pub fn draw(&mut self, scene: &mut Scene, size: [f32; 2], time: f32, footer: &str) {
        let page = self.page();
        let texts = &mut self.texts;
        let [w, h] = size;
        let pw = (w - 24.0).clamp(10.0, 600.0);
        let ph = (h - 24.0).clamp(10.0, 340.0);

        // Le cadre : en-tête (titre, onglets), contenu, pied.
        let mut layout = Layout::new();
        let title = layout.text(text_style(), "YuyuFrame — bibliothèque graphique", TextStyle::new(10.0, Face::Display));
        let mut tabs = Vec::new();
        for p in Page::ALL {
            let tab = layout.text(padding(Style::default(), 0.0), p.title(), TextStyle::new(8.0, Face::Strong));
            let pill = layout.node(Style { padding: pad(8.0, 3.0), ..Style::default() }, &[tab]);
            tabs.push((p, pill, tab));
        }
        let tab_nodes: Vec<NodeId> = tabs.iter().map(|(_, pill, _)| *pill).collect();
        let tab_row = layout.node(row(4.0), &tab_nodes);
        let spacer = layout.leaf(grow(Style::default()));
        let header = layout.node(row(8.0), &[title, spacer, tab_row]);
        let content = layout.leaf(grow(Style::default()));
        let foot_text = layout.text(text_style(), footer, TextStyle::new(7.0, Face::Body));
        let foot_spacer = layout.leaf(grow(Style::default()));
        let hint = layout.text(text_style(), "← → : changer de page", TextStyle::new(7.0, Face::Body));
        let foot = layout.node(row(8.0), &[foot_text, foot_spacer, hint]);
        let panel = layout.node(Style { size: Size { width: length(pw), height: length(ph) }, ..padding(column(8.0), 12.0) }, &[header, content, foot]);
        let root = layout.node(
            Style {
                size: Size { width: length(w), height: length(h) },
                justify_content: Some(JustifyContent::CENTER),
                align_items: Some(AlignItems::CENTER),
                ..Style::default()
            },
            &[panel],
        );
        layout.compute(root, size, texts);

        let panel_rect = layout.rect(panel);
        scene.push(
            Quad::new(panel_rect, Fill::Solid(PANEL))
                .radius(12.0)
                .border(1.0, Color::argb(0x40FFFFFF))
                .shadow(Shadow { offset: [0.0, 8.0], blur: 28.0, spread: 0.0, color: Color::argb(0xB0000000) }),
        );
        push_text(scene, &layout, title, texts, TEXT);
        for (p, pill, tab) in &tabs {
            let active = *p == page;
            let fill = if active { Fill::Linear { angle: 0.0, stops: vec![(0.0, VIOLET), (1.0, Color::argb(0xFF6D7CF7))] } } else { Fill::Solid(CARD) };
            scene.push(Quad::new(layout.rect(*pill), fill).radius(99.0));
            push_text(scene, &layout, *tab, texts, if active { Color::argb(0xFFFFFFFF) } else { MUTED });
        }
        let header_rect = layout.rect(header);
        scene.push(Quad::new(Rect::new(panel_rect.x + 12.0, header_rect.y + header_rect.h + 3.5, panel_rect.w - 24.0, 1.0), Fill::Solid(LINE)));
        push_text(scene, &layout, foot_text, texts, MUTED);
        push_text(scene, &layout, hint, texts, MUTED);

        let area = layout.rect(content);
        scene.push_clip(area);
        match page {
            Page::Quads => quads(scene, area, time),
            Page::Scene => layers(scene, area, time, texts),
            Page::Text => text_page(scene, area, time, texts),
        }
        scene.pop_clip();
        texts.end_frame();
    }
}

fn pad(x: f32, y: f32) -> crate::layout::taffy::Rect<crate::layout::taffy::LengthPercentage> {
    crate::layout::taffy::Rect { left: length(x), right: length(x), top: length(y), bottom: length(y) }
}

/// Le texte d'une boîte de texte, à sa place.
fn push_text(scene: &mut Scene, layout: &Layout, node: NodeId, texts: &mut TextCache, color: Color) {
    if let Some(laid) = layout.text_of(node, texts) {
        let rect = layout.rect(node);
        scene.push_text([rect.x, rect.y], &laid, color);
    }
}

fn label(texts: &mut TextCache, text: &str, size: f32, face: Face) -> Arc<TextLayout> {
    texts.get(text, &TextStyle::new(size, face), None)
}

/// La page des quads.
fn quads(scene: &mut Scene, area: Rect, time: f32) {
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

/// La page des calques : chaque calque est poussé dans l'ordre où il doit apparaître, texte compris.
fn layers(scene: &mut Scene, area: Rect, time: f32, texts: &mut TextCache) {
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
        let color = if i == 3 { Color::argb(0xFFF87171) } else { TEXT };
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

/// La page du texte.
fn text_page(scene: &mut Scene, area: Rect, time: f32, texts: &mut TextCache) {
    const SIZES: [f32; 6] = [7.0, 8.0, 10.0, 12.0, 16.0, 20.0];
    const LANGUAGES: [&str; 6] = [
        "Français : Ça, été, où, œuvre — à bientôt !",
        "Deutsch : Größe, Straße, Übung",
        "Polski : Zażółć gęślą jaźń",
        "Русский : Съешь же ещё этих булок",
        "Español : ¿Qué tal, señor? ¡Olé!",
        "Português : Ação, coração, não",
    ];
    let mut layout = Layout::new();
    let mut colored: Vec<(NodeId, Color)> = Vec::new();
    let mut add = |layout: &mut Layout, text: &str, style: TextStyle, color: Color| {
        let node = layout.text(text_style(), text, style);
        colored.push((node, color));
        node
    };

    // Colonne de gauche : tailles et graisses.
    let mut left = vec![add(&mut layout, "Tailles", TextStyle::new(9.0, Face::Strong), VIOLET)];
    for size in SIZES {
        left.push(add(&mut layout, &format!("{size} px — Portez ce vieux whisky"), TextStyle::new(size, Face::Body), TEXT));
    }
    left.push(add(&mut layout, "Graisses", TextStyle::new(9.0, Face::Strong), VIOLET));
    left.push(add(&mut layout, "Geist Regular : le texte courant", TextStyle::new(10.0, Face::Body), TEXT));
    left.push(add(&mut layout, "Geist SemiBold : les libellés", TextStyle::new(10.0, Face::Strong), TEXT));
    left.push(add(&mut layout, "UNBOUNDED : LES TITRES", TextStyle::new(10.0, Face::Display), TEXT));
    let left_col = layout.node(grow(column(4.0)), &left);

    // Colonne de droite : langues, paragraphe, défilement.
    let mut right = vec![add(&mut layout, "Langues", TextStyle::new(9.0, Face::Strong), VIOLET)];
    for line in LANGUAGES {
        right.push(add(&mut layout, line, TextStyle::new(8.0, Face::Body), TEXT));
    }
    right.push(add(&mut layout, "Retour à la ligne et alignements", TextStyle::new(9.0, Face::Strong), VIOLET));
    let paragraph = "Le texte revient à la ligne dans la largeur de sa colonne, que Taffy lui donne. Il se mesure avec la même mise en forme que celle qui le dessine.";
    right.push(add(&mut layout, paragraph, TextStyle::new(7.5, Face::Body), MUTED));
    right.push(add(&mut layout, "Centré, dans toute la largeur", TextStyle::new(8.0, Face::Strong).align(TextAlign::Center), TEXT));
    right.push(add(&mut layout, "À droite", TextStyle::new(8.0, Face::Body).align(TextAlign::Right), TEXT));
    let scroller = layout.leaf(Style { size: Size { width: crate::layout::taffy::prelude::auto(), height: length(40.0) }, flex_shrink: 0.0, ..Style::default() });
    right.push(scroller);
    let right_col = layout.node(grow(column(4.0)), &right);

    let root = layout.node(Style { size: Size { width: length(area.w), height: length(area.h) }, align_items: Some(AlignItems::START), ..row(16.0) }, &[left_col, right_col]);
    layout.compute(root, [area.w, area.h], texts);

    for (node, color) in colored {
        if let Some(laid) = layout.text_of(node, texts) {
            let r = layout.rect(node);
            scene.push_text([area.x + r.x, area.y + r.y], &laid, color);
        }
    }

    // Un texte qui défile dans un cadre découpé.
    let frame = layout.rect(scroller);
    let frame = Rect::new(area.x + frame.x, area.y + frame.y, frame.w, frame.h);
    scene.push(Quad::new(frame, Fill::Solid(CARD)).radius(8.0).border(1.0, LINE));
    let long = "Ce texte défile dans un cadre : ce qui sort du cadre est découpé par le GPU (rectangle de découpe) ou par le jeu (moteur de repli). Les lignes passent sous le bord sans le traverser. Puis tout recommence, en boucle.";
    let laid = texts.get(long, &TextStyle::new(7.5, Face::Body), Some((frame.w - 16.0).max(10.0)));
    let travel = laid.size[1] + frame.h;
    let offset = (time * 8.0) % travel;
    let inner = frame.inset(1.0);
    scene.push_clip(inner);
    scene.push_text([frame.x + 8.0, frame.y + frame.h - offset], &laid, TEXT);
    scene.pop_clip();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Primitive;

    #[test]
    fn chaque_page_se_dessine_et_reste_dans_l_ecran() {
        for size in [[640.0, 360.0], [427.0, 240.0], [960.0, 540.0]] {
            for page in Page::ALL {
                let mut demo = Demo::new();
                demo.set_page(page);
                let mut scene = Scene::new(size);
                demo.draw(&mut scene, size, 1.0, "Moteur : essai");
                assert!(scene.len() > 10, "{page:?}");
                let texts = scene.items().iter().filter(|i| matches!(i, Primitive::Text(_))).count();
                assert!(texts >= 4, "{page:?} : {texts} textes");
                let (mut pushes, mut pops) = (0, 0);
                for item in scene.items() {
                    match item {
                        Primitive::Quad(q) => assert!(q.rect.x >= -1.0 && q.rect.y >= -1.0, "{page:?} {q:?}"),
                        Primitive::ClipPush(_) => pushes += 1,
                        Primitive::ClipPop => pops += 1,
                        Primitive::Text(_) => {}
                    }
                }
                assert_eq!(pushes, pops, "découpes équilibrées");
            }
        }
    }

    #[test]
    fn les_touches_font_le_tour_des_pages() {
        let mut demo = Demo::new();
        assert_eq!(demo.page(), Page::Quads);
        demo.key(Key::Previous);
        assert_eq!(demo.page(), Page::Text);
        demo.key(Key::Next);
        demo.key(Key::Next);
        assert_eq!(demo.page(), Page::Scene);
    }

    #[test]
    fn la_liste_passe_au_dessus_du_texte_du_panneau() {
        let mut demo = Demo::new();
        demo.set_page(Page::Scene);
        let mut scene = Scene::new([640.0, 360.0]);
        demo.draw(&mut scene, [640.0, 360.0], 0.0, "");
        // Le fond de la liste vient après le texte des statuts du panneau.
        let items = scene.items();
        let status = items.iter().position(|i| matches!(i, Primitive::Text(t) if t.layout.lines.iter().any(|l| l.text.contains("Dans le menu")))).unwrap();
        let menu = items.iter().position(|i| matches!(i, Primitive::Quad(q) if q.fill == Fill::Solid(Color::argb(0xFF14121E)))).unwrap();
        assert!(menu > status);
    }
}
