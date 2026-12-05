//! Les courbes d'animation (`UiEasing` du client Java), recopiées formule pour formule : celles de
//! easings.net, et les courbes de Bézier de l'interface (`UI_OUT`, `UI_IN_OUT`).

use std::f32::consts::PI;

/// Une courbe : de 0 à 1 en entrée, de 0 à 1 en sortie (parfois au-delà : `BackOut` déborde).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Linear,
    /// Une courbe de Bézier cubique (x1, y1, x2, y2), comme `cubic-bezier` en CSS.
    Bezier(f32, f32, f32, f32),
    SineIn,
    SineOut,
    SineInOut,
    QuadIn,
    QuadOut,
    QuadInOut,
    CubicIn,
    CubicOut,
    CubicInOut,
    QuartIn,
    QuartOut,
    QuartInOut,
    ExpoIn,
    ExpoOut,
    ExpoInOut,
    CircIn,
    CircOut,
    CircInOut,
    BackIn,
    BackOut,
    BackInOut,
    ElasticIn,
    ElasticOut,
    ElasticInOut,
    BounceIn,
    BounceOut,
    BounceInOut,
}

/// La courbe de l'interface : rapide au départ, très douce à l'arrivée.
pub const UI_OUT: Curve = Curve::Bezier(0.23, 1.0, 0.32, 1.0);
/// Pour ce qui bouge d'un point à un autre à l'écran.
pub const UI_IN_OUT: Curve = Curve::Bezier(0.77, 0.0, 0.175, 1.0);

const BACK_C1: f32 = 1.70158;
const BACK_C2: f32 = BACK_C1 * 1.525;
const BACK_C3: f32 = BACK_C1 + 1.0;
const ELASTIC_C4: f32 = (2.0 * PI) / 3.0;
const ELASTIC_C5: f32 = (2.0 * PI) / 4.5;

fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;
    let y_of = |u: f32| ((ay * u + by) * u + cy) * u;
    // Newton d'abord, dichotomie si la pente s'annule.
    let mut u = t;
    for _ in 0..8 {
        let x = ((ax * u + bx) * u + cx) * u - t;
        if x.abs() < 1e-5 {
            return y_of(u);
        }
        let d = (3.0 * ax * u + 2.0 * bx) * u + cx;
        if d.abs() < 1e-6 {
            break;
        }
        u -= x / d;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    u = t;
    for _ in 0..20 {
        let x = ((ax * u + bx) * u + cx) * u;
        if (x - t).abs() < 1e-5 {
            break;
        }
        if x < t {
            lo = u;
        } else {
            hi = u;
        }
        u = (lo + hi) / 2.0;
    }
    y_of(u)
}

fn bounce_out(t: f32) -> f32 {
    let (n1, d1) = (7.5625, 2.75);
    if t < 1.0 / d1 {
        n1 * t * t
    } else if t < 2.0 / d1 {
        let x = t - 1.5 / d1;
        n1 * x * x + 0.75
    } else if t < 2.5 / d1 {
        let x = t - 2.25 / d1;
        n1 * x * x + 0.9375
    } else {
        let x = t - 2.625 / d1;
        n1 * x * x + 0.984375
    }
}

impl Curve {
    pub fn apply(self, t: f32) -> f32 {
        use Curve::*;
        let out = |f: fn(f32) -> f32, t: f32| 1.0 - f(1.0 - t);
        let in_out = |f: fn(f32) -> f32, t: f32| if t < 0.5 { f(2.0 * t) / 2.0 } else { 1.0 - f(2.0 - 2.0 * t) / 2.0 };
        let sine_in = |t: f32| 1.0 - ((t * PI) / 2.0).cos();
        let quad_in = |t: f32| t * t;
        let cubic_in = |t: f32| t * t * t;
        let quart_in = |t: f32| t * t * t * t;
        let expo_in = |t: f32| if t <= 0.0 { 0.0 } else { 2f32.powf(10.0 * t - 10.0) };
        let circ_in = |t: f32| 1.0 - (1.0 - t * t).max(0.0).sqrt();
        match self {
            Linear => t,
            Bezier(x1, y1, x2, y2) => bezier(x1, y1, x2, y2, t),
            SineIn => sine_in(t),
            SineOut => out(sine_in, t),
            SineInOut => in_out(sine_in, t),
            QuadIn => quad_in(t),
            QuadOut => out(quad_in, t),
            QuadInOut => in_out(quad_in, t),
            CubicIn => cubic_in(t),
            CubicOut => out(cubic_in, t),
            CubicInOut => in_out(cubic_in, t),
            QuartIn => quart_in(t),
            QuartOut => out(quart_in, t),
            QuartInOut => in_out(quart_in, t),
            ExpoIn => expo_in(t),
            ExpoOut => out(expo_in, t),
            ExpoInOut => in_out(expo_in, t),
            CircIn => circ_in(t),
            CircOut => out(circ_in, t),
            CircInOut => in_out(circ_in, t),
            BackIn => BACK_C3 * t * t * t - BACK_C1 * t * t,
            BackOut => {
                let x = t - 1.0;
                1.0 + BACK_C3 * x * x * x + BACK_C1 * x * x
            }
            BackInOut => {
                if t < 0.5 {
                    let x = 2.0 * t;
                    (x * x * ((BACK_C2 + 1.0) * x - BACK_C2)) / 2.0
                } else {
                    let x = 2.0 * t - 2.0;
                    (x * x * ((BACK_C2 + 1.0) * x + BACK_C2) + 2.0) / 2.0
                }
            }
            ElasticIn | ElasticOut | ElasticInOut if t <= 0.0 => 0.0,
            ElasticIn | ElasticOut | ElasticInOut if t >= 1.0 => 1.0,
            ElasticIn => -(2f32.powf(10.0 * t - 10.0)) * ((t * 10.0 - 10.75) * ELASTIC_C4).sin(),
            ElasticOut => 2f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * ELASTIC_C4).sin() + 1.0,
            ElasticInOut => {
                if t < 0.5 {
                    -(2f32.powf(20.0 * t - 10.0) * ((20.0 * t - 11.125) * ELASTIC_C5).sin()) / 2.0
                } else {
                    (2f32.powf(-20.0 * t + 10.0) * ((20.0 * t - 11.125) * ELASTIC_C5).sin()) / 2.0 + 1.0
                }
            }
            BounceOut => bounce_out(t),
            BounceIn => 1.0 - bounce_out(1.0 - t),
            BounceInOut => {
                if t < 0.5 {
                    (1.0 - bounce_out(1.0 - 2.0 * t)) / 2.0
                } else {
                    (1.0 + bounce_out(2.0 * t - 1.0)) / 2.0
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toutes_les_courbes_vont_de_0_a_1() {
        use Curve::*;
        for c in [
            Linear, UI_OUT, UI_IN_OUT, SineIn, SineOut, SineInOut, QuadIn, QuadOut, QuadInOut, CubicIn, CubicOut, CubicInOut, QuartIn, QuartOut, QuartInOut, ExpoIn,
            ExpoOut, ExpoInOut, CircIn, CircOut, CircInOut, BackIn, BackOut, BackInOut, ElasticIn, ElasticOut, ElasticInOut, BounceIn, BounceOut, BounceInOut,
        ] {
            assert!(c.apply(0.0).abs() < 1e-3, "{c:?} en 0 : {}", c.apply(0.0));
            assert!((c.apply(1.0) - 1.0).abs() < 1e-3, "{c:?} en 1 : {}", c.apply(1.0));
        }
    }

    #[test]
    fn ui_out_part_vite() {
        // cubic-bezier(0.23, 1, 0.32, 1) : à 20 % du temps, déjà bien plus de la moitié du chemin.
        assert!(UI_OUT.apply(0.2) > 0.6, "{}", UI_OUT.apply(0.2));
        assert!(UI_IN_OUT.apply(0.25) < UI_IN_OUT.apply(0.5) && UI_IN_OUT.apply(0.5) < UI_IN_OUT.apply(0.75));
        assert!(Curve::BackOut.apply(0.6) > 1.0, "BackOut déborde");
    }
}
