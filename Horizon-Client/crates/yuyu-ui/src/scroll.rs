//! Le défilement d'une liste plus haute que sa fenêtre (`UiScrollContainer` du client Java) :
//! molette qui accélère quand les crans s'enchaînent, arrivée amortie, barre qu'on tire ou dont on
//! clique la piste pour sauter d'une page.
//!
//! Ce n'est que la mécanique : l'écran place son contenu décalé de [`Scroll::offset`], le découpe
//! à sa fenêtre (`Scene::push_clip`), et dessine la barre à [`Scroll::thumb`].

use yuyu_graphics::Rect;

use super::anim::Follow;
use super::input::{Button, Input};

/// Le pas d'un cran de molette, en pixels du client Java.
pub const STEP: f32 = 36.0;
/// Deux crans dans le même sens à moins de 220 ms accélèrent, de 0,4 à chaque cran, jusqu'à 3,2.
const ACCEL_WINDOW_S: f32 = 0.22;
const ACCEL_STEP: f32 = 0.4;
const ACCEL_MAX: f32 = 3.2;
/// La vitesse de l'arrivée.
const SPEED: f32 = 16.0;
/// Un clic sur la piste saute de 90 % de la fenêtre.
const PAGE: f32 = 0.9;

#[derive(Clone, Debug, PartialEq)]
pub struct Scroll {
    target: f32,
    shown: Follow,
    content: f32,
    viewport: f32,
    velocity: f32,
    last_sign: i8,
    since_wheel: f32,
    /// La barre est tirée : l'écart entre le pointeur et le haut de la barre.
    drag: Option<f32>,
}

impl Default for Scroll {
    fn default() -> Self {
        Self { target: 0.0, shown: Follow::new(0.0, SPEED), content: 0.0, viewport: 0.0, velocity: 1.0, last_sign: 0, since_wheel: f32::INFINITY, drag: None }
    }
}

impl Scroll {
    /// La hauteur du contenu et celle de la fenêtre (à redonner quand elles changent).
    pub fn set_extent(&mut self, content: f32, viewport: f32) {
        self.content = content.max(0.0);
        self.viewport = viewport.max(0.0);
        self.target = self.clamp(self.target);
    }

    pub fn max(&self) -> f32 {
        (self.content - self.viewport).max(0.0)
    }

    fn clamp(&self, v: f32) -> f32 {
        v.clamp(0.0, self.max())
    }

    /// Le décalage à appliquer au contenu (vers le haut), amorti.
    pub fn offset(&self) -> f32 {
        self.shown.get()
    }

    /// Va à `y` (en douceur), ou tout de suite.
    pub fn scroll_to(&mut self, y: f32, instant: bool) {
        self.target = self.clamp(y);
        self.shown.set_target(self.target);
        if instant {
            self.shown.snap_to(self.target);
        }
    }

    /// Rend visible la tranche `[top, top + height]` du contenu (une ligne choisie au clavier).
    pub fn reveal(&mut self, top: f32, height: f32) {
        if top < self.target {
            self.scroll_to(top, false);
        } else if top + height > self.target + self.viewport {
            self.scroll_to(top + height - self.viewport, false);
        }
    }

    /// La barre : son rectangle dans la piste `track` (à droite de la fenêtre), `None` si tout tient.
    pub fn thumb(&self, track: Rect, min_height: f32) -> Option<Rect> {
        if self.max() <= 0.5 {
            return None;
        }
        let ratio = (self.viewport / self.content.max(1.0)).min(1.0);
        let h = (track.h * ratio).max(min_height).min(track.h);
        let t = self.offset() / self.max();
        Some(Rect::new(track.x, track.y + t * (track.h - h), track.w, h))
    }

    /// Les entrées de l'image : molette sur `viewport`, barre dans `track`. Rend vrai si le
    /// défilement a pris le clic (la barre ou sa piste).
    pub fn input(&mut self, input: &Input, viewport: Rect, track: Rect, min_thumb: f32, step: f32) -> bool {
        self.since_wheel += input.dt.max(0.0);
        let mut taken = false;
        if input.wheel != 0.0 && input.over(viewport) {
            let sign = input.wheel.signum() as i8;
            if sign == self.last_sign && self.since_wheel < ACCEL_WINDOW_S {
                self.velocity = (self.velocity + ACCEL_STEP).min(ACCEL_MAX);
            } else {
                self.velocity = 1.0;
            }
            self.last_sign = sign;
            self.since_wheel = 0.0;
            // Molette vers le haut : on veut voir le début.
            self.target = self.clamp(self.target - input.wheel * step * self.velocity);
            self.shown.set_target(self.target);
        }
        if let Some(thumb) = self.thumb(track, min_thumb) {
            let pointer = input.pointer;
            if let Some(grab) = self.drag {
                if input.is_down(Button::Primary)
                    && let Some(p) = pointer
                {
                    let travel = (track.h - thumb.h).max(1.0);
                    let t = ((p[1] - grab - track.y) / travel).clamp(0.0, 1.0);
                    self.scroll_to(t * self.max(), true);
                    taken = true;
                } else {
                    self.drag = None;
                }
            } else if input.was_pressed(Button::Primary)
                && let Some(p) = pointer
            {
                if thumb.contains(p) {
                    self.drag = Some(p[1] - thumb.y);
                    taken = true;
                } else if track.contains(p) {
                    let page = self.viewport * PAGE;
                    let to = if p[1] > thumb.y + thumb.h { self.target + page } else { self.target - page };
                    self.scroll_to(to, false);
                    taken = true;
                }
            }
        }
        taken
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Avance l'arrivée amortie.
    pub fn advance(&mut self, dt: f32) -> f32 {
        self.shown.advance(dt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wheel(at: [f32; 2], crans: f32, dt: f32) -> Input {
        Input { pointer: Some(at), wheel: crans, dt, ..Input::default() }
    }

    #[test]
    fn la_molette_accelere_quand_les_crans_s_enchainent() {
        let mut s = Scroll::default();
        s.set_extent(2000.0, 200.0);
        let view = Rect::new(0.0, 0.0, 100.0, 200.0);
        let track = Rect::new(96.0, 0.0, 4.0, 200.0);
        s.input(&wheel([10.0, 10.0], -1.0, 0.016), view, track, 12.0, STEP);
        assert_eq!(s.target, 36.0);
        s.input(&wheel([10.0, 10.0], -1.0, 0.05), view, track, 12.0, STEP);
        assert!((s.target - (36.0 + 36.0 * 1.4)).abs() < 1e-4, "{}", s.target);
        // Hors de la fenêtre : rien.
        s.input(&wheel([200.0, 10.0], -1.0, 0.05), view, track, 12.0, STEP);
        assert!((s.target - 86.4).abs() < 1e-4);
        for _ in 0..60 {
            s.advance(1.0 / 60.0);
        }
        assert!((s.offset() - s.target).abs() < 0.01);
    }

    #[test]
    fn la_barre_se_tire_et_la_piste_saute_d_une_page() {
        let mut s = Scroll::default();
        s.set_extent(1000.0, 100.0);
        let track = Rect::new(96.0, 0.0, 4.0, 100.0);
        let thumb = s.thumb(track, 12.0).unwrap();
        assert_eq!(thumb, Rect::new(96.0, 0.0, 4.0, 12.0), "un dixième de la piste, au moins 12");
        let view = Rect::new(0.0, 0.0, 100.0, 100.0);
        // Clic sous la barre : une page plus bas.
        let page = Input { pointer: Some([97.0, 80.0]), pressed: vec![Button::Primary], ..Input::default() };
        assert!(s.input(&page, view, track, 12.0, STEP));
        assert_eq!(s.target, 90.0);
        // Tirer la barre jusqu'en bas de la piste : la fin du contenu.
        s.scroll_to(0.0, true);
        let grab = Input { pointer: Some([97.0, 5.0]), pressed: vec![Button::Primary], down: vec![Button::Primary], ..Input::default() };
        s.input(&grab, view, track, 12.0, STEP);
        assert!(s.is_dragging());
        let drag = Input { pointer: Some([97.0, 200.0]), down: vec![Button::Primary], ..Input::default() };
        s.input(&drag, view, track, 12.0, STEP);
        assert_eq!(s.offset(), 900.0);
        s.input(&Input::default(), view, track, 12.0, STEP);
        assert!(!s.is_dragging());
    }

    #[test]
    fn rien_a_defiler_pas_de_barre() {
        let mut s = Scroll::default();
        s.set_extent(80.0, 100.0);
        assert_eq!(s.thumb(Rect::new(0.0, 0.0, 4.0, 100.0), 12.0), None);
        s.scroll_to(50.0, true);
        assert_eq!(s.offset(), 0.0);
    }
}
