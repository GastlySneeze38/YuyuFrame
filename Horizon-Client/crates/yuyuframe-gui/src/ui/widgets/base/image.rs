//! Une image dans un cadre (`UiAsyncFade` + `UiRemoteImage` du client Java) : déjà là ou à
//! télécharger. Tant qu'elle se charge, sa place d'attente ([`crate::ui::widgets::skeleton()`]) ; prête,
//! elle arrive en fondu ; en échec, une place vide. Elle tient dans son cadre entière
//! ([`Fit::Contain`]), le remplit en étant recadrée ([`Fit::Cover`]) ou s'y étire.

use std::hash::{Hash, Hasher};

use crate::image::{Image, Remote, RemoteImages};
use crate::ui::anim::Fade;
use crate::ui::context::{Id, Ui};
use crate::ui::widgets::skeleton::skeleton;
use crate::{Fill, ImageQuad, Quad, Rect};

/// Comment l'image tient dans son cadre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Fit {
    /// Elle remplit le cadre, recadrée au centre (une vignette, une bannière).
    #[default]
    Cover,
    /// Elle tient entière dans le cadre, centrée, sans recadrage (une galerie).
    Contain,
    /// Elle prend exactement le cadre, déformée s'il le faut.
    Stretch,
}

/// D'où vient l'image.
#[derive(Clone, Copy)]
pub enum Source<'s> {
    /// Déjà décodée.
    Ready(&'s Image),
    /// À télécharger (ou déjà téléchargée) par `images`.
    Remote(&'s RemoteImages, &'s str),
}

/// Où en est l'image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Loading,
    Shown,
    Failed,
}

/// Comment montrer l'image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageOptions {
    pub fit: Fit,
    /// Le rayon des coins, en pixels d'interface.
    pub radius: f32,
    /// Au plus proche (têtes de joueurs, textures du jeu) plutôt que lissée.
    pub pixelated: bool,
}

impl Default for ImageOptions {
    fn default() -> Self {
        Self { fit: Fit::Cover, radius: 0.0, pixelated: false }
    }
}

impl ImageOptions {
    pub fn fit(mut self, fit: Fit) -> Self {
        self.fit = fit;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn pixelated(mut self) -> Self {
        self.pixelated = true;
        self
    }
}

/// Ce que le composant garde : quelle image il montre, et son fondu.
#[derive(Default)]
struct ImageMemory {
    key: u64,
    fade: Fade,
}

/// Une image dans `rect`. Rend où elle en est (pour écrire « image indisponible » à côté, par
/// exemple).
pub fn image(ui: &mut Ui<'_>, id: Id, rect: Rect, source: Source<'_>, options: ImageOptions) -> Status {
    let (key, found) = match source {
        Source::Ready(image) => (image.id(), Remote::Ready(image.clone())),
        Source::Remote(images, url) => {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            url.hash(&mut hasher);
            (hasher.finish(), images.get(url))
        }
    };
    let dt = ui.dt();
    let memory = ui.memory::<ImageMemory>(id);
    if memory.key != key {
        *memory = ImageMemory { key, fade: Fade::default() };
    }
    match found {
        Remote::Loading => {
            skeleton(ui, rect, options.radius);
            Status::Loading
        }
        Remote::Failed(_) => {
            let p = ui.theme.palette;
            ui.scene.push(Quad::new(rect, Fill::Solid(p.track_off)).radius(options.radius));
            Status::Failed
        }
        Remote::Ready(image) => {
            let memory = ui.memory::<ImageMemory>(id);
            memory.fade.mark_ready();
            let shown = memory.fade.advance(dt);
            if shown < 1.0 {
                let p = ui.theme.palette;
                ui.scene.push(Quad::new(rect, Fill::Solid(p.track_off.with_alpha(p.track_off.a * (1.0 - shown)))).radius(options.radius));
            }
            draw(ui, rect, &image, options, shown);
            Status::Shown
        }
    }
}

/// Dessine `image` dans `rect` selon `options`, à l'opacité `alpha` (sans place d'attente ni
/// fondu : pour une image qu'on a déjà).
pub fn draw(ui: &mut Ui<'_>, rect: Rect, image: &Image, options: ImageOptions, alpha: f32) {
    let (at, source) = place(rect, image.size(), options.fit);
    let mut quad = ImageQuad::new(at, image).radius(options.radius).tint(crate::Color::argb(0xFFFFFFFF).with_alpha(alpha.clamp(0.0, 1.0)));
    if let Some(source) = source {
        quad = quad.source(source);
    }
    if options.pixelated {
        quad = quad.pixelated();
    }
    ui.scene.push_image(quad);
}

/// Le rectangle où poser une image de `size` pixels dans `rect`, et la partie de l'image à
/// prendre (recadrage), selon `fit`.
pub fn place(rect: Rect, size: [u32; 2], fit: Fit) -> (Rect, Option<Rect>) {
    let (iw, ih) = (size[0].max(1) as f32, size[1].max(1) as f32);
    match fit {
        Fit::Stretch => (rect, None),
        Fit::Contain => {
            let s = (rect.w / iw).min(rect.h / ih);
            let (w, h) = (iw * s, ih * s);
            (Rect::new(rect.x + (rect.w - w) / 2.0, rect.y + (rect.h - h) / 2.0, w, h), None)
        }
        Fit::Cover => {
            let (rw, rh) = (rect.w.max(0.001), rect.h.max(0.001));
            if iw / ih > rw / rh {
                let sw = ih * rw / rh;
                (rect, Some(Rect::new((iw - sw) / 2.0, 0.0, sw, ih)))
            } else {
                let sh = iw * rh / rw;
                (rect, Some(Rect::new(0.0, (ih - sh) / 2.0, iw, sh)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contenir_recadrer_etirer() {
        let frame = Rect::new(0.0, 0.0, 200.0, 100.0);
        // Une image carrée : contenue, elle fait 100 × 100 au centre.
        assert_eq!(place(frame, [50, 50], Fit::Contain), (Rect::new(50.0, 0.0, 100.0, 100.0), None));
        // Recadrée, elle prend la bande du milieu (50 × 25 pixels de l'image).
        assert_eq!(place(frame, [50, 50], Fit::Cover), (frame, Some(Rect::new(0.0, 12.5, 50.0, 25.0))));
        // Une image très large recadrée : la bande verticale du milieu.
        assert_eq!(place(frame, [400, 100], Fit::Cover), (frame, Some(Rect::new(100.0, 0.0, 200.0, 100.0))));
        assert_eq!(place(frame, [3, 7], Fit::Stretch), (frame, None));
    }

    #[test]
    fn en_attente_puis_en_fondu() {
        use crate::scene::Primitive;
        use crate::ui::context::{id, UiState};
        use crate::ui::input::InputQueue;
        use crate::ui::theme::Theme;
        use crate::Scene;

        let theme = Theme::default();
        let mut state = UiState::default();
        let mut q = InputQueue::default();
        let picture = Image::from_rgba(2, 2, vec![255; 16]).unwrap();
        let mut draw_once = |source: Source<'_>| {
            let mut scene = Scene::new([200.0, 200.0]);
            let mut ui = Ui::begin(&mut scene, &theme, q.frame(None, 0.05), &mut state);
            let status = image(&mut ui, id("image"), Rect::new(0.0, 0.0, 100.0, 50.0), source, ImageOptions::default());
            ui.finish();
            let alpha = scene.items().iter().find_map(|i| if let Primitive::Image(q) = i { Some(q.tint.a) } else { None });
            (status, alpha)
        };
        // Pas de réseau : l'adresse reste en attente, sa place est dessinée sans image.
        let images = RemoteImages::with_fetch(std::sync::Arc::new(|_: &str| {
            std::thread::sleep(std::time::Duration::from_secs(5));
            Err("lent".to_string())
        }));
        assert_eq!(draw_once(Source::Remote(&images, "https://lent")), (Status::Loading, None));
        // Prête : elle arrive en fondu, puis pleine.
        let (status, first) = draw_once(Source::Ready(&picture));
        assert_eq!(status, Status::Shown);
        let first = first.unwrap();
        assert!(first < 1.0, "{first}");
        for _ in 0..10 {
            draw_once(Source::Ready(&picture));
        }
        assert_eq!(draw_once(Source::Ready(&picture)).1, Some(1.0));
    }
}
