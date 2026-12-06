//! L'écran de tests de la bibliothèque (feuille-de-route.md § 2.3) : le même dans le jeu et dans
//! l'aperçu hors jeu, pour comparer les moteurs (GPU, repli) et les portes.
//!
//! Neuf pages, mises en page par Taffy (`yuyuframe_gui::layout`), texte compris, une par fichier
//! dans `pages/`, choisies **en cliquant sur leur onglet** (ou Tab jusqu'à la barre, puis ←/→) :
//!
//! - **Quads** : rayons différents par coin, contours, ombres, dégradés de 2 à 8 arrêts, radial,
//!   très petits rectangles, couleurs translucides ;
//! - **Formes** : anneaux, losanges, spinner, onde, coche, dégradés, texte du quotidien, calque ;
//! - **Scène** : des calques superposés — une liste déroulante par-dessus un panneau texté, une
//!   bulle par-dessus la liste, une carte qui glisse entre deux autres. Si le texte était dessiné
//!   dans un lot à part, celui du panneau traverserait la liste ;
//! - **Texte** : tailles, graisses, langues (accents, polonais, cyrillique), retour à la ligne,
//!   alignements, et un texte qui défile dans un cadre à découpe arrondie ;
//! - **Images** : icônes SVG à plusieurs tailles et teintes, images distantes (chargement, échec),
//!   et 1 200 icônes qui défilent pour forcer l'atlas à en sortir ;
//! - **Verre** : le panneau lui-même et des cartes en verre dépoli, une pilule qui glisse ;
//! - **Échelle** : règle, traits d'un demi, d'un et de deux pixels, damier au pixel de la cible,
//!   découpe arrondie, et l'échelle lue ;
//! - **Composants** : ceux de `yuyuframe_gui::ui` (boutons, interrupteur, curseur, champ, liste déroulante,
//!   raccourci, couleur, fenêtre, liste qui défile…), branchés sur de vraies valeurs ;
//! - **Contenu** : galerie, places d'attente, grand titre doublé, lien (qui lance des confettis),
//!   document par blocs, personnage en 3D posé et éclairé, tuile en relief, grille où l'on dessine,
//!   vignette des bords.
//!
//! L'hôte donne à chaque image ses entrées (`yuyuframe_gui::ui::Input`, faites par une
//! `yuyuframe_gui::ui::InputQueue`) : survol, clics, molette, touches. En pied, le compteur : ce que l'image
//! précédente a coûté (quads, lettres, images, verre, appels de dessin, passes de flou, temps
//! processeur et carte graphique). Les couleurs et les petites aides de dessin communes aux pages
//! sont dans `ui.rs`.

mod pages;
mod ui;

use std::collections::HashMap;

use yuyuframe_gui::layout::style::{column, grow, padding, row, text as text_style};
use yuyuframe_gui::layout::taffy::prelude::{length, AlignItems, JustifyContent, Size, Style};
use yuyuframe_gui::{Color, DrawStats, Face, Fill, Glass, Image, Layout, Quad, Rect, RemoteImages, Scene, SceneCache, Shadow, TextCache, TextStyle};
use yuyuframe_gui::ui::widgets::tabs;
use yuyuframe_gui::ui::{id, Input, Theme, Ui, UiState};

use ui::{push_text, LINE, MUTED, PANEL, TEXT};

/// Une page de l'écran de tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Quads,
    Shapes,
    Scene,
    Text,
    Images,
    Glass,
    Scale,
    Components,
    Content,
}

impl Page {
    pub const ALL: [Page; 9] = [Page::Quads, Page::Shapes, Page::Scene, Page::Text, Page::Images, Page::Glass, Page::Scale, Page::Components, Page::Content];

    pub fn title(self) -> &'static str {
        match self {
            Page::Quads => "Quads",
            Page::Shapes => "Formes",
            Page::Scene => "Scène",
            Page::Text => "Texte",
            Page::Images => "Images",
            Page::Glass => "Verre",
            Page::Scale => "Échelle",
            Page::Components => "Composants",
            Page::Content => "Contenu",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }
}

/// Ce que l'hôte sait de l'image : le moteur et la porte (pour le pied), ce qu'a coûté l'image
/// précédente si le GPU l'a dessinée (pour le compteur et la page Échelle), et l'échelle de
/// l'interface du jeu (pixels de l'écran par pixel d'interface).
#[derive(Clone, Copy, Debug)]
pub struct FrameInfo<'a> {
    pub engine: &'a str,
    pub door: &'a str,
    pub stats: Option<DrawStats>,
    pub gui_scale: f32,
}

/// L'identifiant de la barre d'onglets.
const TABS: u64 = id("demo.onglets");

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
    /// Les vues qui ne changent pas (le panneau d'amis de la page Scène).
    views: SceneCache,
    /// Ce que l'interface garde (survol, clic, focus, état des composants).
    ui: UiState,
    /// Les thèmes proposés (le premier par défaut) : ceux que l'hôte donne, sinon le thème neutre
    /// de la bibliothèque.
    themes: Vec<(&'static str, Theme)>,
    /// Les valeurs de la page Composants (dont le thème choisi).
    controls: pages::components::Controls,
    /// Ce que garde la page Contenu (galerie, grille, particules, rendus 3D).
    content: pages::content::Content,
}

impl Demo {
    pub fn new() -> Self {
        Self::default()
    }

    /// Avec un autre chargeur d'images distantes (celui du client, qui passe par le launcher…).
    pub fn with_remote(remote: RemoteImages) -> Self {
        Self { remote, ..Self::default() }
    }

    /// Les thèmes que l'écran propose, chacun sous son nom ; le premier est pris d'abord. L'écran
    /// de tests est neutre : c'est son hôte qui lui donne une identité (le client, celle de
    /// YuyuFrame). Une liste vide remet le thème neutre de la bibliothèque.
    pub fn set_themes(&mut self, themes: Vec<(&'static str, Theme)>) {
        self.themes = themes;
        self.controls.theme = 0;
    }

    /// Choisit le thème numéro `i` de la liste (comme la liste de la page Composants).
    pub fn select_theme(&mut self, i: usize) {
        self.controls.theme = i.min(self.themes.len().saturating_sub(1));
    }

    /// Le thème en cours.
    pub fn theme(&self) -> Theme {
        self.themes.get(self.controls.theme).or(self.themes.first()).map(|(_, t)| *t).unwrap_or_default()
    }

    pub fn page(&self) -> Page {
        self.page.unwrap_or(Page::Quads)
    }

    pub fn set_page(&mut self, page: Page) {
        self.page = Some(page);
    }

    /// L'écran veut-il Échap (une fenêtre, une liste ouverte, un champ, un raccourci à l'écoute) ?
    /// Sinon Échap est à l'hôte : fermer l'écran.
    pub fn wants_escape(&self) -> bool {
        self.ui.wants_escape()
    }

    /// Un composant prend toutes les touches (choix d'un raccourci) : l'hôte doit tout lui laisser.
    pub fn capturing_keys(&self) -> bool {
        self.ui.capturing_keys()
    }

    /// Un champ de texte a le focus : les touches sont pour lui.
    pub fn typing(&self) -> bool {
        self.ui.focus.focused().is_some()
    }

    /// Ce que Ctrl+C ou Ctrl+X copierait (le texte sélectionné du champ qui a le focus).
    pub fn selection(&self) -> Option<&str> {
        self.ui.selection()
    }

    /// L'écran s'est fermé : oublier le pointeur et ce qui était enfoncé.
    pub fn reset_input(&mut self) {
        self.ui.reset_pointer();
        self.ui.focus.set(None);
    }

    /// Ajoute l'écran à `scene` (taille de l'interface `size`), avec les entrées de l'image.
    /// `time` en secondes (ce qui bouge).
    pub fn draw(&mut self, scene: &mut Scene, size: [f32; 2], time: f32, info: &FrameInfo<'_>, input: Input) {
        // Rafraîchi aussi dès que le moteur change (GPU ↔ repli) : le compteur ne doit pas dire
        // « repli » un quart de seconde de trop.
        let engine_changed = self.counter_gpu != info.stats.is_some();
        if engine_changed || time - self.counter.0 >= 0.25 || self.counter.1.is_empty() || time < self.counter.0 {
            self.counter = (time, counter_text(info.stats));
            self.counter_gpu = info.stats.is_some();
        }
        let gs = if info.gui_scale.is_finite() && info.gui_scale > 0.0 { info.gui_scale } else { 2.0 };
        let mut theme = self.theme();
        theme.set_viewport(size[0] * gs, size[1] * gs, gs);
        let theme_names: Vec<&'static str> = self.themes.iter().map(|(n, _)| *n).collect();
        let mut ui = Ui::begin(scene, &theme, input, &mut self.ui);

        let [w, h] = size;
        let pw = (w - 24.0).clamp(10.0, 620.0);
        let ph = (h - 24.0).clamp(10.0, 360.0);
        let footer = format!("Moteur : {} · porte : {}", info.engine, info.door);
        let titles: Vec<&str> = Page::ALL.iter().map(|p| p.title()).collect();
        let tab_style = theme.text(yuyuframe_gui::ui::theme::Text::Button, Face::Strong);
        let tab_w: f32 = tabs::widths(&mut ui, &titles, tab_style).iter().sum::<f32>() + theme.space(yuyuframe_gui::ui::theme::space::S3) * (titles.len() - 1) as f32;
        let tab_h = theme.px(24.0);

        // Le cadre : en-tête (titre, onglets), contenu, pied (moteur, compteur).
        let texts = &mut self.texts;
        let mut layout = Layout::new();
        let title = layout.text(text_style(), "YuyuFrame — bibliothèque graphique", TextStyle::new(10.0, Face::Display));
        let tab_slot = layout.leaf(Style { size: Size { width: length(tab_w), height: length(tab_h) }, flex_shrink: 0.0, ..Style::default() });
        let spacer = layout.leaf(grow(Style::default()));
        let header = layout.node(Style { align_items: Some(AlignItems::CENTER), ..row(8.0) }, &[title, spacer, tab_slot]);
        let content = layout.leaf(grow(Style::default()));
        let foot_text = layout.text(text_style(), &footer, TextStyle::new(7.0, Face::Body));
        let foot_spacer = layout.leaf(grow(Style::default()));
        let hint = layout.text(text_style(), "Clic sur un onglet · Tab puis ← → au clavier", TextStyle::new(7.0, Face::Body));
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

        let page = self.page.unwrap_or(Page::Quads);
        let panel_rect = layout.rect(panel);
        let shadow = Shadow { offset: [0.0, 8.0], blur: 28.0, spread: 0.0, color: Color::argb(0xB0000000) };
        if matches!(page, Page::Glass | Page::Components | Page::Content) {
            // Le panneau lui-même en verre : son ombre d'abord, le verre (opaque à l'intérieur)
            // par-dessus.
            ui.scene.push(Quad::new(panel_rect, Fill::Solid(Color::TRANSPARENT)).radius(12.0).shadow(shadow));
            ui.scene.push_glass(Glass::new(panel_rect).radius(12.0).tint(Color::argb(0x8C14121E)).blur(14.0).border(1.0, Color::argb(0x40FFFFFF)));
        } else {
            ui.scene.push(Quad::new(panel_rect, Fill::Solid(PANEL)).radius(12.0).border(1.0, Color::argb(0x40FFFFFF)).shadow(shadow));
        }
        // Le panneau arrête la molette et le survol de ce qui serait dessous.
        ui.block(id("demo.panneau"), panel_rect);
        push_text(ui.scene, &layout, title, texts, TEXT);
        let slot = layout.rect(tab_slot);
        let mut index = page.index();
        let (tr, _) = tabs::tabs(&mut ui, TABS, [slot.x, slot.y], tab_h, &titles, &mut index);
        if tr.changed {
            self.page = Some(Page::ALL[index]);
        }
        let page = self.page.unwrap_or(Page::Quads);
        let header_rect = layout.rect(header);
        ui.scene.push(Quad::new(Rect::new(panel_rect.x + 12.0, header_rect.y + header_rect.h + 2.5, panel_rect.w - 24.0, 1.0), Fill::Solid(LINE)));
        push_text(ui.scene, &layout, foot_text, texts, MUTED);
        push_text(ui.scene, &layout, hint, texts, MUTED);
        push_text(ui.scene, &layout, counter, texts, Color::argb(0xFFB7A8F5));

        let area = layout.rect(content);
        ui.scene.push_clip(area);
        match page {
            Page::Quads => pages::quads::draw(ui.scene, area, time),
            Page::Shapes => pages::shapes::draw(ui.scene, area, time, texts),
            Page::Scene => pages::scene::draw(ui.scene, area, time, texts, &mut self.views),
            Page::Text => pages::text::draw(ui.scene, area, time, texts),
            Page::Images => pages::images::draw(ui.scene, area, time, texts, &self.remote, &mut self.icons, &mut self.grid, info.stats),
            Page::Glass => pages::glass::draw(ui.scene, area, time, texts, info.stats),
            Page::Scale => pages::scale::draw(ui.scene, area, size, time, texts, info.stats),
            Page::Components => pages::components::draw(&mut ui, area, &mut self.controls, &theme_names),
            Page::Content => pages::content::draw(&mut ui, area, &mut self.content, &self.remote),
        }
        ui.scene.pop_clip();
        ui.finish();
        texts.end_frame();
        self.views.end_frame();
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use yuyuframe_gui::scene::Primitive;
    use yuyuframe_gui::ui::{Button, Event, InputQueue};

    fn info() -> FrameInfo<'static> {
        FrameInfo { engine: "essai", door: "aucune", stats: Some(DrawStats { scale: 2.0, target: [1280, 720], ..DrawStats::default() }), gui_scale: 2.0 }
    }

    fn frame(demo: &mut Demo, q: &mut InputQueue, size: [f32; 2]) -> Scene {
        let mut scene = Scene::new(size);
        let input = q.frame(None, 1.0 / 60.0);
        demo.draw(&mut scene, size, 1.0, &info(), input);
        scene
    }

    #[test]
    fn chaque_page_se_dessine_et_reste_dans_l_ecran() {
        let remote = RemoteImages::with_fetch(Arc::new(|_| Err("hors ligne".into())));
        for size in [[640.0, 360.0], [427.0, 240.0], [960.0, 540.0]] {
            for page in Page::ALL {
                let mut demo = Demo::with_remote(remote.clone());
                demo.set_page(page);
                let scene = frame(&mut demo, &mut InputQueue::default(), size);
                assert!(scene.len() > 10, "{page:?}");
                let texts = scene.items().iter().filter(|i| matches!(i, Primitive::Text(_))).count();
                assert!(texts >= 4, "{page:?} : {texts} textes");
                let (mut pushes, mut pops, mut layers) = (0, 0, 0i32);
                for item in scene.items() {
                    match item {
                        Primitive::Quad(q) => assert!(q.rect.x >= -40.0 && q.rect.y >= -40.0, "{page:?} {q:?}"),
                        Primitive::ClipPush(_) => pushes += 1,
                        Primitive::ClipPop => pops += 1,
                        Primitive::LayerPush(_) => layers += 1,
                        Primitive::LayerPop => layers -= 1,
                        Primitive::Text(_) | Primitive::Image(_) | Primitive::Glass(_) | Primitive::WorldEnd | Primitive::Path(_) => {}
                    }
                }
                assert_eq!(pushes, pops, "découpes équilibrées");
                assert_eq!(layers, 0, "calques équilibrés");
            }
        }
    }

    #[test]
    fn les_pages_nouvelles_ont_leurs_primitives() {
        let remote = RemoteImages::with_fetch(Arc::new(|_| Err("hors ligne".into())));
        let mut demo = Demo::with_remote(remote);
        let count = |demo: &mut Demo, page: Page, f: fn(&Primitive) -> bool| {
            demo.set_page(page);
            let scene = frame(demo, &mut InputQueue::default(), [640.0, 360.0]);
            scene.items().iter().filter(|i| f(i)).count()
        };
        assert!(count(&mut demo, Page::Images, |i| matches!(i, Primitive::Image(_))) > 60, "icônes et grille");
        assert!(count(&mut demo, Page::Glass, |i| matches!(i, Primitive::Glass(_))) >= 5, "panneau, cartes, pilule");
        assert!(count(&mut demo, Page::Scale, |i| matches!(i, Primitive::ClipPush(c) if c.is_rounded())) >= 1, "découpe arrondie");
        assert!(count(&mut demo, Page::Content, |i| matches!(i, Primitive::Image(_))) >= 2, "le personnage et la tuile en 3D");
        // Le contour du grand titre arrive après le texte : quelques images plus tard.
        for _ in 0..20 {
            frame(&mut demo, &mut InputQueue::default(), [640.0, 360.0]);
        }
        assert!(count(&mut demo, Page::Content, |i| matches!(i, Primitive::Path(_))) >= 1, "le contour du grand titre");
        // Les surfaces suivent le thème : du verre avec un thème à verre, des aplats avec le thème
        // neutre (seul reste le panneau de verre de l'écran de tests lui-même).
        demo.set_themes(vec![("verre", Theme::default().effects(yuyuframe_gui::ui::theme::Effects::GLASS))]);
        assert!(count(&mut demo, Page::Components, |i| matches!(i, Primitive::Glass(_))) >= 8, "surfaces des composants en verre");
        demo.set_themes(Vec::new());
        assert_eq!(count(&mut demo, Page::Components, |i| matches!(i, Primitive::Glass(_))), 1, "le thème neutre n'a que des aplats");
    }

    /// Un clic sur l'onglet d'une page l'ouvre : le survol vient des zones de l'image d'avant.
    #[test]
    fn un_clic_sur_un_onglet_change_de_page() {
        let mut demo = Demo::new();
        let mut q = InputQueue::default();
        let size = [640.0, 360.0];
        let scene = frame(&mut demo, &mut q, size);
        // La zone de l'onglet « Texte » (le 4e) : posée par la barre.
        let tab = scene.hits().iter().find(|h| h.id == yuyuframe_gui::ui::id_with(TABS, 4)).expect("onglet Texte").rect;
        let at = [tab.x + tab.w / 2.0, tab.y + tab.h / 2.0];
        q.push(Event::Pointer(at));
        frame(&mut demo, &mut q, size);
        q.push(Event::Press(Button::Primary));
        frame(&mut demo, &mut q, size);
        q.push(Event::Release(Button::Primary));
        frame(&mut demo, &mut q, size);
        assert_eq!(demo.page(), Page::Text);
        assert!(!demo.wants_escape(), "rien d'ouvert : Échap ferme l'écran");
    }

    /// Un clic au milieu de la zone de `id`, comme la souris : survol, appui, relâché.
    fn click(demo: &mut Demo, q: &mut InputQueue, target: u64) {
        let size = [640.0, 360.0];
        let scene = frame(demo, q, size);
        let r = scene.hits().iter().rev().find(|h| h.id == target).unwrap_or_else(|| panic!("zone {target:x} absente")).rect;
        q.push(Event::Pointer([r.x + r.w / 2.0, r.y + r.h / 2.0]));
        frame(demo, q, size);
        q.push(Event::Press(Button::Primary));
        frame(demo, q, size);
        q.push(Event::Release(Button::Primary));
        frame(demo, q, size);
    }

    #[test]
    fn les_composants_repondent_a_la_souris() {
        let mut demo = Demo::new();
        demo.set_page(Page::Components);
        let mut q = InputQueue::default();
        // La liste déroulante : ouverte, puis « Deutsch » choisi.
        let langue = yuyuframe_gui::ui::id("composants.langue");
        click(&mut demo, &mut q, langue);
        assert!(demo.wants_escape(), "une liste ouverte prend Échap");
        for _ in 0..20 {
            frame(&mut demo, &mut q, [640.0, 360.0]);
        }
        click(&mut demo, &mut q, yuyuframe_gui::ui::id_with(langue, 103));
        for _ in 0..30 {
            frame(&mut demo, &mut q, [640.0, 360.0]);
        }
        assert_eq!(demo.controls.language, 3);
        assert!(!demo.wants_escape(), "la liste s'est refermée");
        // La fenêtre : ouverte, le clic à côté ne la ferme pas, « Supprimer » la ferme.
        click(&mut demo, &mut q, yuyuframe_gui::ui::id("composants.ouvrir"));
        for _ in 0..20 {
            frame(&mut demo, &mut q, [640.0, 360.0]);
        }
        assert!(demo.wants_escape());
        let dialog = yuyuframe_gui::ui::id("composants.fenêtre");
        click(&mut demo, &mut q, yuyuframe_gui::ui::id_with(dialog, 11));
        for _ in 0..30 {
            frame(&mut demo, &mut q, [640.0, 360.0]);
        }
        assert_eq!(demo.controls.last, "Fenêtre : « Supprimer »");
        // L'interrupteur.
        let hud = demo.controls.hud;
        click(&mut demo, &mut q, yuyuframe_gui::ui::id("composants.hud"));
        assert_eq!(demo.controls.hud, !hud);
        // Le champ : un clic, du texte, Entrée.
        click(&mut demo, &mut q, yuyuframe_gui::ui::id("composants.pseudo"));
        q.push(Event::Text("Yuyu".into()));
        q.push(Event::Key("key.keyboard.enter".into()));
        frame(&mut demo, &mut q, [640.0, 360.0]);
        assert_eq!(demo.controls.name, "Yuyu");
        assert_eq!(demo.controls.last, "Pseudo validé : Yuyu");
        assert!(demo.typing() && demo.wants_escape(), "Échap rend d'abord le focus");
    }

    #[test]
    fn la_liste_passe_au_dessus_du_texte_du_panneau() {
        let mut demo = Demo::new();
        demo.set_page(Page::Scene);
        let scene = frame(&mut demo, &mut InputQueue::default(), [640.0, 360.0]);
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
        assert_eq!(ui::trim(2.0), "2");
        assert_eq!(ui::trim(1.5), "1,5");
    }
}
