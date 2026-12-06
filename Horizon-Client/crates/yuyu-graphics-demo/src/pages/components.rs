//! La page des composants (`yuyu-ui`) : chacun, branché sur de vraies valeurs, qu'on survole,
//! clique, tire, tape. Les tailles sont celles du thème. Le thème lui-même se choisit en bas à
//! droite, parmi ceux que l'hôte a donnés à l'écran ([`crate::Demo::set_themes`]).

use yuyu_graphics::{Color, Face, Rect};
use yuyu_ui::prelude::*;

/// Les valeurs que les composants de la page modifient.
pub struct Controls {
    pub hud: bool,
    pub clicks: bool,
    pub size: f32,
    pub language: usize,
    pub name: String,
    pub key: String,
    pub color: Color,
    pub nav: usize,
    pub last: String,
    /// Le thème choisi, parmi ceux de l'écran.
    pub theme: usize,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            hud: true,
            clicks: false,
            size: 1.18,
            language: 0,
            name: String::new(),
            key: "key.keyboard.right.shift".into(),
            color: Color::argb(0xFF685AD6),
            nav: 0,
            last: "Rien encore".into(),
            theme: 0,
        }
    }
}

const LANGUAGES: [&str; 8] = ["Français", "English", "Español", "Deutsch", "Italiano", "Português", "Polski", "Русский"];
const DIALOG: u64 = id("composants.fenêtre");

/// La page ; `themes` : les noms des thèmes que l'écran propose.
pub fn draw(ui: &mut Ui<'_>, area: Rect, c: &mut Controls, themes: &[&str]) {
    let theme = ui.theme;
    let p = theme.palette;
    let gap = theme.space(space::S16);
    let col_w = (area.w - 2.0 * gap) / 3.0;
    let row = theme.px(28.0);
    let step = row + theme.space(space::S8);
    let heading = theme.text_sized(theme.text_size(Text::Heading) * 0.8, Face::Strong);
    let title = |ui: &mut Ui<'_>, x: f32, y: f32, t: &str| {
        label::text(ui, [x, y], t, heading, p.accent_light(), None);
    };

    // 1. Les boutons.
    let (ax, mut y) = (area.x, area.y + theme.space(space::S4));
    title(ui, ax, y, "Boutons");
    y += theme.px(20.0);
    let half = (col_w - theme.space(space::S8)) / 2.0;
    let variants = [("Inviter", Variant::Primary), ("Annuler", Variant::Secondary), ("Supprimer", Variant::Danger)];
    for (i, (l, v)) in variants.iter().enumerate() {
        let r = Rect::new(ax + (i % 2) as f32 * (half + theme.space(space::S8)), y + (i / 2) as f32 * step, half, row);
        if button(ui, id_with(id("composants.bouton"), i as u64), r, l, *v).clicked {
            c.last = format!("Bouton « {l} »");
        }
    }
    button_with(ui, id("composants.inactif"), Rect::new(ax + half + theme.space(space::S8), y + step, half, row), "Inactif", Variant::Secondary, false);
    y += 2.0 * step;
    let icons = [(Icon::Back, "Retour"), (Icon::Search, "Rechercher"), (Icon::Plus, "Ajouter"), (Icon::More, "Plus d'options"), (Icon::Info, "Aide"), (Icon::Close, "Fermer")];
    for (i, (icon, tip)) in icons.iter().enumerate() {
        let r = Rect::new(ax + i as f32 * (row + theme.space(space::S6)), y, row, row);
        if icon_button(ui, id_with(id("composants.icône"), i as u64), r, *icon, tip).clicked {
            c.last = format!("Icône « {tip} »");
        }
    }
    y += step;
    if button(ui, id("composants.ouvrir"), Rect::new(ax, y, col_w, row), "Ouvrir une fenêtre", Variant::Secondary).clicked {
        let d = Dialog::new("Supprimer le profil ?", "Le profil « Survie » et ses réglages seront effacés. Les mondes restent sur le disque.")
            .button("Annuler", Variant::Secondary)
            .button("Supprimer", Variant::Danger);
        dialog::open(ui, DIALOG, d);
    }
    if let Some(i) = dialog::result(ui, DIALOG) {
        c.last = format!("Fenêtre : « {} »", ["Annuler", "Supprimer"][i.min(1)]);
    }
    y += step + theme.space(space::S4);
    title(ui, ax, y, "Navigation");
    y += theme.px(20.0);
    for (i, l) in ["Général", "Apparence", "Raccourcis"].iter().enumerate() {
        if nav_item(ui, id_with(id("composants.nav"), i as u64), Rect::new(ax, y, col_w, row), l, c.nav == i).clicked {
            c.nav = i;
        }
        y += row + theme.space(space::S2);
    }
    y += theme.space(space::S6);
    label::text(ui, [ax, y], &format!("Dernier geste : {}", c.last), theme.text(Text::Small, Face::Body), p.text_muted, Some(col_w));

    // 2. Les réglages.
    let bx = area.x + col_w + gap;
    let mut y = area.y + theme.space(space::S4);
    title(ui, bx, y, "Réglages");
    y += theme.px(20.0);
    let label_w = col_w * 0.42;
    let control_x = bx + label_w;
    let control_w = col_w - label_w;
    let caption = |ui: &mut Ui<'_>, y: f32, t: &str| {
        label::line(ui, Rect::new(bx, y, label_w - theme.space(space::S6), row), t, theme.text(Text::Label, Face::Body), p.text_secondary, Align::Left);
    };
    caption(ui, y, "Afficher le HUD");
    let ts = [theme.px(toggle::SIZE[0]), theme.px(toggle::SIZE[1])];
    toggle(ui, id("composants.hud"), Rect::new(control_x, y + (row - ts[1]) / 2.0, ts[0], ts[1]), &mut c.hud);
    y += step;
    checkbox(ui, id("composants.clics"), Rect::new(bx, y, col_w, row), "Son des clics", &mut c.clicks);
    y += step;
    caption(ui, y, "Taille");
    slider(ui, id("composants.taille"), Rect::new(control_x, y, control_w, row), &mut c.size, 0.5, 2.0, 0.01);
    y += step;
    caption(ui, y, "Langue");
    dropdown(ui, id("composants.langue"), Rect::new(control_x, y, control_w, row), &LANGUAGES, &mut c.language);
    y += step;
    caption(ui, y, "Pseudo");
    let field = FieldOptions { placeholder: "Ton pseudo", max_chars: 16 };
    if text_field(ui, id("composants.pseudo"), Rect::new(control_x, y, control_w, row), &mut c.name, field).submitted {
        c.last = format!("Pseudo validé : {}", c.name);
    }
    y += step;
    caption(ui, y, "Menu");
    keybind(ui, id("composants.touche"), Rect::new(control_x, y, control_w, row), &mut c.key);
    y += step + theme.space(space::S4);
    // Une liste qui défile, dans un panneau.
    let list = Rect::new(bx, y, col_w, (area.y + area.h - y).max(row * 2.0));
    let inner = panel(ui, list, "Amis");
    let line_h = row * 0.9;
    let names = ["Yuyu", "Ghasty", "Nova", "Pixel", "Kiwi", "Orion", "Luma", "Tarot", "Brume", "Sable", "Comète", "Ondine", "Zéphyr", "Iris", "Néon"];
    let sid = id("composants.amis");
    let area_ = scroll_area::begin(ui, sid, inner, names.len() as f32 * line_h);
    for (i, name) in names.iter().enumerate() {
        let r = Rect::new(inner.x, inner.y + i as f32 * line_h - area_.offset, inner.w - theme.px(10.0), line_h);
        if r.y + r.h < inner.y || r.y > inner.y + inner.h {
            continue;
        }
        let rr = ui.interact(id_with(sid, 10 + i as u64), r);
        surface::hover_wash(ui, r, theme.px(4.0), rr.hover);
        let status = [fixed::STATUS_ONLINE, fixed::STATUS_AWAY, fixed::STATUS_DND, fixed::STATUS_OFFLINE][i % 4];
        status_dot(ui, [r.x + theme.px(8.0), r.y + r.h / 2.0], theme.px(3.5), status, p.panel_bg);
        label::line(ui, Rect::new(r.x + theme.px(18.0), r.y, r.w - theme.px(18.0), r.h), name, theme.text(Text::Body, Face::Body), p.text_primary.mix(p.accent_light(), rr.hover * 0.5), Align::Left);
        if rr.clicked {
            c.last = format!("Ami « {name} »");
        }
    }
    scroll_area::end(ui, area_);

    // 3. Couleur, progression, pastilles, thème.
    let cx = area.x + 2.0 * (col_w + gap);
    let mut y = area.y + theme.space(space::S4);
    title(ui, cx, y, "Couleur");
    y += theme.px(20.0);
    let picker_h = (col_w / 1.45).min(theme.px(170.0));
    color_picker(ui, id("composants.couleur"), Rect::new(cx, y, col_w, picker_h), &mut c.color);
    y += picker_h + theme.space(space::S12);
    title(ui, cx, y, "Progression");
    y += theme.px(20.0);
    let t = ui.time();
    let value = ((t * 0.35).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
    progress::bar(ui, id("composants.barre"), Rect::new(cx, y, col_w, theme.px(6.0)), value);
    y += theme.px(14.0);
    let ring_r = theme.px(14.0);
    progress::ring(ui, id("composants.anneau"), [cx + ring_r, y + ring_r], ring_r, theme.px(4.0), value);
    progress::spinner(ui, [cx + 3.0 * ring_r + theme.space(space::S8), y + ring_r], ring_r, theme.px(3.0));
    let mut bxx = cx + 4.0 * ring_r + theme.space(space::S16);
    for (l, color) in [("Nouveau", p.accent), ("Bêta", p.warning), ("En ligne", fixed::STATUS_ONLINE)] {
        let r = badge(ui, [bxx, y + ring_r - theme.px(8.0)], l, color);
        bxx += r.w + theme.space(space::S6);
    }
    y += 2.0 * ring_r + theme.space(space::S12);
    if themes.len() > 1 {
        title(ui, cx, y, "Thème");
        y += theme.px(20.0);
        if dropdown(ui, id("composants.thème"), Rect::new(cx, y, col_w, row), themes, &mut c.theme).changed {
            c.last = format!("Thème « {} »", themes[c.theme.min(themes.len() - 1)]);
        }
    }
}
