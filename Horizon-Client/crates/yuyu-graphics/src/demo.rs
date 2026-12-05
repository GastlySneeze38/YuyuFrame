//! L'écran de tests de la bibliothèque (feuille-de-route.md § 2.3) : le même dans le jeu et dans
//! l'aperçu hors jeu, pour comparer les moteurs (GPU, repli) et les portes.
//!
//! Six pages, mises en page par Taffy ([`crate::layout`]), texte compris :
//!
//! - **Quads** : rayons différents par coin, contours, ombres, dégradés de 2 à 8 arrêts, radial,
//!   très petits rectangles, couleurs translucides ;
//! - **Scène** : des calques superposés — une liste déroulante par-dessus un panneau texté, une
//!   bulle par-dessus la liste, une carte qui glisse entre deux autres. Si le texte était dessiné
//!   dans un lot à part, celui du panneau traverserait la liste ;
//! - **Texte** : tailles, graisses, langues (accents, polonais, cyrillique), retour à la ligne,
//!   alignements, et un texte qui défile dans un cadre à découpe arrondie ;
//! - **Images** : icônes SVG à plusieurs tailles et teintes, images distantes (chargement, échec),
//!   et 1 200 icônes qui défilent pour forcer l'atlas à en sortir ;
//! - **Verre** : le panneau lui-même et des cartes en verre dépoli, une pilule qui glisse ;
//! - **Échelle** : règle, traits d'un demi, d'un et de deux pixels, damier au pixel de la cible,
//!   découpe arrondie, et l'échelle lue.
//!
//! En pied, le compteur : ce que l'image précédente a coûté (quads, lettres, images, verre, appels
//! de dessin, passes de flou, temps processeur et carte graphique).

use std::collections::HashMap;
use std::sync::Arc;

use crate::image::{Image, Remote, RemoteImages};
use crate::layout::style::{column, grow, padding, row, sized, text as text_style};
use crate::layout::taffy::prelude::{length, AlignItems, JustifyContent, NodeId, Size, Style};
use crate::layout::Layout;
use crate::scene::{Color, Fill, Glass, ImageQuad, Quad, Rect, Scene, Shadow};
use crate::stats::DrawStats;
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
const RED: Color = Color::argb(0xFFF87171);

/// Une page de l'écran de tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Quads,
    Scene,
    Text,
    Images,
    Glass,
    Scale,
}

impl Page {
    pub const ALL: [Page; 6] = [Page::Quads, Page::Scene, Page::Text, Page::Images, Page::Glass, Page::Scale];

    pub fn title(self) -> &'static str {
        match self {
            Page::Quads => "Quads",
            Page::Scene => "Scène",
            Page::Text => "Texte",
            Page::Images => "Images",
            Page::Glass => "Verre",
            Page::Scale => "Échelle",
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

/// Ce que l'hôte sait de l'image : le moteur et la porte (pour le pied), et ce qu'a coûté l'image
/// précédente si le GPU l'a dessinée (pour le compteur et la page Échelle).
#[derive(Clone, Copy, Debug)]
pub struct FrameInfo<'a> {
    pub engine: &'a str,
    pub door: &'a str,
    pub stats: Option<DrawStats>,
}

/// Les icônes 64×64 qui défilent sur la page Images : assez pour que l'atlas doive en sortir.
const GRID_ICONS: usize = 1200;

/// L'écran de tests et ce qu'il garde d'une image à l'autre.
#[derive(Default)]
pub struct Demo {
    page: Option<Page>,
    texts: TextCache,
    remote: RemoteImages,
    /// Les icônes SVG, faites à la première visite de la page Images.
    icons: Vec<(&'static str, Image)>,
    /// Les icônes de la grille qui défile, faites quand elles entrent à l'écran, oubliées quand elles
    /// en sortent.
    grid: HashMap<usize, Image>,
    /// Le texte du compteur, rafraîchi quatre fois par seconde (lisible, et peu de textes à mettre
    /// en forme).
    counter: (f32, String),
    /// Le compteur a été écrit avec les statistiques du GPU.
    counter_gpu: bool,
}

impl Demo {
    pub fn new() -> Self {
        Self::default()
    }

    /// Avec un autre chargeur d'images distantes (celui du client, qui passe par le launcher…).
    pub fn with_remote(remote: RemoteImages) -> Self {
        Self { remote, ..Self::default() }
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

    /// Ajoute l'écran à `scene` (taille de l'interface `size`). `time` en secondes (ce qui bouge).
    pub fn draw(&mut self, scene: &mut Scene, size: [f32; 2], time: f32, info: &FrameInfo<'_>) {
        let page = self.page();
        // Rafraîchi aussi dès que le moteur change (GPU ↔ repli) : le compteur ne doit pas dire
        // « repli » un quart de seconde de trop.
        let engine_changed = self.counter_gpu != info.stats.is_some();
        if engine_changed || time - self.counter.0 >= 0.25 || self.counter.1.is_empty() || time < self.counter.0 {
            self.counter = (time, counter_text(info.stats));
            self.counter_gpu = info.stats.is_some();
        }
        let [w, h] = size;
        let pw = (w - 24.0).clamp(10.0, 620.0);
        let ph = (h - 24.0).clamp(10.0, 360.0);
        let footer = format!("Moteur : {} · porte : {}", info.engine, info.door);

        // Le cadre : en-tête (titre, onglets), contenu, pied (moteur, compteur).
        let texts = &mut self.texts;
        let mut layout = Layout::new();
        let title = layout.text(text_style(), "YuyuFrame — bibliothèque graphique", TextStyle::new(10.0, Face::Display));
        let mut tabs = Vec::new();
        for p in Page::ALL {
            let tab = layout.text(padding(Style::default(), 0.0), p.title(), TextStyle::new(7.5, Face::Strong));
            let pill = layout.node(Style { padding: pad(6.0, 3.0), ..Style::default() }, &[tab]);
            tabs.push((p, pill, tab));
        }
        let tab_nodes: Vec<NodeId> = tabs.iter().map(|(_, pill, _)| *pill).collect();
        let tab_row = layout.node(row(3.0), &tab_nodes);
        let spacer = layout.leaf(grow(Style::default()));
        let header = layout.node(row(8.0), &[title, spacer, tab_row]);
        let content = layout.leaf(grow(Style::default()));
        let foot_text = layout.text(text_style(), &footer, TextStyle::new(7.0, Face::Body));
        let foot_spacer = layout.leaf(grow(Style::default()));
        let hint = layout.text(text_style(), "← → : changer de page", TextStyle::new(7.0, Face::Body));
        let foot = layout.node(row(8.0), &[foot_text, foot_spacer, hint]);
        let counter = layout.text(text_style(), &self.counter.1, TextStyle::new(6.5, Face::Body));
        let panel = layout.node(Style { size: Size { width: length(pw), height: length(ph) }, ..padding(column(6.0), 12.0) }, &[header, content, foot, counter]);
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
        let shadow = Shadow { offset: [0.0, 8.0], blur: 28.0, spread: 0.0, color: Color::argb(0xB0000000) };
        if page == Page::Glass {
            // Le panneau lui-même en verre : son ombre d'abord, le verre (opaque à l'intérieur)
            // par-dessus.
            scene.push(Quad::new(panel_rect, Fill::Solid(Color::TRANSPARENT)).radius(12.0).shadow(shadow));
            scene.push_glass(Glass::new(panel_rect).radius(12.0).tint(Color::argb(0x8C14121E)).blur(14.0).border(1.0, Color::argb(0x40FFFFFF)));
        } else {
            scene.push(Quad::new(panel_rect, Fill::Solid(PANEL)).radius(12.0).border(1.0, Color::argb(0x40FFFFFF)).shadow(shadow));
        }
        push_text(scene, &layout, title, texts, TEXT);
        for (p, pill, tab) in &tabs {
            let active = *p == page;
            let fill = if active { Fill::Linear { angle: 0.0, stops: vec![(0.0, VIOLET), (1.0, Color::argb(0xFF6D7CF7))] } } else { Fill::Solid(CARD) };
            scene.push(Quad::new(layout.rect(*pill), fill).radius(99.0));
            push_text(scene, &layout, *tab, texts, if active { Color::argb(0xFFFFFFFF) } else { MUTED });
        }
        let header_rect = layout.rect(header);
        scene.push(Quad::new(Rect::new(panel_rect.x + 12.0, header_rect.y + header_rect.h + 2.5, panel_rect.w - 24.0, 1.0), Fill::Solid(LINE)));
        push_text(scene, &layout, foot_text, texts, MUTED);
        push_text(scene, &layout, hint, texts, MUTED);
        push_text(scene, &layout, counter, texts, Color::argb(0xFFB7A8F5));

        let area = layout.rect(content);
        scene.push_clip(area);
        match page {
            Page::Quads => quads(scene, area, time),
            Page::Scene => layers(scene, area, time, texts),
            Page::Text => text_page(scene, area, time, texts),
            Page::Images => images_page(scene, area, time, texts, &self.remote, &mut self.icons, &mut self.grid, info.stats),
            Page::Glass => glass_page(scene, area, time, texts, info.stats),
            Page::Scale => scale_page(scene, area, size, time, texts, info.stats),
        }
        scene.pop_clip();
        texts.end_frame();
    }
}

/// Le texte du compteur.
fn counter_text(stats: Option<DrawStats>) -> String {
    let Some(s) = stats else {
        return "Compteur : image dessinée par le moteur de repli (formes du jeu), rien à mesurer".into();
    };
    let ms = |v: f32| format!("{v:.2}").replace('.', ",");
    let gpu = s.gpu_ms.map_or("—".to_string(), |v| format!("{} ms", ms(v)));
    format!(
        "{} quads · {} lettres · {} images · {} verres · {} appels · {} passes de flou · CPU {} ms · GPU {}",
        s.quads, s.glyphs, s.images, s.glass, s.draw_calls, s.blur_passes, ms(s.cpu_ms), gpu
    )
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

/// Une ligne de texte, coin haut-gauche en `at` ; rend sa taille.
fn say(scene: &mut Scene, texts: &mut TextCache, at: [f32; 2], text: &str, size: f32, face: Face, color: Color) -> [f32; 2] {
    let laid = label(texts, text, size, face);
    scene.push_text(at, &laid, color);
    laid.size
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

    // Un texte qui défile dans un cadre à découpe arrondie : les lignes passent sous les coins.
    let frame = layout.rect(scroller);
    let frame = Rect::new(area.x + frame.x, area.y + frame.y, frame.w, frame.h);
    scene.push(Quad::new(frame, Fill::Solid(CARD)).radius(10.0).border(1.0, LINE));
    let long = "Ce texte défile dans un cadre : ce qui sort du cadre est découpé, coins arrondis compris, par le GPU (ou au rectangle par le jeu, moteur de repli). Les lignes passent sous le bord sans le traverser. Puis tout recommence, en boucle.";
    let laid = texts.get(long, &TextStyle::new(7.5, Face::Body), Some((frame.w - 16.0).max(10.0)));
    let travel = laid.size[1] + frame.h;
    let offset = (time * 8.0) % travel;
    scene.push_clip_rounded(frame.inset(1.0), 9.0);
    scene.push(Quad::new(Rect::new(frame.x, frame.y + frame.h - offset - 6.0, frame.w, 4.0), Fill::Solid(VIOLET.with_alpha(0.6))));
    scene.push_text([frame.x + 4.0, frame.y + frame.h - offset], &laid, TEXT);
    scene.pop_clip();
}

/// Les icônes SVG de la page Images : traits blancs (teintés au dessin), et un logo en couleurs.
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

/// La page des images.
#[allow(clippy::too_many_arguments)]
fn images_page(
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
        Some(s) => format!("Atlas des images : {} texels de côté · {} sorties pour faire de la place", s.image_atlas, s.image_evictions),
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

/// La page du verre.
fn glass_page(scene: &mut Scene, area: Rect, time: f32, texts: &mut TextCache, stats: Option<DrawStats>) {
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

/// La page de l'échelle : ce qui révèle un décalage d'un demi-pixel ou une échelle mal lue.
fn scale_page(scene: &mut Scene, area: Rect, gui: [f32; 2], time: f32, texts: &mut TextCache, stats: Option<DrawStats>) {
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

/// Un nombre sans zéros inutiles, virgule décimale.
fn trim(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Primitive;

    fn info() -> FrameInfo<'static> {
        FrameInfo { engine: "essai", door: "aucune", stats: Some(DrawStats { scale: 2.0, target: [1280, 720], ..DrawStats::default() }) }
    }

    #[test]
    fn chaque_page_se_dessine_et_reste_dans_l_ecran() {
        let remote = RemoteImages::with_fetch(Arc::new(|_| Err("hors ligne".into())));
        for size in [[640.0, 360.0], [427.0, 240.0], [960.0, 540.0]] {
            for page in Page::ALL {
                let mut demo = Demo::with_remote(remote.clone());
                demo.set_page(page);
                let mut scene = Scene::new(size);
                demo.draw(&mut scene, size, 1.0, &info());
                assert!(scene.len() > 10, "{page:?}");
                let texts = scene.items().iter().filter(|i| matches!(i, Primitive::Text(_))).count();
                assert!(texts >= 4, "{page:?} : {texts} textes");
                let (mut pushes, mut pops) = (0, 0);
                for item in scene.items() {
                    match item {
                        Primitive::Quad(q) => assert!(q.rect.x >= -40.0 && q.rect.y >= -40.0, "{page:?} {q:?}"),
                        Primitive::ClipPush(_) => pushes += 1,
                        Primitive::ClipPop => pops += 1,
                        Primitive::Text(_) | Primitive::Image(_) | Primitive::Glass(_) => {}
                    }
                }
                assert_eq!(pushes, pops, "découpes équilibrées");
            }
        }
    }

    #[test]
    fn les_pages_nouvelles_ont_leurs_primitives() {
        let remote = RemoteImages::with_fetch(Arc::new(|_| Err("hors ligne".into())));
        let mut demo = Demo::with_remote(remote);
        let count = |demo: &mut Demo, page: Page, f: fn(&Primitive) -> bool| {
            demo.set_page(page);
            let mut scene = Scene::new([640.0, 360.0]);
            demo.draw(&mut scene, [640.0, 360.0], 2.0, &info());
            scene.items().iter().filter(|i| f(i)).count()
        };
        assert!(count(&mut demo, Page::Images, |i| matches!(i, Primitive::Image(_))) > 60, "icônes et grille");
        assert!(count(&mut demo, Page::Glass, |i| matches!(i, Primitive::Glass(_))) >= 5, "panneau, cartes, pilule");
        assert!(count(&mut demo, Page::Scale, |i| matches!(i, Primitive::ClipPush(c) if c.is_rounded())) >= 1, "découpe arrondie");
    }

    #[test]
    fn les_touches_font_le_tour_des_pages() {
        let mut demo = Demo::new();
        assert_eq!(demo.page(), Page::Quads);
        demo.key(Key::Previous);
        assert_eq!(demo.page(), Page::Scale);
        demo.key(Key::Next);
        demo.key(Key::Next);
        assert_eq!(demo.page(), Page::Scene);
    }

    #[test]
    fn la_liste_passe_au_dessus_du_texte_du_panneau() {
        let mut demo = Demo::new();
        demo.set_page(Page::Scene);
        let mut scene = Scene::new([640.0, 360.0]);
        demo.draw(&mut scene, [640.0, 360.0], 0.0, &info());
        // Le fond de la liste vient après le texte des statuts du panneau.
        let items = scene.items();
        let status = items.iter().position(|i| matches!(i, Primitive::Text(t) if t.layout.lines.iter().any(|l| l.text.contains("Dans le menu")))).unwrap();
        let menu = items.iter().position(|i| matches!(i, Primitive::Quad(q) if q.fill == Fill::Solid(Color::argb(0xFF14121E)))).unwrap();
        assert!(menu > status);
    }

    #[test]
    fn le_compteur_dit_ce_qui_a_ete_dessine() {
        let text = counter_text(Some(DrawStats { quads: 12, glyphs: 340, gpu_ms: Some(0.25), cpu_ms: 0.5, ..DrawStats::default() }));
        assert!(text.contains("12 quads") && text.contains("340 lettres") && text.contains("CPU 0,50 ms") && text.contains("GPU 0,25 ms"), "{text}");
        assert!(counter_text(None).contains("repli"));
        assert_eq!(trim(2.0), "2");
        assert_eq!(trim(1.5), "1,5");
    }
}
