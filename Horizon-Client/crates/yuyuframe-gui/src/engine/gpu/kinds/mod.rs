//! Une sorte de primitive par dossier : l'encodage de son instance (les `f32` que lit son shader)
//! et son shader WGSL, côte à côte. Le pipeline instancié commun est dans [`instanced`].
//!
//! Une sorte nouvelle (forme libre, lettres en couleur) = un dossier de plus, une variante de
//! `batch::Kind`, et son pipeline dans `GpuRenderer`.
//!
//! Chaque instance porte sa découpe : les shaders ramènent leur rectangle dans celui de la découpe
//! (`clamp_to_clip`, l'équivalent exact d'un rectangle de découpe du GPU) et font les coins arrondis
//! eux-mêmes. Des instances sous des découpes différentes tiennent donc dans le même appel.

pub mod glass;
pub mod glyph;
pub mod image;
pub mod instanced;
pub mod quad;

use crate::paint::Color;

/// Le source WGSL d'une sorte, précédé de ce que partagent tous les shaders de l'interface
/// (`shaders/common.wgsl` : globales, conversions, distance au rectangle arrondi, découpe).
pub fn shader(source: &str) -> String {
    format!("{}\n{}", include_str!("../shaders/common.wgsl"), source)
}

/// Une couleur en quatre `f32` (sRGB, alpha non prémultiplié : les shaders convertissent).
pub fn rgba(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

/// Ce que chaque instance porte de sa découpe : rectangle (x0, y0, x1, y1) et rayons, en pixels de
/// la cible.
pub type ClipData = [f32; 8];

/// Sans découpe : un rectangle qui couvre tout, sans coins.
pub const NO_CLIP: ClipData = [-1.0e9, -1.0e9, 1.0e9, 1.0e9, 0.0, 0.0, 0.0, 0.0];
