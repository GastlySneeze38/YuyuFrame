//! Les animations de l'interface, portées du client Java (`apigraphic/anim/`) :
//!
//! - [`Transition`] (`UiTransition`) : une entrée ou une sortie de durée fixe, avec sa courbe
//!   d'entrée et sa courbe de sortie, un retard possible (cascade) ;
//! - [`Follow`] (`UiAnimatedFloat`) : une valeur qui rejoint sa cible, à une vitesse à la montée
//!   et une autre à la descente (survol, appui) ;
//! - [`stagger`], [`breathe`], [`pulse`], [`Fade`] : le retard d'une cascade, une respiration, un
//!   fondu d'arrivée (image chargée).
//!
//! **Une différence voulue** : le Java lisait l'horloge à chaque appel ; ici chaque image donne
//! son temps écoulé (`dt`, en secondes) à [`Transition::advance`] et [`Follow::advance`]. Même
//! résultat à l'écran, et des animations qu'on teste sans attendre.

pub mod easing;

pub use easing::{Curve, UI_IN_OUT, UI_OUT};

/// Un temps écoulé raisonnable : une image de plus de 100 ms (fenêtre déplacée, chargement) ne
/// fait pas sauter l'animation à sa fin.
fn clamp_dt(dt: f32) -> f32 {
    if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 }
}

/// Une entrée (vers 1) ou une sortie (vers 0) de durée fixe (`UiTransition`).
///
/// Un changement de sens en cours repart d'où l'on est, en un temps proportionnel au chemin qui
/// reste (au moins 20 % de la durée). La sortie a sa propre courbe : rejouer la courbe d'entrée à
/// l'envers ferait traîner tout ce qui se ferme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    duration: f32,
    delay: f32,
    curve: Curve,
    exit: Curve,
    target: bool,
    from: f32,
    phase: f32,
    segment: f32,
    since_change: f32,
    raw: f32,
    value: f32,
}

impl Transition {
    /// Cachée, durée `duration` secondes, courbe [`UI_OUT`] dans les deux sens.
    pub fn new(duration: f32) -> Self {
        Self::with(duration, 0.0, UI_OUT, UI_OUT)
    }

    pub fn with(duration: f32, delay: f32, curve: Curve, exit: Curve) -> Self {
        let duration = duration.max(0.001);
        let delay = delay.max(0.0);
        Self { duration, delay, curve, exit, target: false, from: 0.0, phase: 1.0, segment: duration, since_change: delay, raw: 0.0, value: 0.0 }
    }

    pub fn show(&mut self) {
        self.set_target(true);
    }

    pub fn hide(&mut self) {
        self.set_target(false);
    }

    pub fn set_target(&mut self, visible: bool) {
        if self.target == visible {
            return;
        }
        self.target = visible;
        self.from = self.value.clamp(0.0, 1.0);
        self.phase = 0.0;
        let to = if visible { 1.0 } else { 0.0 };
        self.segment = self.duration * (to - self.from).abs().max(0.2);
        self.since_change = 0.0;
    }

    /// Rejoue l'entrée depuis 0, retard compris.
    pub fn replay(&mut self) {
        self.target = true;
        self.from = 0.0;
        self.phase = 0.0;
        self.segment = self.duration;
        self.raw = 0.0;
        self.value = 0.0;
        self.since_change = 0.0;
    }

    /// Directement à la fin de l'entrée.
    pub fn snap_to_end(&mut self) {
        self.target = true;
        self.from = 1.0;
        self.phase = 1.0;
        self.raw = 1.0;
        self.value = 1.0;
        self.since_change = self.delay;
    }

    /// Avance de `dt` secondes ; rend la valeur, courbe appliquée.
    pub fn advance(&mut self, dt: f32) -> f32 {
        let dt = clamp_dt(dt);
        self.since_change += dt;
        if self.since_change > self.delay && self.phase < 1.0 {
            self.phase = (self.phase + dt / self.segment).min(1.0);
        }
        let to = if self.target { 1.0 } else { 0.0 };
        self.raw = self.from + (to - self.from) * self.phase;
        let curve = if self.target { self.curve } else { self.exit };
        self.value = self.from + (to - self.from) * curve.apply(self.phase);
        self.value
    }

    /// La valeur, courbe appliquée, sans avancer.
    pub fn eased(&self) -> f32 {
        self.value
    }

    /// La progression sans courbe.
    pub fn progress(&self) -> f32 {
        self.raw
    }

    pub fn is_finished(&self) -> bool {
        self.phase >= 1.0
    }

    pub fn is_visible(&self) -> bool {
        self.target
    }
}

/// Une valeur qui rejoint sa cible, sans durée fixe (`UiAnimatedFloat`) : chaque image elle fait
/// une part du chemin qui reste, `1 − e^(−vitesse·dt)`. Une vitesse à la montée, une à la
/// descente (le survol s'allume vite et s'éteint plus doucement).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    current: f32,
    target: f32,
    up: f32,
    down: f32,
}

impl Follow {
    pub fn new(initial: f32, speed: f32) -> Self {
        Self::with_speeds(initial, speed, speed)
    }

    pub fn with_speeds(initial: f32, up: f32, down: f32) -> Self {
        Self { current: initial, target: initial, up, down }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn get(&self) -> f32 {
        self.current
    }

    pub fn snap_to(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    pub fn advance(&mut self, dt: f32) -> f32 {
        let dt = clamp_dt(dt);
        let diff = self.target - self.current;
        if diff.abs() < 0.001 {
            self.current = self.target;
        } else {
            let k = if diff > 0.0 { self.up } else { self.down };
            self.current += diff * (1.0 - (-k * dt).exp());
        }
        self.current
    }
}

/// Le retard d'un élément d'une cascade (`UiStagger`) : `index × par élément`, au plus `max`.
pub fn stagger(index: usize, per_item: f32, max: f32) -> f32 {
    (index as f32 * per_item).min(max)
}

/// Une respiration de 0 à 1 et retour, de période `period` secondes (`UiBreathe.wave`), au temps
/// `time` (secondes depuis un instant fixe), décalée de `phase` (en tours).
pub fn breathe(time: f32, period: f32, phase: f32) -> f32 {
    if period <= 0.0 {
        return 0.0;
    }
    ((std::f32::consts::TAU * (time / period + phase)).sin() + 1.0) * 0.5
}

/// Un battement autour de 1, d'amplitude `amplitude` (`UiBreathe.pulse`).
pub fn pulse(time: f32, period: f32, amplitude: f32) -> f32 {
    1.0 + (breathe(time, period, 0.0) * 2.0 - 1.0) * amplitude
}

/// Le fondu d'arrivée de ce qui se charge (`UiAsyncFade`) : invisible tant que ce n'est pas prêt,
/// puis 220 ms de fondu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    duration: f32,
    since_ready: Option<f32>,
}

impl Default for Fade {
    fn default() -> Self {
        Self { duration: 0.22, since_ready: None }
    }
}

impl Fade {
    pub fn mark_ready(&mut self) {
        self.since_ready.get_or_insert(0.0);
    }

    pub fn is_pending(&self) -> bool {
        self.since_ready.is_none()
    }

    pub fn advance(&mut self, dt: f32) -> f32 {
        let Some(t) = &mut self.since_ready else { return 0.0 };
        *t += clamp_dt(dt);
        Curve::CubicOut.apply((*t / self.duration).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(t: &mut Transition, seconds: f32) -> f32 {
        let mut v = t.eased();
        for _ in 0..(seconds * 60.0).round() as usize {
            v = t.advance(1.0 / 60.0);
        }
        v
    }

    #[test]
    fn une_transition_entre_en_sa_duree_et_ressort() {
        let mut t = Transition::new(0.22);
        t.show();
        assert!(run(&mut t, 0.05) > 0.4, "UI_OUT part vite");
        assert!((run(&mut t, 0.2) - 1.0).abs() < 1e-4);
        assert!(t.is_finished());
        t.hide();
        assert!((run(&mut t, 0.3)).abs() < 1e-4);
    }

    #[test]
    fn un_demi_tour_repart_d_ou_l_on_est() {
        let mut t = Transition::with(1.0, 0.0, Curve::Linear, Curve::Linear);
        t.show();
        let mid = run(&mut t, 0.5);
        t.hide();
        let after = t.advance(0.0);
        assert!((after - mid).abs() < 1e-4, "pas de saut");
        assert!(run(&mut t, 0.5).abs() < 1e-3, "le chemin qui reste, en la moitié du temps");
    }

    #[test]
    fn le_retard_d_une_cascade() {
        let mut t = Transition::with(0.2, stagger(3, 0.03, 0.15), UI_OUT, UI_OUT);
        t.show();
        assert_eq!(run(&mut t, 0.05), 0.0, "rien avant 90 ms");
        assert!(run(&mut t, 0.1) > 0.0);
        assert_eq!(stagger(10, 0.03, 0.15), 0.15);
    }

    #[test]
    fn une_valeur_suit_sa_cible() {
        let mut f = Follow::with_speeds(0.0, 16.0, 8.0);
        f.set_target(1.0);
        f.advance(1.0 / 60.0);
        assert!(f.get() > 0.2 && f.get() < 0.3, "{}", f.get());
        for _ in 0..120 {
            f.advance(1.0 / 60.0);
        }
        assert_eq!(f.get(), 1.0);
    }

    #[test]
    fn respiration_et_fondu() {
        assert!((breathe(0.0, 2.0, 0.0) - 0.5).abs() < 1e-6);
        assert!((breathe(0.5, 2.0, 0.0) - 1.0).abs() < 1e-6);
        let mut fade = Fade::default();
        assert_eq!(fade.advance(1.0), 0.0);
        fade.mark_ready();
        assert!(fade.advance(0.1) > 0.5);
        assert_eq!(fade.advance(0.1) , fade.advance(0.0));
    }
}
