//! Une galerie (`GalleryCarousel` du client Java) : une image à la fois, entière dans son cadre,
//! flèches précédente et suivante, compteur « n / total ». Les voisines sont demandées d'avance
//! pour que la suivante soit déjà là. ← et → la font tourner quand elle est survolée ou a le
//! focus.

use crate::image::RemoteImages;
use crate::ui::context::{id_with, Id, Ui};
use crate::ui::input::Key;
use crate::ui::theme::{Radius, Text};
use crate::ui::widgets::base::image::{image, Fit, ImageOptions, Source};
use crate::ui::widgets::icon_button::icon_button;
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::label::{line, Align};
use crate::ui::widgets::surface::Surface;
use crate::{Face, Rect};

/// Une galerie des images `urls` dans `rect`, montrant `*index` ; rend vrai si l'index a changé.
pub fn gallery(ui: &mut Ui<'_>, id: Id, rect: Rect, urls: &[&str], images: &RemoteImages, index: &mut usize) -> bool {
    let theme = ui.theme;
    let p = theme.palette;
    let count = urls.len();
    let before = *index;
    if count == 0 {
        Surface::field(p.panel_bg_alt).radius(Radius::Md).draw(ui, rect);
        return false;
    }
    *index = (*index).min(count - 1);
    let bar = theme.space(30.0).min(rect.h * 0.3);
    let frame = Rect::new(rect.x, rect.y, rect.w, rect.h - bar);
    let r = ui.interact(id, frame);
    ui.focusable(id);
    Surface::field(p.panel_bg_alt).radius(Radius::Md).draw(ui, frame);
    let pad = theme.space(6.0);
    let inner = Rect::new(frame.x + pad, frame.y + pad, frame.w - pad * 2.0, frame.h - pad * 2.0);
    let options = ImageOptions::default().fit(Fit::Contain).radius(theme.radius(Radius::Sm));
    image(ui, id_with(id_with(id, 1), *index as u64), inner, Source::Remote(images, urls[*index]), options);
    // Les voisines, demandées d'avance.
    for neighbour in [*index + 1, *index + count - 1] {
        images.get(urls[neighbour % count]);
    }
    if count > 1 {
        let arrows = theme.space(24.0);
        let y = bar.max(arrows);
        let row = Rect::new(rect.x, rect.y + rect.h - y + (y - arrows) / 2.0, rect.w, arrows);
        if icon_button(ui, id_with(id, 2), Rect::new(row.x, row.y, arrows, arrows), Icon::ChevronLeft, "").clicked {
            *index = (*index + count - 1) % count;
        }
        if icon_button(ui, id_with(id, 3), Rect::new(row.x + row.w - arrows, row.y, arrows, arrows), Icon::ChevronRight, "").clicked {
            *index = (*index + 1) % count;
        }
        if r.hovered || r.focused {
            if ui.input.take_key(Key::Left) {
                *index = (*index + count - 1) % count;
            }
            if ui.input.take_key(Key::Right) {
                *index = (*index + 1) % count;
            }
        }
        let counter = format!("{} / {}", *index + 1, count);
        let style = theme.text(Text::Small, Face::Strong).tabular();
        line(ui, Rect::new(row.x + arrows, row.y, row.w - arrows * 2.0, arrows), &counter, style, p.text_secondary, Align::Center);
    }
    *index != before
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::ui::context::{id, UiState};
    use crate::ui::input::{Button, Event, InputQueue};
    use crate::ui::theme::Theme;
    use crate::Scene;

    const URLS: [&str; 3] = ["https://a", "https://b", "https://c"];

    fn frame(state: &mut UiState, q: &mut InputQueue, images: &RemoteImages, index: &mut usize) -> bool {
        let theme = Theme::default();
        let mut scene = Scene::new([400.0, 300.0]);
        let mut ui = Ui::begin(&mut scene, &theme, q.frame(None, 1.0 / 60.0), state);
        let changed = gallery(&mut ui, id("galerie"), Rect::new(0.0, 0.0, 400.0, 300.0), &URLS, images, index);
        ui.finish();
        changed
    }

    fn click(state: &mut UiState, q: &mut InputQueue, images: &RemoteImages, index: &mut usize, at: [f32; 2]) -> bool {
        q.push(Event::Pointer(at));
        frame(state, q, images, index);
        q.push(Event::Press(Button::Primary));
        q.push(Event::Release(Button::Primary));
        frame(state, q, images, index)
    }

    #[test]
    fn les_fleches_et_le_clavier_font_tourner() {
        let images = RemoteImages::with_fetch(Arc::new(|_: &str| Err("hors ligne".to_string())));
        let mut state = UiState::default();
        let mut q = InputQueue::default();
        let mut index = 0;
        frame(&mut state, &mut q, &images, &mut index);
        // La flèche de gauche, en bas à gauche : on passe à la dernière.
        assert!(click(&mut state, &mut q, &images, &mut index, [10.0, 290.0]));
        assert_eq!(index, 2);
        // La flèche de droite : retour à la première.
        assert!(click(&mut state, &mut q, &images, &mut index, [390.0, 290.0]));
        assert_eq!(index, 0);
        // Survolée, → avance.
        q.push(Event::Pointer([200.0, 100.0]));
        frame(&mut state, &mut q, &images, &mut index);
        q.push(Event::Key("key.keyboard.right".into()));
        assert!(frame(&mut state, &mut q, &images, &mut index));
        assert_eq!(index, 1);
    }
}
