//! Les moteurs qui dessinent la scène, et ce qu'ils ont en commun :
//!
//! - [`door`] : ce qu'une porte vers le GPU permet (sans wgpu : le client le lit même là où le
//!   moteur GPU n'est pas compilé) ;
//! - [`stats`] : ce qu'une image a coûté ;
//! - [`fallback`] : le moteur de repli, par les formes que le jeu sait dessiner ;
//! - `gpu` : le moteur GPU, compilé seulement avec un wgpu (celui du jeu, ou `own-wgpu`).

pub mod door;
pub mod fallback;
pub mod stats;

#[cfg(any(feature = "own-wgpu", game_crate = "wgpu"))]
pub mod gpu;
