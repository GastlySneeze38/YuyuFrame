//! Le client YuyuFrame pour Horizon : le point d'entrée du mod.
//!
//! Le launcher compile cette crate contre le build épinglé et appelle les accroches du jeu
//! (`Hooks`). Ce fichier ne contient pas de logique : il relie le jeu au client.
//!
//! - `brackets/` : les implémentations des points d'accroche, choisies par les empreintes de
//!   `surface.json` (docs/client-horizon/brackets.md) ;
//! - `yuyu_client` : le client lui-même (modules, interface), qui ne connaît que les points
//!   d'accroche (`yuyu_hook_points`) ;
//! - `yuyu_graphics` : la bibliothèque graphique.
//!
//! Règle : toute entrée du jeu dans notre code passe par `catch_unwind`, pour qu'une panique
//! coupe l'accroche fautive sans fermer le jeu (feuille de route, phase 1.4).

mod brackets;

use mod_api::{self, Hooks};

/// Le client, tel que le jeu le voit.
#[derive(Default)]
struct YuyuFrame;

#[mod_api::horizon_mod]
impl Hooks for YuyuFrame {}
