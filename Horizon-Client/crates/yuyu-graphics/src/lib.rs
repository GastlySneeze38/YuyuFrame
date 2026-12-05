//! `yuyu-graphics` : la bibliothèque graphique du client YuyuFrame sur Horizon, celle qui
//! dessine toute son interface.
//!
//! Conception complète : docs/client-horizon/bibliotheque-graphique.md. En résumé :
//!
//! - le client place ses boîtes avec [`Layout`] (Taffy), met son texte en forme avec [`text`]
//!   (cosmic-text, nos polices embarquées) ;
//! - il pousse des **primitives** dans une [`Scene`] (rectangles, texte, images, verre, découpes
//!   arrondies), dans l'ordre de ses calques ; les images viennent de [`image`] (fichiers, SVG,
//!   adresses chargées en arrière-plan) ;
//! - un **moteur** dessine la scène :
//!   - le moteur GPU ([`gpu`]), quand une **porte** lui donne le GPU du jeu pour l'image en cours
//!     ([`gpu::GpuFrame`] : le contrat, la seule entrée du GPU) ;
//!   - le moteur de repli ([`fallback`]), par les formes unies que le jeu sait dessiner, quand
//!     aucune porte n'est ouverte.
//!
//! Une porte ne fait que remplir un [`gpu::GpuFrame`] et appeler [`gpu::GpuRenderer::draw`] : la
//! changer (Horizon qui ajoute un accès au GPU, le moteur mobile, l'aperçu hors jeu) ne touche
//! rien d'autre. Ce que chaque porte permet est dit par [`DoorCaps`].
//!
//! Cette crate ne dépend jamais de l'API d'Horizon. Son seul lien avec le jeu est **wgpu** : sur
//! PC, le launcher la lie au wgpu du jeu (`[package.metadata.yuyuframe] game-crates`) ; ailleurs,
//! la fonctionnalité `own-wgpu` en prend un sur crates.io, de la même version.

pub mod demo;
pub mod door;
pub mod fallback;
pub mod image;
pub mod layout;
pub mod scene;
pub mod stats;
pub mod text;

#[cfg(any(feature = "own-wgpu", game_crate = "wgpu"))]
pub mod gpu;

pub use door::{DoorCaps, Layer};
pub use image::{Image, ImageError, Remote, RemoteImages};
pub use layout::Layout;
pub use scene::{Border, Clip, Color, Fill, Glass, ImageQuad, Quad, Rect, Scene, Shadow};
pub use stats::DrawStats;
pub use text::{Face, TextAlign, TextCache, TextLayout, TextStyle};

/// Le moteur GPU est-il compilé dans cette bibliothèque (un wgpu lui a été donné) ?
pub const HAS_GPU: bool = cfg!(any(feature = "own-wgpu", game_crate = "wgpu"));
