//! Des particules décoratives (`UiParticleSystem` du client Java) : confettis et étincelles, pour
//! un écran « c'est fait » ou un rang gagné. Pas de moteur physique : position, vitesse, gravité,
//! rotation et fondu, au temps réellement écoulé. Quelques dizaines à la fois ; chacune est un quad
//! de la scène (un trait qui tourne pour un confetti, un point pour une étincelle). Une instance
//! par usage, gardée par l'écran qui la montre.

use crate::{Color, Fill, Quad, Scene};

/// La gravité, en pixels d'interface par seconde², vers le bas de l'écran.
const GRAVITY: f32 = 420.0;

/// Les couleurs des confettis par défaut.
pub const CONFETTI: [Color; 5] = [
    Color { r: 1.0, g: 0.388, b: 0.518, a: 1.0 },
    Color { r: 1.0, g: 0.804, b: 0.337, a: 1.0 },
    Color { r: 0.294, g: 0.753, b: 0.753, a: 1.0 },
    Color { r: 0.545, g: 0.486, b: 1.0, a: 1.0 },
    Color { r: 1.0, g: 0.624, b: 0.251, a: 1.0 },
];

#[derive(Clone, Copy, Debug)]
struct Particle {
    at: [f32; 2],
    velocity: [f32; 2],
    size: f32,
    spin: f32,
    angle: f32,
    life: f32,
    max_life: f32,
    color: Color,
    /// Un confetti (trait qui tourne) ou une étincelle (point).
    strip: bool,
}

/// Des particules en vol.
#[derive(Clone, Debug)]
pub struct Particles {
    live: Vec<Particle>,
    seed: u64,
}

impl Default for Particles {
    fn default() -> Self {
        Self::new()
    }
}

impl Particles {
    pub fn new() -> Self {
        Self::with_seed(0x9E37_79B9_7F4A_7C15)
    }

    /// Avec une graine : la même suite de particules à chaque fois (pour les tests et les captures).
    pub fn with_seed(seed: u64) -> Self {
        Self { live: Vec::new(), seed: seed.max(1) }
    }

    /// Le nombre de particules en vol.
    pub fn count(&self) -> usize {
        self.live.len()
    }

    /// Y en a-t-il encore ? (l'écran peut cesser de redessiner sinon)
    pub fn is_active(&self) -> bool {
        !self.live.is_empty()
    }

    /// Une gerbe de `count` confettis depuis `at`, vers le haut, aux couleurs de `colors` (au
    /// moins une ; [`CONFETTI`] sinon).
    pub fn burst_confetti(&mut self, at: [f32; 2], count: usize, colors: &[Color]) {
        let colors = if colors.is_empty() { &CONFETTI[..] } else { colors };
        for _ in 0..count {
            // Un demi-cercle vers le haut (y vers le bas à l'écran).
            let angle = -self.random() * std::f32::consts::PI;
            let speed = 120.0 + self.random() * 260.0;
            let life = 0.9 + self.random() * 0.7;
            let color = colors[(self.random() * colors.len() as f32) as usize % colors.len()];
            let size = 5.0 + self.random() * 6.0;
            let spin = (self.random() - 0.5) * 8.0;
            let start = self.random() * std::f32::consts::TAU;
            self.live.push(Particle {
                at,
                velocity: [angle.cos() * speed, angle.sin() * speed],
                size,
                spin,
                angle: start,
                life,
                max_life: life,
                color,
                strip: true,
            });
        }
    }

    /// Une gerbe de `count` étincelles depuis `at`, dans toutes les directions : plus petites, plus
    /// rapides à s'éteindre.
    pub fn burst_sparkles(&mut self, at: [f32; 2], count: usize, color: Color) {
        for _ in 0..count {
            let angle = self.random() * std::f32::consts::TAU;
            let speed = 60.0 + self.random() * 140.0;
            let life = 0.3 + self.random() * 0.3;
            let size = 2.0 + self.random() * 3.0;
            self.live.push(Particle {
                at,
                velocity: [angle.cos() * speed, angle.sin() * speed],
                size,
                spin: 0.0,
                angle: 0.0,
                life,
                max_life: life,
                color,
                strip: false,
            });
        }
    }

    /// Avance de `dt` secondes (le temps réellement écoulé, jamais un pas fixe) ; les particules
    /// éteintes sont retirées.
    pub fn advance(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.25);
        self.live.retain_mut(|p| {
            p.life -= dt;
            if p.life <= 0.0 {
                return false;
            }
            p.velocity[1] += GRAVITY * dt;
            p.at[0] += p.velocity[0] * dt;
            p.at[1] += p.velocity[1] * dt;
            p.angle += p.spin * dt;
            true
        });
    }

    /// Retire toutes les particules.
    pub fn clear(&mut self) {
        self.live.clear();
    }

    /// Pose les particules dans la scène.
    pub fn draw(&self, scene: &mut Scene) {
        for p in &self.live {
            let fade = (p.life / p.max_life).clamp(0.0, 1.0);
            let fill = Fill::Solid(p.color.with_alpha(p.color.a * fade));
            if p.strip {
                // Un rectangle qui tourne : un trait aux bouts droits, de la moitié de sa longueur.
                let half = p.size / 2.0;
                let (s, c) = p.angle.sin_cos();
                let from = [p.at[0] - c * half, p.at[1] - s * half];
                let to = [p.at[0] + c * half, p.at[1] + s * half];
                scene.push(Quad::segment(from, to, p.size * 0.55, fill).butt_caps());
            } else {
                let r = p.size / 2.0;
                scene.push(Quad::new(crate::Rect::new(p.at[0] - r, p.at[1] - r, p.size, p.size), fill).radius(r));
            }
        }
    }

    /// Un nombre de 0 à 1 (xorshift : pas de dépendance pour ça).
    fn random(&mut self) -> f32 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.seed = x;
        (x >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_confettis_montent_retombent_et_s_eteignent() {
        let mut particles = Particles::with_seed(7);
        particles.burst_confetti([100.0, 100.0], 30, &[]);
        particles.burst_sparkles([100.0, 100.0], 10, Color::argb(0xFFFFFFFF));
        assert_eq!(particles.count(), 40);
        particles.advance(0.1);
        let confetti: Vec<&Particle> = particles.live.iter().filter(|p| p.strip).collect();
        let rising = confetti.iter().filter(|p| p.at[1] < 100.0).count();
        assert!(rising * 4 >= confetti.len() * 3, "partis vers le haut : {rising} sur {}", confetti.len());
        let mut scene = Scene::new([200.0, 200.0]);
        particles.draw(&mut scene);
        assert_eq!(scene.len(), 40);
        // Les étincelles s'éteignent les premières, puis tout.
        particles.advance(0.25);
        particles.advance(0.25);
        assert_eq!(particles.count(), 30);
        for _ in 0..10 {
            particles.advance(0.25);
        }
        assert!(!particles.is_active());
    }

    #[test]
    fn le_hasard_reste_entre_zero_et_un() {
        let mut particles = Particles::with_seed(1);
        for _ in 0..10_000 {
            let r = particles.random();
            assert!((0.0..1.0).contains(&r), "{r}");
        }
    }
}
