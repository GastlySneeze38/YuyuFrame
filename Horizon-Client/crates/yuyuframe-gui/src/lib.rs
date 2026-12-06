//! `yuyuframe-gui` : la bibliothèque d'interface de YuyuFrame, celle qui dessine toute
//! l'interface du client sur Horizon. Deux étages dans une crate :
//!
//! - **le moteur de dessin** (ce qui suit) ;
//! - **les composants** (module `ui`, fonctionnalité `ui` allumée par défaut) : thème, entrées, ce qui
//!   est sous la souris, boutons, champs, listes, animations. Neutres : l'identité d'une interface
//!   est un thème. `use yuyuframe_gui::prelude::*;` donne tout.
//!
//! Conception complète : docs/client-horizon/bibliotheque-graphique.md. En résumé :
//!
//! - le client place ses boîtes avec [`Layout`] (Taffy), met son texte en forme avec [`text`]
//!   (cosmic-text, nos polices embarquées) ;
//! - il pousse des **primitives** dans une [`Scene`] (rectangles, texte, images, verre, découpes
//!   arrondies), dans l'ordre de ses calques ; les images viennent de [`image`] (fichiers, SVG,
//!   adresses chargées en arrière-plan), les couleurs et remplissages de [`paint`], les rectangles
//!   de [`geometry`] ;
//! - un **moteur** ([`engine`]) dessine la scène :
//!   - le moteur GPU (`engine::gpu`), quand une **porte** lui donne le GPU du jeu pour l'image en
//!     cours (`engine::gpu::GpuFrame` : le contrat, la seule entrée du GPU) ;
//!   - le moteur de repli ([`engine::fallback`]), par les formes unies que le jeu sait dessiner,
//!     quand aucune porte n'est ouverte.
//!
//! Une porte ne fait que remplir un `GpuFrame` et appeler `GpuRenderer::draw` : la changer
//! (Horizon qui ajoute un accès au GPU, le moteur mobile, l'aperçu hors jeu) ne touche rien
//! d'autre. Ce que chaque porte permet est dit par [`DoorCaps`].
//!
//! Cette crate ne dépend jamais de l'API d'Horizon. Son seul lien avec le jeu est **wgpu** : sur
//! PC, le launcher la lie au wgpu du jeu (`[package.metadata.yuyuframe] game-crates`) ; ailleurs,
//! la fonctionnalité `own-wgpu` en prend un sur crates.io, de la même version.
//!
//! La démonstration (les pages de la touche du client et de l'aperçu) vit à part, dans la crate
//! `yuyuframe-gui-demo`. Le moteur ne se sert jamais de `ui` (un test le vérifie).

pub mod engine;
pub mod geometry;
pub mod image;
pub mod layout;
pub mod model;
pub mod paint;
pub mod particles;
pub mod prelude;
pub mod scene;
pub mod text;
#[cfg(feature = "ui")]
pub mod ui;

pub use engine::door::{DoorCaps, Layer};
pub use engine::stats::DrawStats;
pub use geometry::{Rect, Transform};
pub use image::{Image, ImageError, Remote, RemoteImages};
pub use layout::Layout;
pub use paint::{Blend, Border, Color, Fill, Shadow};
pub use scene::{Clip, Glass, ImageQuad, LayerStyle, NineSlice, Quad, Scene, SceneCache, Shape};
pub use text::{Decoration, Face, Span, TextAlign, TextCache, TextLayout, TextStyle};

/// Le moteur GPU est-il compilé dans cette bibliothèque (un wgpu lui a été donné) ?
pub const HAS_GPU: bool = cfg!(any(feature = "own-wgpu", game_crate = "wgpu"));
