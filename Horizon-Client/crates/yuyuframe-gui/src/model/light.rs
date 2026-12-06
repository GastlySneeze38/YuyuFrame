//! L'éclairage d'un modèle (`UiLighting` du client Java) : une lumière ambiante, des lumières
//! directionnelles fixes par rapport à l'écran, et des lumières ponctuelles attachées au modèle.
//!
//! Une face reçoit `ambiante + somme(couleur × intensité × max(0, n·l) × atténuation)`, par
//! canal. Plus de 1 **éclaircit** au-delà de la texture : le dépassement s'ajoute dans la couleur
//! de la lumière, une face peut donc briller.

use super::mesh::{dot, normalize};

/// Une lumière.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    /// Une direction **vers** la lumière, dans le repère de l'écran (x à droite, y vers le bas, z
    /// vers l'œil). Elle ne bouge pas quand le modèle tourne : le soleil de l'interface.
    Directional { direction: [f32; 3], color: [f32; 3], intensity: f32 },
    /// Une position dans le repère du modèle au repos : elle tourne avec lui. Au-delà de `range`
    /// unités, elle n'éclaire plus (atténuation `(1 - d/portée)²`). La lueur au fond d'un coffre.
    Point { position: [f32; 3], color: [f32; 3], intensity: f32, range: f32 },
}

/// L'éclairage d'un rendu. Réutilisable : [`Lighting::clear`] puis on repose les lumières à
/// chaque image pour animer leur intensité.
#[derive(Clone, Debug, PartialEq)]
pub struct Lighting {
    pub ambient: [f32; 3],
    pub lights: Vec<Light>,
}

impl Default for Lighting {
    /// [`Lighting::facing`].
    fn default() -> Self {
        Self::facing()
    }
}

impl Lighting {
    /// Pas d'ombrage du tout : la texture telle quelle.
    pub fn flat() -> Self {
        Self { ambient: [1.0; 3], lights: Vec::new() }
    }

    /// Une lumière qui vient de l'œil : pleine sur la face tournée vers lui, plus sombre de biais
    /// (60 % au plus sombre). L'éclairage par défaut.
    pub fn facing() -> Self {
        Self::flat().ambient([0.6; 3]).directional([0.0, 0.0, 1.0], [1.0; 3], 0.4)
    }

    /// L'éclairage des objets du jeu dans un menu (`UiLighting.gui`) : le dessus clair, la face avant
    /// un peu moins, les côtés plus sombres — lumière venue d'en haut, un peu de face.
    pub fn gui() -> Self {
        Self::flat().ambient([0.42, 0.42, 0.44]).directional([-0.35, -1.0, 0.6], [1.0, 0.98, 0.94], 0.62)
    }

    pub fn ambient(mut self, rgb: [f32; 3]) -> Self {
        self.ambient = rgb;
        self
    }

    pub fn directional(mut self, direction: [f32; 3], color: [f32; 3], intensity: f32) -> Self {
        self.lights.push(Light::Directional { direction: normalize(direction), color, intensity });
        self
    }

    pub fn point(mut self, position: [f32; 3], color: [f32; 3], intensity: f32, range: f32) -> Self {
        if intensity > 0.0 && range > 0.0 {
            self.lights.push(Light::Point { position, color, intensity, range });
        }
        self
    }

    /// Retire toutes les lumières ; l'ambiante reste.
    pub fn clear(&mut self) {
        self.lights.clear();
    }

    /// Y a-t-il une lumière ponctuelle (qui demande un calcul par pixel) ?
    pub(crate) fn has_points(&self) -> bool {
        self.lights.iter().any(|l| matches!(l, Light::Point { .. }))
    }

    /// La lumière reçue par un point : sa normale dans le repère de l'écran et dans celui du modèle,
    /// sa position dans le repère du modèle. `points` : compter les lumières ponctuelles ou non.
    pub(crate) fn at(&self, view_normal: [f32; 3], model_normal: [f32; 3], model_pos: [f32; 3], points: bool) -> [f32; 3] {
        let mut out = self.ambient;
        for light in &self.lights {
            let (color, amount) = match *light {
                Light::Directional { direction, color, intensity } => {
                    let ndotl = dot(view_normal, direction);
                    if ndotl <= 0.0 {
                        continue;
                    }
                    (color, ndotl * intensity)
                }
                Light::Point { position, color, intensity, range } => {
                    if !points {
                        continue;
                    }
                    let d = [position[0] - model_pos[0], position[1] - model_pos[1], position[2] - model_pos[2]];
                    let dist = dot(d, d).sqrt();
                    if dist >= range {
                        continue;
                    }
                    let ndotl = if dist < 1e-4 { 1.0 } else { dot(model_normal, d) / dist };
                    if ndotl <= 0.0 {
                        continue;
                    }
                    let falloff = 1.0 - dist / range;
                    (color, ndotl * falloff * falloff * intensity)
                }
            };
            for k in 0..3 {
                out[k] += color[k] * amount;
            }
        }
        out
    }
}
