//! La liste déroulante (`UiDropdown`). Le composant n'est que l'en-tête (la valeur choisie et sa
//! flèche) ; la liste dépliée est un élément flottant de la pile : elle passe au-dessus de tout,
//! prend les clics qui tombent sur elle, se ferme au clic ailleurs et à Échap — sans rien demander
//! à l'écran ni à la liste qui la contient. ↑/↓ et Entrée la parcourent au clavier.

use crate::{Face, LayerStyle, Rect};

use crate::ui::context::{id_with, Id, Response, Ui};
use crate::ui::input::Key;
use crate::ui::overlay::Overlay;
use crate::ui::scroll::Scroll;
use crate::ui::theme::{space, GlassLevel, Motion, Radius, Text};
use crate::ui::widgets::icons::{self, Icon};
use crate::ui::widgets::label::{self, Align};
use crate::ui::widgets::surface::{focus_ring, hover_wash, Surface};
use crate::ui::widgets::{fade, grow};

/// Le choix fait dans la liste, relu par l'en-tête à l'image suivante.
#[derive(Default)]
struct Choice(Option<usize>);

/// Les lignes visibles au plus avant que la liste défile.
const MAX_ROWS: usize = 8;

/// Une liste déroulante dans `rect` ; `changed` dit si `selected` a changé.
pub fn dropdown(ui: &mut Ui<'_>, id: Id, rect: Rect, options: &[&str], selected: &mut usize) -> Response {
    let theme = ui.theme;
    let p = theme.palette;
    ui.focusable(id);
    let mut r = ui.interact(id, rect);
    if let Some(i) = ui.memory::<Choice>(id).0.take()
        && i < options.len()
        && i != *selected
    {
        *selected = i;
        r.changed = true;
    }
    let list_id = id_with(id, 1);
    let open = ui.is_overlay_open(list_id);
    if r.clicked || (r.focused && ui.input.take_key(Key::Enter)) {
        if open {
            ui.close_overlay(list_id);
        } else {
            let list = List { owner: id, anchor: rect, options: options.iter().map(|s| s.to_string()).collect(), selected: *selected, highlight: *selected, scroll: Scroll::default(), done: false, last: Rect::new(0.0, 0.0, 0.0, 0.0) };
            ui.open_overlay(list_id, Box::new(list));
        }
    }
    let unfold = ui.animate(id_with(id, 2), if open { 1.0 } else { 0.0 }, theme.motion.unfold);
    let fill = p.panel_bg_alt.mix(p.card_hover, r.hover);
    let border = p.glass_border.mix(p.glass_border_hover, r.hover).mix(p.accent, unfold);
    Surface::field(fill).border(border).draw(ui, rect);
    let pad = theme.space(space::S8);
    let arrow = rect.h * 0.55;
    let value = options.get(*selected).copied().unwrap_or("");
    label::line(ui, Rect::new(rect.x + pad, rect.y, (rect.w - 2.0 * pad - arrow).max(0.0), rect.h), value, theme.text(Text::Body, Face::Body), p.text_primary, Align::Left);
    let a = Rect::new(rect.x + rect.w - pad - arrow, rect.y + (rect.h - arrow) / 2.0, arrow, arrow);
    // La flèche se retourne quand la liste est ouverte.
    let icon = if unfold > 0.5 { Icon::ChevronUp } else { Icon::ChevronDown };
    icons::draw(ui.scene, icon, a, p.text_secondary.mix(p.text_primary, r.hover), (arrow * 0.12).max(theme.hairline()));
    if r.focused {
        focus_ring(ui, rect, theme.radius(Radius::Sm));
    }
    r
}

/// La liste dépliée.
struct List {
    owner: Id,
    anchor: Rect,
    options: Vec<String>,
    selected: usize,
    highlight: usize,
    scroll: Scroll,
    done: bool,
    /// Où elle a été dessinée (un clic ailleurs la ferme).
    last: Rect,
}

impl List {
    /// Le rectangle de la liste : sous l'en-tête, ou au-dessus s'il n'y a pas la place.
    fn rect(&self, screen: [f32; 2], gap: f32) -> (Rect, f32) {
        let row = self.anchor.h;
        let rows = self.options.len().min(MAX_ROWS) as f32;
        let h = row * rows + gap * 2.0;
        let below = self.anchor.y + self.anchor.h + gap;
        let y = if below + h > screen[1] && self.anchor.y - gap - h >= 0.0 { self.anchor.y - gap - h } else { below };
        (Rect::new(self.anchor.x, y, self.anchor.w, h), row)
    }
}

impl Overlay for List {
    fn modal(&self) -> bool {
        false
    }

    fn contains(&self, at: [f32; 2]) -> bool {
        self.last.contains(at)
    }

    fn done(&self) -> bool {
        self.done
    }

    fn enter_seconds(&self, motion: &Motion) -> f32 {
        motion.enter_s
    }

    fn draw(&mut self, ui: &mut Ui<'_>, appear: f32) {
        let theme = ui.theme;
        let p = theme.palette;
        let gap = theme.space(space::S4);
        let (rect, row) = self.rect(ui.scene.size(), gap);
        self.last = rect;
        let opens_down = rect.y > self.anchor.y;
        let pivot = [rect.x + rect.w / 2.0, if opens_down { rect.y } else { rect.y + rect.h }];
        ui.scene.push_layer_styled(LayerStyle::new().opacity(appear).zoom(0.96 + 0.04 * appear, pivot, [0.0, (1.0 - appear) * gap * if opens_down { -1.0 } else { 1.0 }]));
        let list_id = id_with(self.owner, 1);
        ui.block(list_id, rect);
        Surface::of(GlassLevel::Modal).radius(Radius::Sm).shadow(p.shadow_floating, theme.px(18.0), theme.px(4.0)).draw(ui, rect);
        let scroll_id = id_with(self.owner, 3);
        ui.scene.push_hit(scroll_id, rect);
        let inner = grow(rect, -gap);
        self.scroll.set_extent(row * self.options.len() as f32, inner.h);
        let wheel = ui.take_wheel(scroll_id);
        let view = crate::ui::input::Input { pointer: ui.input.pointer, wheel, dt: ui.dt(), ..Default::default() };
        self.scroll.input(&view, rect, Rect::new(rect.x + rect.w - 3.0, inner.y, 3.0, inner.h), 8.0, row);
        let offset = self.scroll.advance(ui.dt());
        // Le clavier.
        let n = self.options.len();
        if n > 0 {
            if ui.input.take_key(Key::Down) {
                self.highlight = (self.highlight + 1) % n;
                self.scroll.reveal(self.highlight as f32 * row, row);
            }
            if ui.input.take_key(Key::Up) {
                self.highlight = (self.highlight + n - 1) % n;
                self.scroll.reveal(self.highlight as f32 * row, row);
            }
            if ui.input.take_key(Key::Enter) {
                ui.memory::<Choice>(self.owner).0 = Some(self.highlight);
                self.done = true;
            }
        }
        ui.scene.push_clip_rounded(inner, theme.radius(Radius::Xs) * 2.0);
        for (i, option) in self.options.iter().enumerate() {
            let rr = Rect::new(inner.x, inner.y + i as f32 * row - offset, inner.w, row);
            if rr.y + rr.h < inner.y || rr.y > inner.y + inner.h {
                continue;
            }
            let r = ui.interact(id_with(self.owner, 100 + i as u64), rr);
            if r.hovered {
                self.highlight = i;
            }
            if r.clicked {
                ui.memory::<Choice>(self.owner).0 = Some(i);
                self.done = true;
            }
            let lit = if i == self.highlight { r.hover.max(0.6) } else { r.hover };
            hover_wash(ui, rr, theme.radius(Radius::Xs) * 2.0, lit);
            let chosen = i == self.selected;
            let color = if chosen { p.accent_light() } else { p.text_primary };
            let pad = theme.space(space::S8);
            let check = row * 0.5;
            label::line(ui, Rect::new(rr.x + pad, rr.y, rr.w - 2.0 * pad - check, rr.h), option, theme.text(Text::Body, Face::Body), color, Align::Left);
            if chosen {
                icons::draw(ui.scene, Icon::Check, Rect::new(rr.x + rr.w - pad - check, rr.y + (rr.h - check) / 2.0, check, check), fade(p.accent_light(), 0.9), (check * 0.12).max(theme.hairline()));
            }
        }
        ui.scene.pop_clip();
        ui.scene.pop_layer();
    }
}
