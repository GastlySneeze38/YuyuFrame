//! La fenêtre de dialogue (`UiModalForm`) : une modale au milieu de l'écran, un titre, un texte,
//! des boutons en bas à droite. Elle entre en zoomant légèrement, sur un voile. Le bouton choisi se
//! relit par [`result`] (Échap ou la croix : `None`, la fenêtre se ferme sans choix).
//!
//! ```text
//! if bouton(…).clicked { dialog::open(ui, ID, Dialog::new("Supprimer ?", "…").button("Annuler", Secondary).button("Supprimer", Danger)); }
//! if let Some(1) = dialog::result(ui, ID) { … }
//! ```

use crate::{Face, LayerStyle, Rect};

use crate::ui::context::{id_with, Id, Ui};
use crate::ui::input::Key;
use crate::ui::overlay::Overlay;
use crate::ui::theme::{space, GlassLevel, Radius, Text};
use crate::ui::widgets::button::{button, Variant};
use crate::ui::widgets::icon_button::close_button;
use crate::ui::widgets::label;
use crate::ui::widgets::surface::Surface;

/// Le bouton choisi, relu par l'écran.
#[derive(Default)]
struct Chosen(Option<usize>);

/// Une fenêtre à ouvrir.
pub struct Dialog {
    owner: Id,
    title: String,
    message: String,
    buttons: Vec<(String, Variant)>,
    done: bool,
}

impl Dialog {
    pub fn new(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self { owner: 0, title: title.into(), message: message.into(), buttons: Vec::new(), done: false }
    }

    /// Un bouton, ajouté de gauche à droite ; Entrée choisit le dernier.
    pub fn button(mut self, label: impl Into<String>, variant: Variant) -> Self {
        self.buttons.push((label.into(), variant));
        self
    }
}

/// Ouvre la fenêtre sous `id`.
pub fn open(ui: &mut Ui<'_>, id: Id, mut dialog: Dialog) {
    dialog.owner = id;
    ui.memory::<Chosen>(id).0 = None;
    ui.open_overlay(id, Box::new(dialog));
}

/// Le bouton choisi, une seule fois.
pub fn result(ui: &mut Ui<'_>, id: Id) -> Option<usize> {
    ui.memory::<Chosen>(id).0.take()
}

impl Overlay for Dialog {
    fn modal(&self) -> bool {
        true
    }

    fn done(&self) -> bool {
        self.done
    }

    fn draw(&mut self, ui: &mut Ui<'_>, appear: f32) {
        let theme = ui.theme;
        let p = theme.palette;
        let screen = ui.scene.size();
        let pad = theme.space(space::S20);
        let w = theme.px(420.0).min(screen[0] - 2.0 * theme.space(space::S16));
        let title_style = theme.text_sized(theme.text_size(Text::Title) * 0.8, Face::Display);
        let body_style = theme.text(Text::Body, Face::Body);
        let title = ui.text(&self.title, &title_style, Some(w - 2.0 * pad - theme.px(28.0)));
        let body = ui.text(&self.message, &body_style, Some(w - 2.0 * pad));
        let bh = theme.px(30.0);
        let gap = theme.space(space::S12);
        let h = pad * 2.0 + title.size[1] + gap + body.size[1] + gap * 1.5 + bh;
        let rect = Rect::new((screen[0] - w) / 2.0, (screen[1] - h) / 2.0, w, h);
        let center = [rect.x + w / 2.0, rect.y + h / 2.0];
        ui.scene.push_layer_styled(LayerStyle::new().opacity(appear).zoom(0.94 + 0.06 * appear, center, [0.0, (1.0 - appear) * theme.px(12.0)]));
        ui.block(id_with(self.owner, 1), rect);
        Surface::of(GlassLevel::Modal).radius(Radius::Lg).shadow(p.shadow_floating, theme.px(40.0), theme.px(12.0)).hairline_top().draw(ui, rect);
        ui.scene.push_text([rect.x + pad, rect.y + pad], &title, p.text_primary);
        let cs = theme.px(24.0);
        if close_button(ui, id_with(self.owner, 2), Rect::new(rect.x + w - pad * 0.6 - cs, rect.y + pad * 0.6, cs, cs)).clicked {
            self.done = true;
        }
        let y = rect.y + pad + title.size[1] + gap;
        ui.scene.push_text([rect.x + pad, y], &body, p.text_secondary);
        // Les boutons, alignés à droite.
        let style = theme.text(Text::Label, Face::Body);
        let widths: Vec<f32> = self.buttons.iter().map(|(l, _)| (label::width(ui, l, style) + theme.space(space::S32)).max(theme.px(90.0))).collect();
        let mut x = rect.x + w - pad;
        let by = rect.y + h - pad - bh;
        let n = self.buttons.len();
        let enter = n > 0 && ui.input.take_key(Key::Enter);
        for i in (0..n).rev() {
            x -= widths[i];
            let (l, variant) = self.buttons[i].clone();
            let r = button(ui, id_with(self.owner, 10 + i as u64), Rect::new(x, by, widths[i], bh), &l, variant);
            if r.clicked || (enter && i == n - 1) {
                ui.memory::<Chosen>(self.owner).0 = Some(i);
                self.done = true;
            }
            x -= theme.space(space::S8);
        }
        ui.scene.pop_layer();
    }
}
